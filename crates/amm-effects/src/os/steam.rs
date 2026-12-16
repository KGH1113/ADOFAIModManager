use amm_domain::game::launch::{LogWatch, SteamStage};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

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

const TAIL_BYTES: u64 = 64 * 1024;

/// Start watching Steam's console log for the launch that is about to be sent (Linux only).
pub fn watch_launch(game_path: &str) -> Option<LogWatch> {
    watch_in(&std::env::home_dir()?, game_path)
}

fn watch_in(home: &Path, game_path: &str) -> Option<LogWatch> {
    // Follow the same Steam client as the launch URI, including systems with both.
    let url = crate::os::links::system_link("steam_run")?;
    let root = if let Some([_, id, _]) = flatpak_steam_args(url, Some(game_path)) {
        home.join(".var/app").join(id).join(".local/share/Steam")
    } else if home.join(".steam/steam").is_dir() {
        home.join(".steam/steam")
    } else {
        home.join(".local/share/Steam")
    };
    let path = root.join("logs/console_log.txt");
    // Bookmark EOF before dispatch. Old launches must not delay a failed one.
    let offset = match fs::metadata(&path) {
        Ok(meta) if meta.is_file() => meta.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        _ => return None,
    };
    Some(LogWatch {
        path: path.to_string_lossy().into_owned(),
        offset,
    })
}

/// How far the launch got, by what Steam wrote to its log since the watch began.
pub fn launch_stage(watch: &LogWatch) -> Option<SteamStage> {
    let meta = fs::metadata(&watch.path).ok()?;
    if !meta.is_file() || meta.len() <= watch.offset {
        return None;
    }
    let mut file = File::open(&watch.path).ok()?;
    let start = watch.offset.max(meta.len().saturating_sub(TAIL_BYTES));
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes).ok()?;
    latest_stage(&String::from_utf8_lossy(&bytes))
}

fn latest_stage(tail: &str) -> Option<SteamStage> {
    let action = tail.lines().rev().find_map(|line| {
        let (_, event) = line.split_once("] GameAction [AppID 977950, ActionID ")?;
        let (id, action) = event.split_once("] : LaunchApp ")?;
        id.parse::<u64>().ok()?;
        Some(action)
    })?;
    if action.starts_with("waiting for user response to ") {
        return Some(SteamStage::WaitingForUser);
    }
    match action
        .strip_prefix("changed task to ")?
        .split_whitespace()
        .next()?
    {
        "DownloadingDepots" => Some(SteamStage::Downloading),
        "CheckShaderDepotManifest"
        | "ProcessingShaderCache"
        | "RunningInstallScript"
        | "SynchronizingCloud"
        | "SynchronizingStats" => Some(SteamStage::Preparing),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const DOWNLOAD: &str = "[2026-12-14 13:19:02] GameAction [AppID 977950, ActionID 1] : LaunchApp changed task to DownloadingDepots with \"\"\n";

    #[test]
    fn watches_only_new_launch_events_in_the_selected_client() {
        let home = tempfile::tempdir().unwrap();
        let path = home
            .path()
            .join(".var/app/com.valvesoftware.Steam/.local/share/Steam/logs/console_log.txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, DOWNLOAD).unwrap();
        let log = watch_in(
            home.path(),
            "/home/me/.var/app/com.valvesoftware.Steam/game",
        )
        .unwrap();
        let native = watch_in(home.path(), "/games/game").unwrap();
        assert_eq!(launch_stage(&log), None);
        let mut file = File::options().append(true).open(&path).unwrap();
        file.write_all(DOWNLOAD.as_bytes()).unwrap();
        assert_eq!(launch_stage(&log), Some(SteamStage::Downloading));
        assert_eq!(launch_stage(&native), None);
        file.write_all(
            DOWNLOAD
                .replace("DownloadingDepots", "Completed")
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(launch_stage(&log), None);
    }

    #[test]
    fn steam_cloud_prompt_pauses_the_launch_until_steam_moves_on() {
        let waiting = r#"[2026-12-16 05:15:13] GameAction [AppID 977950, ActionID 1] : LaunchApp waiting for user response to SynchronizingCloud "syncfailed""#;
        let cloud = DOWNLOAD.replace("DownloadingDepots", "SynchronizingCloud");
        assert_eq!(
            latest_stage(&format!("{cloud}{waiting}")),
            Some(SteamStage::WaitingForUser)
        );
        assert_eq!(
            latest_stage(&format!("{waiting}\n{cloud}")),
            Some(SteamStage::Preparing)
        );
        assert_eq!(latest_stage(&waiting.replace("977950", "12345")), None);
    }

    #[test]
    fn only_recognized_preparation_tasks_for_this_game_extend_the_wait() {
        let other = DOWNLOAD.replace("977950", "9779500");
        assert_eq!(latest_stage(&other), None);
        assert_eq!(
            latest_stage(&format!("{DOWNLOAD}{other}")),
            Some(SteamStage::Downloading)
        );
        assert_eq!(
            latest_stage(&DOWNLOAD.replace("DownloadingDepots", "ProcessingShaderCache")),
            Some(SteamStage::Preparing)
        );
        for stage in ["WaitingGameWindow", "Cancelled", "Unknown"] {
            let end = DOWNLOAD.replace("DownloadingDepots", stage);
            assert_eq!(latest_stage(&format!("{DOWNLOAD}{end}")), None);
        }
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
