pub mod downloads;
pub mod element_note;
pub mod engine;
#[cfg(any(target_os = "linux", test))]
pub mod linux_package;
pub mod settings;
pub mod window_sizing;

use downloads::Downloads;
use engine::{Action, EngineRequest};
use tokio_util::sync::CancellationToken;
#[derive(Default)]
pub struct Runtime {
    engine: tokio::sync::Mutex<()>,
    downloads: Downloads,
}

pub async fn engine_request(
    state: &Runtime,
    request: EngineRequest,
) -> Result<serde_json::Value, String> {
    let _guard = state.engine.lock().await;
    // Hold the owned archive until the engine finishes, even if the UI asks to discard it.
    let files = state.downloads.files.lock().await;
    let downloaded = match &request.download_token {
        Some(token) => Some(
            files
                .get(token)
                .ok_or("This download has expired. Download the mod again.")?
                .to_path_buf(),
        ),
        None => None,
    };
    engine::run(request, downloaded).await
}

pub async fn download_mod(
    state: &Runtime,
    url: String,
    request_id: String,
) -> Result<String, String> {
    let cancellation = CancellationToken::new();
    {
        let mut pending = state.downloads.pending.lock().await;
        if pending.contains_key(&request_id) {
            return Err("A download with this identifier is already running.".into());
        }
        pending.insert(request_id.clone(), cancellation.clone());
    }
    let result = tokio::select! {
        _ = cancellation.cancelled() => Err("cancelled".to_string()),
        result = downloads::download(&url) => result,
    };
    state.downloads.pending.lock().await.remove(&request_id);
    let path = result?;
    let token = uuid::Uuid::new_v4().to_string();
    state
        .downloads
        .files
        .lock()
        .await
        .insert(token.clone(), path);
    Ok(token)
}

pub async fn cancel_download(state: &Runtime, request_id: String) -> Result<(), String> {
    if let Some(cancellation) = state.downloads.pending.lock().await.get(&request_id) {
        cancellation.cancel();
    }
    Ok(())
}

pub async fn discard_download(state: &Runtime, token: String) -> Result<(), String> {
    state.downloads.files.lock().await.remove(&token);
    Ok(())
}

/// Runs one UMM install with administrator rights. Only installs may be elevated,
/// and only on Windows, where folder permissions are the usual reason to need it.
pub async fn engine_request_elevated(
    state: &Runtime,
    request: EngineRequest,
) -> Result<serde_json::Value, String> {
    if !matches!(request.action, Action::Install) || request.download_token.is_some() {
        return Err("Only UMM installs can run with administrator rights.".into());
    }
    let _guard = state.engine.lock().await;
    #[cfg(windows)]
    return engine::run_elevated(request).await;
    #[cfg(not(windows))]
    {
        Err("elevation_unsupported: Administrator installs are only available on Windows.".into())
    }
}

/// The settings pages and Steam action that error guidance links to. The app can only
/// name one of these targets; it never passes a URL of its own.
pub fn system_link(target: &str) -> Option<&'static str> {
    match target {
        "steam_verify" => Some("steam://validate/977950"),
        // Steam saves its launch options when it quits, so AMM closes it before writing them.
        "steam_exit" => Some("steam://exit"),
        "steam_open" => Some("steam://open/main"),
        // Starting the game through Steam applies the launch option UnityDoorstop needs.
        "steam_run" => Some("steam://rungameid/977950"),
        "windows_threat" => Some("windowsdefender://threat"),
        "windows_security" => Some("windowsdefender://allowappthroughfolder"),
        "app_management" => {
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_AppBundles")
        }
        _ => None,
    }
}

const FLATPAK_STEAM: &str = "com.valvesoftware.Steam";

/// The `flatpak` arguments for a Steam action on a game that Flatpak Steam owns. The desktop's
/// steam:// handler may belong to a native Steam on the same computer, which would quit, start
/// or launch the wrong client. Steam takes the link as an argument and passes it to the running
/// client; quitting uses its own -shutdown flag.
pub fn flatpak_steam_args(url: &str, game_path: Option<&str>) -> Option<[String; 3]> {
    let path = game_path?;
    if !url.starts_with("steam://") || !path.contains(&format!("/.var/app/{FLATPAK_STEAM}/")) {
        return None;
    }
    let action = if url == "steam://exit" {
        "-shutdown"
    } else {
        url
    };
    Some(["run".into(), FLATPAK_STEAM.into(), action.into()])
}

#[cfg(test)]
mod tests {
    use super::{flatpak_steam_args, system_link};

    #[test]
    fn opens_only_the_named_system_links() {
        assert_eq!(system_link("steam_verify"), Some("steam://validate/977950"));
        assert_eq!(
            system_link("windows_security"),
            Some("windowsdefender://allowappthroughfolder")
        );
        assert!(
            system_link("app_management")
                .unwrap()
                .ends_with("?Privacy_AppBundles")
        );
        assert_eq!(system_link("steam_exit"), Some("steam://exit"));
        assert_eq!(system_link("steam_run"), Some("steam://rungameid/977950"));
        assert!(system_link("https://example.com").is_none());
        assert!(system_link("file:///etc/hosts").is_none());
    }

    #[test]
    fn sends_steam_actions_for_flatpak_games_to_flatpak_steam() {
        let game = "/home/p/.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common/A Dance of Fire and Ice";
        assert_eq!(
            flatpak_steam_args("steam://exit", Some(game)),
            Some([
                "run".into(),
                "com.valvesoftware.Steam".into(),
                "-shutdown".into()
            ])
        );
        assert_eq!(
            flatpak_steam_args("steam://rungameid/977950", Some(game)),
            Some([
                "run".into(),
                "com.valvesoftware.Steam".into(),
                "steam://rungameid/977950".into()
            ])
        );
        assert!(
            flatpak_steam_args(
                "steam://exit",
                Some("/home/p/.steam/steam/steamapps/common/A Dance of Fire and Ice")
            )
            .is_none()
        );
        assert!(flatpak_steam_args("steam://exit", None).is_none());
        assert!(flatpak_steam_args("windowsdefender://threat", Some(game)).is_none());
    }
}
