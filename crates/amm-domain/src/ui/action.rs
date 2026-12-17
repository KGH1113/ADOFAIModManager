use super::state::Page;
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Action {
    /// Show another page. `flow` closes the page that was shown and opens the new one.
    Navigate(Page),
    OpenSettings,
    CloseSettings,
    /// Show the toast. A newer one replaces the older.
    Notify {
        title: &'static str,
        message: &'static str,
    },
    DismissNotice,
    /// The toast's timer. `seq` is the toast it was set for.
    NoticeTick(u64),
    /// The window's size class changed.
    SetCompact(bool),
}
names!(
    "Ui",
    Action,
    Navigate,
    OpenSettings,
    CloseSettings,
    Notify,
    DismissNotice,
    NoticeTick,
    SetCompact
);
