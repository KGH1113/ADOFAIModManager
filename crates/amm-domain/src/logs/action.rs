use super::{GameLog, LogSource};
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Action {
    /// The Logs page was opened.
    Open,
    /// The user left the Logs page.
    Close,
    /// The user picked a source in the picker.
    Select(LogSource),
    Refresh,
    /// `flow`: the detected game changed.
    GameChanged(Option<String>),
    Loaded {
        source: LogSource,
        game_path: String,
        result: Result<GameLog, String>,
    },
    /// Copy the log text to the clipboard.
    Copy,
    /// The copy check mark times out. Carries the copy it belongs to.
    CopiedTick(u32),
    /// Show the log file in the file manager.
    Reveal,
    /// The mods changed, and the UMM log with them: read the log again.
    Invalidate,
}
names!(
    "Logs",
    Action,
    Open,
    Close,
    Select,
    Refresh,
    GameChanged,
    Loaded,
    Copy,
    CopiedTick,
    Reveal,
    Invalidate
);
