mod instance;
pub mod window;
use gpui::App;
pub use instance::Instance;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Give the Windows heaps a chance to decommit unused pages after the guide's
/// short-lived video and image allocations. This is best-effort, once per exit.
#[cfg(windows)]
pub(crate) fn trim_guide_heap() {
    use windows_sys::Win32::System::{
        Memory::{HeapOptimizeResources, HeapSetInformation},
        SystemServices::{
            HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, HEAP_OPTIMIZE_RESOURCES_INFORMATION,
        },
    };
    let info = HEAP_OPTIMIZE_RESOURCES_INFORMATION {
        Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION,
        Flags: 0,
    };
    // SAFETY: This class accepts a null handle for all process heaps. The SDK
    // record and its size remain valid throughout the synchronous call.
    unsafe {
        HeapSetInformation(
            std::ptr::null_mut(),
            HeapOptimizeResources,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info),
        );
    }
}

pub fn archives(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    paths
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && p.is_file())
        .filter_map(|p| std::path::absolute(p).ok())
        .collect()
}
pub fn opened_urls(urls: Vec<String>) -> Vec<PathBuf> {
    archives(
        urls.into_iter()
            .filter_map(|s| url::Url::parse(&s).ok()?.to_file_path().ok()),
    )
}
pub async fn choose_game() -> Option<PathBuf> {
    let dialog = rfd::AsyncFileDialog::new();
    #[cfg(target_os = "macos")]
    let selection = dialog.add_filter("ADOFAI", &["app"]).pick_file().await;
    #[cfg(not(target_os = "macos"))]
    let selection = dialog.pick_folder().await;
    selection.map(|file| file.path().to_path_buf())
}
pub async fn choose_archive() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("UMM Mod Archive", &["zip"])
        .pick_file()
        .await
        .map(|file| file.path().to_path_buf())
}
pub fn open_external(cx: &App, url: &str) -> Result<(), String> {
    let url = amm_effects::net::http::https_url(url)?;
    cx.open_url(url.as_str());
    Ok(())
}
pub fn open_system(cx: &App, target: &str, game_path: Option<&str>) -> Result<(), String> {
    let url = amm_effects::os::links::system_link(target).ok_or("Unknown system link.")?;
    if cfg!(target_os = "linux")
        && let Some(args) = amm_effects::os::steam::flatpak_steam_args(url, game_path)
    {
        let mut child = Command::new("flatpak")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        return Ok(());
    }
    cx.open_url(url);
    Ok(())
}
pub fn reveal(cx: &App, path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("The requested file no longer exists.".into());
    }
    cx.reveal_path(path);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zip_events_accept_only_local_regular_files() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("모드 A.ZiP");
        let other = d.path().join("x.zip.exe");
        std::fs::write(&file, []).unwrap();
        std::fs::write(&other, []).unwrap();
        std::fs::create_dir(d.path().join("folder.zip")).unwrap();
        assert_eq!(
            archives([
                file.clone(),
                other,
                d.path().join("missing.zip"),
                d.path().join("folder.zip")
            ]),
            vec![file.clone()]
        );
        assert_eq!(
            opened_urls(vec![
                url::Url::from_file_path(&file).unwrap().to_string(),
                "https://example.org/mod.zip".into()
            ]),
            vec![file]
        );
    }
}
