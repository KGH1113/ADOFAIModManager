//! 문자열 표 조회와 `{{변수}}` 치환. 운영체제 언어는 호출자가 읽어서 넘긴다.
use std::collections::HashMap;

pub struct Locale {
    lang: String,
    dict: HashMap<String, String>,
}
impl std::fmt::Debug for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Locale")
            .field("lang", &self.lang)
            .finish_non_exhaustive()
    }
}
impl Locale {
    /// `system` is the operating system's locale. It is only read when `lang` is `"system"`.
    pub fn new(lang: &str, system: Option<&str>) -> Self {
        let raw = if lang == "system" {
            system.unwrap_or_default()
        } else {
            lang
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
        let l = Locale::new("fr-CA", None);
        assert_eq!(l.language(), "en");
        assert_eq!(l.format("mods.count", &[("count", "1")]), "1 mod installed");
        assert_eq!(
            l.format("mods.count", &[("count", "2")]),
            "2 mods installed"
        );
        assert_eq!(Locale::new("es-MX", None).language(), "es");
    }

    #[test]
    fn all_locales_interpolate() {
        for lang in ["ko-KR", "zh-Hans", "es-ES", "en", "fr"] {
            assert!(
                Locale::new(lang, None)
                    .format("updates.ready", &[("version", "9.0")])
                    .contains("9.0")
            );
        }
    }

    #[test]
    fn system_language_comes_from_the_caller() {
        assert_eq!(Locale::new("system", Some("ko-KR")).language(), "ko");
        assert_eq!(Locale::new("system", Some("zh_CN")).language(), "zh");
        assert_eq!(Locale::new("system", None).language(), "en");
        // An explicit language ignores the system value.
        assert_eq!(Locale::new("es", Some("ko-KR")).language(), "es");
    }
}
