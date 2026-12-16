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

#[cfg(test)]
mod tests {
    use super::*;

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
}
