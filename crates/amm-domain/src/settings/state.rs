use super::Settings;
use crate::i18n::Locale;
use std::sync::Arc;

/// The saved settings and the language they select.
#[derive(Debug, Clone)]
pub struct State {
    /// What `settings.json` holds. Change it with an `Action`, which saves the file.
    pub prefs: Settings,
    /// The language the screens use. Follows `prefs.language`.
    pub locale: Arc<Locale>,
    /// The operating system's language, read once at the start. `"system"` follows it.
    pub system_locale: Option<String>,
    /// The number of saves asked for. The latest one is the one to keep if writes overlap.
    pub saves: u64,
}

impl Default for State {
    fn default() -> Self {
        Self::new(Settings::default(), None)
    }
}

impl State {
    pub fn new(prefs: Settings, system_locale: Option<String>) -> Self {
        let locale = Arc::new(Locale::new(&prefs.language, system_locale.as_deref()));
        Self {
            prefs,
            locale,
            system_locale,
            saves: 0,
        }
    }

    pub fn t(&self, key: &str) -> String {
        self.locale.t(key)
    }
}
