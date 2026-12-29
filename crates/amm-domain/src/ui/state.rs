//! What the window shows that no feature owns: the page, the toast, the size class.
use super::action::Action;

/// A page of the sidebar. Saving it is the caller's business.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    #[default]
    Install,
    Catalog,
    Mods,
    Presets,
    Logs,
}

/// The dismissible toast at the bottom of the window. Both strings are i18n keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: &'static str,
    pub message: &'static str,
    /// Which `Notify` made it, so only its own timer takes it down.
    pub seq: u64,
}

/// How long the toast stays when nobody dismisses it.
pub const NOTICE_MS: u64 = 6000;

#[derive(Debug, Default, Clone)]
pub struct State {
    /// The settings dialog is open.
    pub settings_open: bool,
    pub page: Page,
    /// The page before the last `Navigate`. `flow` closes it and opens the new one.
    pub previous: Page,
    pub notice: Option<Notice>,
    /// The window is short, so the layouts use their compact spacing.
    pub compact: bool,
    /// A hold on the window that no feature's own operation backs. Only a preview scene sets it,
    /// to show a locked window. Read it through `AppState::busy`, which also counts the holds of
    /// the game and the welcome guide.
    pub busy: Option<&'static str>,
    /// The feature actions `flow` applied for the last `Navigate`, in order (`"Logs::Close"`).
    /// The trace prints them, and the tests read the order from here.
    pub applied: Vec<&'static str>,
    pub(super) seq: u64,
    pub(super) timers: Vec<(u64, Action)>,
}

impl State {
    /// The timers asked for since the last call. `flow` schedules them.
    pub fn take_timers(&mut self) -> Vec<(u64, Action)> {
        std::mem::take(&mut self.timers)
    }
}
