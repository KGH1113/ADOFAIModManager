use amm_legacy::LegacyData;
use serde::{Deserialize, Serialize};

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub const ID: &str = "com.kgh.ADOFAIModManager";
pub const LANGS: [&str; 5] = ["system", "ko", "en", "es", "zh"];

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub welcome_seen: bool,
    pub completed: bool,
    pub game_path: Option<String>,
    pub auto_update: bool,
    /// Announce new versions with a toast while automatic updates are off.
    /// Missing in files from before this option, so the default keeps it on.
    pub update_notify: bool,
    pub account: Option<(String, String)>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            welcome_seen: false,
            completed: false,
            game_path: None,
            auto_update: true,
            update_notify: true,
            account: None,
        }
    }
}
impl Settings {
    pub fn file() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join(ID).join("settings.json"))
    }
    pub fn load(path: &Path) -> Option<Self> {
        let mut s: Self = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        if !LANGS.contains(&s.language.as_str()) {
            s.language = "system".into();
        }
        s.welcome_seen |= s.completed;
        Some(s)
    }
    /// Run before creating the first window, with the profile lock held.
    /// A saved language and auto-update preference must precede the first check.
    pub fn load_or_import(path: &Path, installed: impl FnOnce() -> bool) -> Self {
        Self::load_with(path, amm_legacy::read, installed)
    }

    fn load_with(
        path: &Path,
        legacy: impl FnOnce() -> Option<LegacyData>,
        installed: impl FnOnce() -> bool,
    ) -> Self {
        // Do not resurrect old choices when a native file is corrupt or inaccessible.
        if !matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
            return Self::load(path).unwrap_or_default();
        }

        let data = legacy();
        let account = data
            .as_ref()
            .and_then(|d| d.steam_account.as_ref())
            .map(|a| (a.path.clone(), a.id.clone()));
        let settings = match data.and_then(|d| d.preferences) {
            Some(p) => Self {
                language: p.language.as_str().into(),
                welcome_seen: p.welcome_seen || p.completed,
                completed: p.completed,
                game_path: p.game_path,
                auto_update: p.auto_update,
                update_notify: true,
                account,
            },
            None => Self {
                // Confirm an existing installation without inventing completion history.
                welcome_seen: installed(),
                account,
                ..Self::default()
            },
        };
        if let Err(error) = settings.save(path) {
            eprintln!("Could not persist initial settings: {}", error.kind());
        }
        settings
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut tmp, self)?;
        tmp.persist(path)?;
        Ok(())
    }
    pub fn account_for(&self, path: Option<&str>) -> Option<&str> {
        self.account
            .as_ref()
            .filter(|(game, _)| Some(game.as_str()) == path)
            .map(|(_, id)| id.as_str())
    }
}

pub struct Locale {
    lang: String,
    dict: HashMap<String, String>,
}
impl Locale {
    pub fn new(lang: &str) -> Self {
        let raw = if lang == "system" {
            sys_locale::get_locale().unwrap_or_default()
        } else {
            lang.into()
        };
        let lang = raw
            .split(['-', '_'])
            .next()
            .filter(|s| matches!(*s, "es" | "ko" | "zh"))
            .unwrap_or("en");
        let mut dict = HashMap::<String, String>::new();
        macro_rules! add {
            ($l:literal) => {{
                for data in [
                    include_str!(concat!("../locales/", $l, "/common.json")),
                    include_str!(concat!("../locales/", $l, "/element-tour.json")),
                ] {
                    dict.extend(serde_json::from_str::<HashMap<String, String>>(data).unwrap());
                }
            }};
        }
        add!("en");
        match lang {
            "ko" => add!("ko"),
            "es" => add!("es"),
            "zh" => add!("zh"),
            _ => {}
        }
        Self {
            lang: lang.into(),
            dict,
        }
    }
    pub fn language(&self) -> &str {
        &self.lang
    }
    pub fn has(&self, key: &str) -> bool {
        self.dict.contains_key(key)
    }
    pub fn t(&self, key: &str) -> String {
        self.dict.get(key).cloned().unwrap_or_else(|| key.into())
    }
    pub fn format(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut text = self.t(key);
        if let Some((_, count)) = vars.iter().find(|(name, _)| *name == "count") {
            let plural = if matches!(self.lang.as_str(), "ko" | "zh") || *count != "1" {
                "other"
            } else {
                "one"
            };
            if let Some(v) = self.dict.get(&format!("{key}_{plural}")) {
                text = v.clone()
            }
        }
        for (name, value) in vars {
            text = text.replace(&format!("{{{{{name}}}}}"), value);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_before_first_render() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("config/prefs.json");
        let mut p = Settings {
            language: "ko".into(),
            ..Default::default()
        };
        assert!(p.auto_update);
        p.save(&path).unwrap();
        p.auto_update = false;
        p.account = Some(("game".into(), "12".into()));
        p.save(&path).unwrap();
        let p = Settings::load(&path).unwrap();
        assert!(!p.auto_update);
        assert_eq!(p.account_for(Some("other")), None);
        assert_eq!(p.account_for(Some("game")), Some("12"));
        assert_eq!(
            Locale::new(&p.language).t("updates.confirmTitle"),
            "새 버전이 나왔어요"
        );
    }
    #[test]
    fn update_notifications_default_on_for_older_files_and_persist_off() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.json");
        std::fs::write(&path, r#"{"language":"ko","autoUpdate":false}"#).unwrap();
        let mut p = Settings::load(&path).unwrap();
        assert!(!p.auto_update && p.update_notify);
        p.update_notify = false;
        p.save(&path).unwrap();
        let p = Settings::load(&path).unwrap();
        assert!(!p.auto_update && !p.update_notify);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("\"updateNotify\": false")
        );
    }
    #[test]
    fn first_run_imports_both_entries_once_before_selecting_the_locale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("amm/settings.json");
        let settings = Settings::load_with(
            &path,
            || {
                Some(LegacyData {
                    preferences: Some(amm_legacy::Preferences {
                        completed: true,
                        welcome_seen: false,
                        game_path: Some("게임.app".into()),
                        language: amm_legacy::Language::Ko,
                        auto_update: false,
                    }),
                    steam_account: Some(amm_legacy::SteamAccount {
                        id: "0012".into(),
                        path: "게임.app".into(),
                    }),
                })
            },
            || panic!("old preferences take precedence over automatic detection"),
        );
        assert_eq!(
            Locale::new(&settings.language).t("updates.confirmTitle"),
            "새 버전이 나왔어요"
        );
        assert!(settings.completed && settings.welcome_seen);
        let saved = Settings::load_with(&path, || panic!("already imported"), || panic!());
        assert_eq!(saved.language, "ko");
        assert!(!saved.auto_update);
        assert!(
            saved.update_notify,
            "Tauri had no notification option, so keep it on"
        );
        assert_eq!(saved.game_path.as_deref(), Some("게임.app"));
        assert_eq!(saved.account_for(saved.game_path.as_deref()), Some("0012"));
        assert_eq!(saved.account_for(Some("other.app")), None);
    }

    #[test]
    fn account_only_import_uses_detection_without_overriding_the_game_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        Settings::load_with(
            &path,
            || {
                Some(LegacyData {
                    preferences: None,
                    steam_account: Some(amm_legacy::SteamAccount {
                        id: "12".into(),
                        path: "game".into(),
                    }),
                })
            },
            || true,
        );
        let saved = Settings::load(&path).unwrap();
        assert!(saved.welcome_seen && !saved.completed);
        assert!(saved.game_path.is_none());
        assert_eq!(saved.account_for(None), None);
        assert_eq!(saved.account_for(Some("game")), Some("12"));
        assert!(saved.auto_update);
    }

    #[test]
    fn absent_legacy_data_only_skips_welcome_for_installed_umm() {
        for installed in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            Settings::load_with(&path, || None, || installed);
            let saved = Settings::load(&path).unwrap();
            assert_eq!(saved.welcome_seen, installed);
            assert!(!saved.completed);
            assert!(saved.auto_update);
            assert_eq!(saved.language, "system");
            assert_eq!(saved.account, None);
        }
    }

    #[test]
    fn malformed_native_file_is_not_replaced_by_legacy_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{").unwrap();
        let prefs = Settings::load_with(&path, || panic!(), || panic!());
        assert_eq!(prefs.language, "system");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    }

    #[test]
    fn locale_keys_are_in_sync() {
        use std::collections::BTreeSet;
        fn keys(data: &str) -> BTreeSet<String> {
            serde_json::from_str::<HashMap<String, String>>(data)
                .unwrap()
                .into_keys()
                .collect()
        }
        macro_rules! check {
            ($name:literal) => {{
                let en = keys(include_str!(concat!("../locales/en/", $name)));
                assert_eq!(en, keys(include_str!(concat!("../locales/es/", $name))));
                assert_eq!(en, keys(include_str!(concat!("../locales/ko/", $name))));
                assert_eq!(en, keys(include_str!(concat!("../locales/zh/", $name))));
            }};
        }
        check!("common.json");
        check!("element-tour.json");
    }

    #[test]
    fn english_plurals_and_fallback() {
        let l = Locale::new("fr-CA");
        assert_eq!(l.language(), "en");
        assert_eq!(l.format("mods.count", &[("count", "1")]), "1 mod installed");
        assert_eq!(
            l.format("mods.count", &[("count", "2")]),
            "2 mods installed"
        );
        assert_eq!(Locale::new("es-MX").language(), "es");
    }

    #[test]
    fn all_locales_interpolate() {
        for lang in ["ko-KR", "zh-Hans", "es-ES", "en", "fr"] {
            assert!(
                Locale::new(lang)
                    .format("updates.ready", &[("version", "9.0")])
                    .contains("9.0")
            );
        }
    }
}
