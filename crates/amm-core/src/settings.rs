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
