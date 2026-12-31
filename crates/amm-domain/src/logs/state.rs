use super::{Filter, GameLog, LogSource, Rows};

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
    pub updated_ms: Option<u64>,
    pub rows: Rows,
    pub(super) index: super::viewer::Index,
    pub(super) filters: [Filter; 2],
    /// One-based line in the current tail. The source's filter is suspended in context.
    pub context: Option<usize>,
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
    pub fn filter(&self) -> &Filter {
        static ALL: Filter = Filter {
            query: String::new(),
            severity: None,
        };
        if self.context.is_some() {
            &ALL
        } else {
            &self.filters[self.source as usize]
        }
    }

    pub(super) fn rebuild(&mut self) {
        self.copied = false;
        self.rows = self.log().map_or_else(Rows::default, |log| {
            self.index.project(&log.text, self.filter())
        });
    }

    /// Keep independent filters when changing tabs within the same game.
    pub(super) fn invalidate(&mut self) {
        let filters = if self.open && self.game_path == self.selected {
            std::mem::take(&mut self.filters)
        } else {
            Default::default()
        };
        *self = Self {
            source: self.source,
            filters,
            open: self.open,
            selected: self.selected.take(),
            copy_seq: self.copy_seq,
            epoch: self.epoch.wrapping_add(1),
            ..Self::default()
        };
    }
}
