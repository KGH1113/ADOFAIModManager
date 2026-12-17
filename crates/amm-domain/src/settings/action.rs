use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Action {
    /// The user picked a language in a picker: an index into `LANGS`.
    ChooseLanguage(usize),
    ToggleAutoUpdate,
    ToggleUpdateNotify,
    /// A game folder was accepted.
    RememberGame(String),
    /// The Steam account to launch with, for the game at this path.
    RememberAccount {
        path: String,
        id: String,
    },
    /// The welcome screen appeared for the first time.
    SeeWelcome,
    /// The guide was finished.
    CompleteGuide,
    /// "Show the welcome again".
    Replay,
    /// The file write finished.
    Saved(Result<(), String>),
}
names!(
    "Settings",
    Action,
    ChooseLanguage,
    ToggleAutoUpdate,
    ToggleUpdateNotify,
    RememberGame,
    RememberAccount,
    SeeWelcome,
    CompleteGuide,
    Replay,
    Saved
);
