//! The AppImage ships WebKitGTK from the Ubuntu 22.04 build host but loads the
//! system FreeType. On newer distributions (Fedora 44, for example) that pairing
//! aborts the web process the first time it draws a COLRv1 color emoji font.
//! Hiding color fonts from fontconfig makes WebKit draw emoji with the bundled
//! monochrome font instead. deb and rpm installs use the distribution's own
//! WebKitGTK, so they are left alone.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

const SYSTEM_CONFIG: &str = "/etc/fonts/fonts.conf";

// Loads the normal system and user configuration, then drops every font with
// color glyphs (COLR, CBDT, sbix) before WebKit can choose one as a fallback.
const CONFIG: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <include ignore_missing="yes">/etc/fonts/fonts.conf</include>
  <selectfont>
    <rejectfont>
      <pattern><patelt name="color"><bool>true</bool></patelt></pattern>
    </rejectfont>
  </selectfont>
</fontconfig>
"#;

/// Must run before any other thread starts, because it changes the environment.
#[cfg(target_os = "linux")]
pub fn hide_color_fonts() {
    let Some(path) = override_path(|name| std::env::var_os(name)) else {
        return;
    };
    if !Path::new(SYSTEM_CONFIG).is_file() {
        return;
    }
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, CONFIG));
    if written.is_ok() {
        // WebKit's web process inherits this when it starts.
        std::env::set_var("FONTCONFIG_FILE", &path);
    }
}

/// Where to write the override, or `None` when it must not be applied.
fn override_path(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    env("APPIMAGE")?;
    let cache = env("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    let path = cache
        .join("com.kgh.ADOFAIModManager")
        .join("fontconfig-no-color.conf");
    match env("FONTCONFIG_FILE") {
        // An update restart inherits our own override; any other value is the user's choice.
        Some(current) if Path::new(&current) != path => None,
        _ => Some(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path_for(vars: &[(&str, &str)]) -> Option<PathBuf> {
        override_path(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    const OWN: &str = "/home/u/.cache/com.kgh.ADOFAIModManager/fontconfig-no-color.conf";

    #[test]
    fn applies_only_inside_an_appimage() {
        assert_eq!(path_for(&[("HOME", "/home/u")]), None);
        assert_eq!(
            path_for(&[("APPIMAGE", "/a.AppImage"), ("HOME", "/home/u")]),
            Some(PathBuf::from(OWN))
        );
    }

    #[test]
    fn prefers_an_absolute_xdg_cache_home() {
        let base = [("APPIMAGE", "/a.AppImage"), ("HOME", "/home/u")];
        assert_eq!(
            path_for(&[base[0], base[1], ("XDG_CACHE_HOME", "/var/cache/u")]),
            Some(PathBuf::from(
                "/var/cache/u/com.kgh.ADOFAIModManager/fontconfig-no-color.conf"
            ))
        );
        assert_eq!(
            path_for(&[base[0], base[1], ("XDG_CACHE_HOME", "relative")]),
            Some(PathBuf::from(OWN))
        );
    }

    #[test]
    fn keeps_a_user_config_but_reapplies_its_own_after_restart() {
        let base = [("APPIMAGE", "/a.AppImage"), ("HOME", "/home/u")];
        assert_eq!(
            path_for(&[base[0], base[1], ("FONTCONFIG_FILE", "/home/u/fonts.conf")]),
            None
        );
        assert_eq!(
            path_for(&[base[0], base[1], ("FONTCONFIG_FILE", OWN)]),
            Some(PathBuf::from(OWN))
        );
    }

    #[test]
    fn config_includes_the_system_file_it_checks_for() {
        assert!(CONFIG.contains(&format!(">{SYSTEM_CONFIG}</include>")));
    }
}
