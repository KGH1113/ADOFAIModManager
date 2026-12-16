//! 저장되는 설정 값. 파일 읽기와 쓰기는 `amm-effects`의 `storage::settings_file`이 담당한다.
pub mod action;
pub mod effect;
pub mod state;
pub mod update;
pub use action::Action;
pub use effect::Effect;
use serde::{Deserialize, Serialize};
pub use state::State;
pub use update::update;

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
    /// Fix up a freshly parsed file: unknown languages fall back to the system language and
    /// a completed guide implies that the welcome screen was seen.
    pub fn normalized(mut self) -> Self {
        if !LANGS.contains(&self.language.as_str()) {
            self.language = "system".into();
        }
        self.welcome_seen |= self.completed;
        self
    }
    pub fn account_for(&self, path: Option<&str>) -> Option<&str> {
        account_for(self.account.as_ref(), path)
    }
}

/// The saved Steam account id, if it was saved for exactly this game path.
pub fn account_for<'a>(
    account: Option<&'a (String, String)>,
    path: Option<&str>,
) -> Option<&'a str> {
    account
        .filter(|(game, _)| Some(game.as_str()) == path)
        .map(|(_, id)| id.as_str())
}
