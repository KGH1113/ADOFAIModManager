pub mod logs;
pub mod mods;
pub mod onboarding;
pub mod status;
pub mod umm;

use serde::Deserialize;
use serde_json::Value;
use std::{path::PathBuf, process::Stdio, time::Duration};

use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EngineRequest {
    pub action: Action,
    pub game_path: Option<String>,
    pub zip_path: Option<String>,
    pub download_token: Option<String>,
    pub path: Option<String>,
    pub mod_id: Option<String>,
    pub enabled: Option<bool>,
    #[serde(default)]
    pub force_payload: bool,
    pub preset_kind: Option<String>,
    pub preset_values: Option<[bool; 3]>,
    pub key_bindings: Option<Vec<i32>>,
    pub key_viewer_style: Option<u8>,
    pub shortcut_key: Option<String>,
    pub shortcut_modifiers: Option<u8>,
    /// true or { "accountId" } asks the engine to write Steam's launch option, false skips it.
    pub launch_option: Option<Value>,
    pub account_id: Option<String>,
}

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Status,
    Mods,
    Install,
    Remove,
    Restore,
    Inspectmod,
    Installmod,
    Setmodenabled,
    Removemod,
    Moveappmods,
    Logtail,
    Gamelog,
    Preset,
    Savepreset,
    Onboardingsetup,
    Jrpkeys,
    Savejrpkeys,
    Ummshortcut,
    Saveummshortcut,
    Gamerunning,
    Setlaunchoption,
}

impl EngineRequest {
    pub fn only(action: Action) -> Self {
        Self {
            action,
            game_path: None,
            zip_path: None,
            download_token: None,
            path: None,
            mod_id: None,
            enabled: None,
            force_payload: false,
            preset_kind: None,
            preset_values: None,
            key_bindings: None,
            key_viewer_style: None,
            shortcut_key: None,
            shortcut_modifiers: None,
            launch_option: None,
            account_id: None,
        }
    }
}

// Errors start with a stable code ("engine_timeout: ...") that the app maps to guidance.
fn engine_executable() -> Result<PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|e| format!("engine_missing: {e}"))?
        .parent()
        .ok_or("engine_missing: Application directory is unavailable")?
        .join(if cfg!(windows) {
            "UMMInstallerEngine.exe"
        } else {
            "UMMInstallerEngine"
        });
    if !executable.is_file() {
        return Err(
            "engine_missing: The installation engine is missing. Rebuild with bun run prepare:desktop."
                .into(),
        );
    }
    Ok(executable)
}

fn payload_dir(dir: &std::path::Path, os: &str) -> PathBuf {
    let sibling = dir.join("UMMPayload");
    if sibling.is_dir() {
        return sibling;
    }
    match os {
        "macos" => dir.join("../Resources/UMMPayload"),
        "linux" => dir.join("../lib/ADOFAI Mod Manager/UMMPayload"),
        _ => sibling,
    }
}

fn request_body(request: EngineRequest, downloaded: Option<PathBuf>) -> Result<Value, String> {
    let dir = engine_executable()?.parent().unwrap().to_path_buf();
    let payload = payload_dir(&dir, std::env::consts::OS);
    Ok(serde_json::json!({
        "protocolVersion": 1, "action": request.action,
        "gamePath": request.game_path, "payloadDir": payload,
        "zipPath": downloaded.map(|p| p.to_string_lossy().into_owned()).or(request.zip_path),
        "path": request.path, "modId": request.mod_id, "enabled": request.enabled,
        "forcePayload": request.force_payload, "presetKind": request.preset_kind,
        "presetValues": request.preset_values,
        "keyBindings": request.key_bindings, "keyViewerStyle": request.key_viewer_style,
        "shortcutKey": request.shortcut_key, "shortcutModifiers": request.shortcut_modifiers,
        "launchOption": request.launch_option, "accountId": request.account_id,
    }))
}

fn parse_response(stdout: &[u8], stderr: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(stdout).map_err(|_| {
        format!(
            "engine_invalid_response: The installation engine returned an invalid response. {}",
            String::from_utf8_lossy(stderr)
        )
    })
}

pub async fn run(request: EngineRequest, downloaded: Option<PathBuf>) -> Result<Value, String> {
    let executable = engine_executable()?;
    let body = request_body(request, downloaded)?;
    let mut command = Command::new(executable);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let mut child = command
        .spawn()
        .map_err(|e| format!("engine_start_failed: Cannot start installation engine: {e}"))?;
    let mut input = child.stdin.take().ok_or("Engine input is unavailable")?;
    input
        .write_all(body.to_string().as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    drop(input);
    let output = tokio::time::timeout(Duration::from_secs(180), child.wait_with_output())
        .await
        .map_err(|_| {
            "engine_timeout: The installation engine timed out. Refresh the game status before trying again."
        })?
        .map_err(|e| e.to_string())?;
    parse_response(&output.stdout, &output.stderr)
}

/// One read-only process list snapshot, independent of the mutation lock.
pub async fn running() -> Result<(bool, bool), String> {
    let response = run(EngineRequest::only(Action::Gamerunning), None).await?;
    let game = response["gameRunning"]
        .as_bool()
        .ok_or("engine_invalid_response: Missing gameRunning")?;
    let steam = response["steamRunning"]
        .as_bool()
        .ok_or("engine_invalid_response: Missing steamRunning")?;
    Ok((game, steam))
}
pub async fn game_running() -> Result<bool, String> {
    running().await.map(|(game, _)| game)
}
pub async fn steam_running() -> Result<bool, String> {
    running().await.map(|(_, steam)| steam)
}
/// Runs one install with administrator rights after the user accepts the UAC prompt.
/// Elevated processes cannot inherit our pipes, so the request and response go through files.
#[cfg(windows)]
pub(crate) async fn run_elevated(request: EngineRequest) -> Result<Value, String> {
    let executable = engine_executable()?;
    let body = request_body(request, None)?;
    let folder = std::env::temp_dir().join(format!("amm-elevated-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let request_file = folder.join("request.json");
    let response_file = folder.join("response.json");
    std::fs::write(&request_file, body.to_string()).map_err(|e| e.to_string())?;
    let script = elevation_script(&executable, &request_file, &response_file);
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command.creation_flags(0x08000000);
    let output = tokio::time::timeout(Duration::from_secs(300), command.output()).await;
    let response = std::fs::read(&response_file);
    let _ = std::fs::remove_dir_all(&folder);
    let output = output
        .map_err(|_| "engine_timeout: The elevated installation engine timed out.".to_string())?
        .map_err(|e| format!("engine_start_failed: Cannot start PowerShell: {e}"))?;
    match response {
        Ok(bytes) => parse_response(&bytes, &output.stderr),
        Err(_) => {
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            // Start-Process reports a declined UAC prompt as "canceled by the user".
            if stderr.contains("canceled by the user") || stderr.contains("cancelled by the user") {
                Err(format!("elevation_cancelled: {}", stderr.trim()))
            } else {
                Err(format!("engine_start_failed: {}", stderr.trim()))
            }
        }
    }
}

/// PowerShell for Start-Process -Verb RunAs. Each value is a single-quoted literal, and each
/// argument is also wrapped in double quotes so paths with spaces stay one argument.
#[cfg(any(windows, test))]
fn elevation_script(
    executable: &std::path::Path,
    request: &std::path::Path,
    response: &std::path::Path,
) -> String {
    let literal = |text: &str| format!("'{}'", text.replace('\'', "''"));
    let argument = |path: &std::path::Path| literal(&format!("\"{}\"", path.to_string_lossy()));
    format!(
        "$ErrorActionPreference = 'Stop'; $p = Start-Process -FilePath {} -ArgumentList {},{},{},{} -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode",
        literal(&executable.to_string_lossy()),
        literal("--request"),
        argument(request),
        literal("--response"),
        argument(response),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_each_key_layout_with_its_style() {
        for style in [10, 12, 16, 20] {
            let request: EngineRequest = serde_json::from_value(serde_json::json!({
                "action": "savejrpkeys", "keyViewerStyle": style,
                "keyBindings": vec![97; style as usize],
            }))
            .unwrap();
            assert_eq!(request.key_viewer_style, Some(style));
            assert_eq!(request.key_bindings.unwrap().len(), style as usize);
        }
    }

    #[test]
    fn linux_payload_prefers_sibling_then_packaged_resources() {
        let root = tempfile::tempdir().unwrap();
        let bin = root.path().join("bin");
        let packaged = root.path().join("lib/ADOFAI Mod Manager/UMMPayload");
        std::fs::create_dir(&bin).unwrap();
        std::fs::create_dir_all(&packaged).unwrap();
        assert_eq!(
            payload_dir(&bin, "linux").canonicalize().unwrap(),
            packaged.canonicalize().unwrap()
        );
        std::fs::create_dir(bin.join("UMMPayload")).unwrap();
        assert_eq!(payload_dir(&bin, "linux"), bin.join("UMMPayload"));
    }

    #[test]
    fn denies_unknown_actions_and_payload_overrides() {
        assert!(serde_json::from_str::<EngineRequest>(r#"{"action":"shell"}"#).is_err());
        assert!(
            serde_json::from_str::<EngineRequest>(
                r#"{"action":"install","payloadDir":"/tmp/evil"}"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<EngineRequest>(r#"{"action":"status"}"#).is_ok());
    }
    #[test]
    fn quotes_elevation_paths_for_powershell() {
        let script = elevation_script(
            std::path::Path::new("C:/Program Files/AMM/UMMInstallerEngine.exe"),
            std::path::Path::new("C:/Users/O'Neil Doe/Temp/request.json"),
            std::path::Path::new("C:/Users/O'Neil Doe/Temp/response.json"),
        );
        assert!(script.contains("-FilePath 'C:/Program Files/AMM/UMMInstallerEngine.exe'"));
        assert!(script.contains("'--request','\"C:/Users/O''Neil Doe/Temp/request.json\"'"));
        assert!(script.contains("'--response','\"C:/Users/O''Neil Doe/Temp/response.json\"'"));
        assert!(script.contains("-Verb RunAs"));
    }

    #[test]
    fn invalid_engine_output_names_its_code() {
        let error = parse_response(b"not json", b"crashed").unwrap_err();
        assert!(error.starts_with("engine_invalid_response: "));
        assert!(error.ends_with("crashed"));
    }
}
