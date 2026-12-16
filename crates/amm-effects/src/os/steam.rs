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
    use super::*;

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
