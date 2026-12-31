use super::{Filter, GameLog, LogSource};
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
    /// Change the search or severity for the selected source.
    Filter(Filter),
    /// Temporarily show a result in the full tail, or return to the results.
    Context(Option<usize>),
    /// Copy all matching entries, including collapsed traces.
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
    Filter,
    Context,
    Copy,
    CopiedTick,
    Reveal,
    Invalidate
);
