use super::{GameLog, LogSource};

#[derive(Debug, Default, Clone)]
pub struct State {
    pub source: LogSource,
    /// The Logs page is the page on screen.
    pub open: bool,
    /// The detected game that `flow` last reported.
    pub selected: Option<String>,
    /// The game that `result` and `loading` belong to.
    pub game_path: Option<String>,
    pub loading: bool,
    pub result: Option<Result<GameLog, String>>,
    /// The copy button shows its check mark.
    pub copied: bool,
    /// Counts copies, so an older copy's timer cannot clear a newer check mark.
    pub copy_seq: u32,
    /// Counts discarded logs. A view that keeps a scroll position resets it when this changes.
    pub epoch: u32,
}

impl State {
    /// The log text to show, if the file exists.
    pub fn log(&self) -> Option<&GameLog> {
        self.result.as_ref()?.as_ref().ok().filter(|log| log.exists)
    }
    /// Throw the shown log away. The chosen source stays.
    pub(super) fn invalidate(&mut self) {
        *self = Self {
            source: self.source,
            open: self.open,
            selected: self.selected.take(),
            copy_seq: self.copy_seq,
            epoch: self.epoch.wrapping_add(1),
            ..Self::default()
        };
    }
}
