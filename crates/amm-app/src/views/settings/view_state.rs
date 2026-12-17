use super::input::{Focus, Tab};
use gpui::{FocusHandle, ScrollHandle};

/// What only the settings window needs: the tab, the keyboard cursor and the focus handles.
pub struct ViewState {
    pub(super) next_tab: Tab,
    pub(super) tab: Tab,
    pub(super) cursor: Option<Focus>,
    pub(super) previous: Option<FocusHandle>,
    pub(super) dialog: Option<FocusHandle>,
    pub(super) language: Option<FocusHandle>,
    pub(crate) notes_scroll: ScrollHandle,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            next_tab: Tab::General,
            tab: Tab::General,
            cursor: None,
            previous: None,
            dialog: None,
            language: None,
            notes_scroll: ScrollHandle::new(),
        }
    }
}

impl ViewState {
    /// The first open of the dialog shows this tab.
    pub(crate) fn open_on(&mut self, tab: Tab) {
        self.next_tab = tab;
    }
    /// The next open of the dialog shows the Updates tab.
    pub(crate) fn show_updates_next(&mut self) {
        self.next_tab = Tab::Updates;
    }
}
