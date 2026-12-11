// Its tests use Unix paths, which are not absolute on Windows.
#[cfg(any(target_os = "linux", all(test, unix)))]
mod appimage_fonts;
mod downloads;
mod element_note;
mod engine;
#[cfg(any(target_os = "linux", test))]
mod linux_package;
mod updates;
mod window_sizing;

use downloads::Downloads;
use engine::{Action, EngineRequest};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct Runtime {
    engine: tokio::sync::Mutex<()>,
    downloads: Downloads,
    imports: Mutex<Vec<String>>,
}

#[tauri::command]
async fn engine_request(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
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
    engine::run(&app, request, downloaded).await
}

/// Polled while the window is visible, without taking the engine lock.
#[tauri::command]
async fn game_running(app: tauri::AppHandle) -> Result<bool, String> {
    engine::game_running(&app).await
}

/// Polled while Steam quits for the launch option, without taking the engine lock.
#[tauri::command]
async fn steam_running(app: tauri::AppHandle) -> Result<bool, String> {
    engine::steam_running(&app).await
}

#[tauri::command]
async fn catalog_fetch() -> Result<serde_json::Value, String> {
    downloads::catalog().await
}

#[tauri::command]
async fn catalog_details(slug: String) -> Result<serde_json::Value, String> {
    downloads::catalog_details(&slug).await
}

#[tauri::command]
async fn download_mod(
    state: State<'_, Runtime>,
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

#[tauri::command]
async fn cancel_download(state: State<'_, Runtime>, request_id: String) -> Result<(), String> {
    if let Some(cancellation) = state.downloads.pending.lock().await.get(&request_id) {
        cancellation.cancel();
    }
    Ok(())
}

#[tauri::command]
async fn discard_download(state: State<'_, Runtime>, token: String) -> Result<(), String> {
    state.downloads.files.lock().await.remove(&token);
    Ok(())
}

#[tauri::command]
fn open_external(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let url = downloads::https_url(&url)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Runs one UMM install with administrator rights. Only installs may be elevated,
/// and only on Windows, where folder permissions are the usual reason to need it.
#[tauri::command]
async fn engine_request_elevated(
    app: tauri::AppHandle,
    state: State<'_, Runtime>,
    request: EngineRequest,
) -> Result<serde_json::Value, String> {
    if !matches!(request.action, Action::Install) || request.download_token.is_some() {
        return Err("Only UMM installs can run with administrator rights.".into());
    }
    let _guard = state.engine.lock().await;
    #[cfg(windows)]
    return engine::run_elevated(&app, request).await;
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("elevation_unsupported: Administrator installs are only available on Windows.".into())
    }
}

/// The settings pages and Steam action that error guidance links to. The app can only
/// name one of these targets; it never passes a URL of its own.
fn system_link(target: &str) -> Option<&'static str> {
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
fn flatpak_steam_args(url: &str, game_path: Option<&str>) -> Option<[String; 3]> {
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

#[tauri::command]
fn open_system_link(
    app: tauri::AppHandle,
    target: String,
    game_path: Option<String>,
) -> Result<(), String> {
    let url = system_link(&target).ok_or("Unknown system link.")?;
    if cfg!(target_os = "linux") {
        if let Some(args) = flatpak_steam_args(url, game_path.as_deref()) {
            let mut child = std::process::Command::new("flatpak")
                .args(args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            // `flatpak run` stays until a Steam it started quits; reap it without waiting here.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal_path(app: tauri::AppHandle, path: String) -> Result<(), String> {
    if !std::path::PathBuf::from(&path).exists() {
        return Err("The requested file no longer exists.".into());
    }
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn runtime_info(app: tauri::AppHandle) -> serde_json::Value {
    #[cfg(target_os = "linux")]
    let linux_package = linux_package::recommended();
    #[cfg(not(target_os = "linux"))]
    let linux_package: Option<&str> = None;
    serde_json::json!({
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "version": app.package_info().version.to_string(),
        // "appimage", "deb", "rpm", "nsis", "app", ... as stamped by the bundler.
        "bundle": tauri::utils::platform::bundle_type().map(|bundle| bundle.to_string()),
        "linuxPackage": linux_package,
    })
}

#[tauri::command]
fn take_open_files(state: State<'_, Runtime>) -> Vec<String> {
    std::mem::take(&mut *state.imports.lock().unwrap())
}

fn queue_imports(app: &tauri::AppHandle, paths: impl IntoIterator<Item = String>) {
    let files: Vec<_> = paths
        .into_iter()
        .filter(|p| std::path::PathBuf::from(p).is_file() && p.to_lowercase().ends_with(".zip"))
        .collect();
    if files.is_empty() {
        return;
    }
    app.state::<Runtime>().imports.lock().unwrap().extend(files);
    let _ = app.emit("open-mod-files", ());
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn run() {
    // Avoid WebKitGTK DMA-BUF/EGL renderer failures on some Linux GPU setups.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    #[cfg(target_os = "linux")]
    appimage_fonts::hide_color_fonts();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            queue_imports(app, args.into_iter().skip(1));
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Updates::default())
        .manage(Runtime::default())
        .invoke_handler(tauri::generate_handler![
            engine_request,
            game_running,
            steam_running,
            catalog_fetch,
            catalog_details,
            download_mod,
            cancel_download,
            discard_download,
            open_external,
            open_system_link,
            engine_request_elevated,
            reveal_path,
            runtime_info,
            element_note::element_note_keys,
            element_note::save_element_note_keys,
            updates::check_app_update,
            updates::download_app_update,
            updates::install_app_update,
            take_open_files
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window_sizing::initialize(&window)?;
            }
            queue_imports(app.handle(), std::env::args().skip(1));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Unable to start ADOFAI Mod Manager");
    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = _event {
            queue_imports(
                _app,
                urls.iter()
                    .filter_map(|url| url.to_file_path().ok())
                    .map(|path| path.to_string_lossy().into_owned()),
            );
        }
    });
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
        assert!(system_link("app_management")
            .unwrap()
            .ends_with("?Privacy_AppBundles"));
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
        assert!(flatpak_steam_args(
            "steam://exit",
            Some("/home/p/.steam/steam/steamapps/common/A Dance of Fire and Ice")
        )
        .is_none());
        assert!(flatpak_steam_args("steam://exit", None).is_none());
        assert!(flatpak_steam_args("windowsdefender://threat", Some(game)).is_none());
    }
}
