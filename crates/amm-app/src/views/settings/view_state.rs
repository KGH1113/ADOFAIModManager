use super::input::{Focus, Tab};
use crate::views::app_update::preview;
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
        let next_tab = match preview::scene().as_deref() {
            Some("61-about") => Tab::About,
            Some("61-settings" | "61-general" | "61-language") => Tab::General,
            Some(scene)
                if scene.starts_with("61-")
                    || matches!(scene, "63-settings" | "63-check-error" | "64-settings") =>
            {
                Tab::Updates
            }
            _ => Tab::General,
        };
        Self {
            next_tab,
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
    /// The next open of the dialog shows the Updates tab.
    pub(crate) fn show_updates_next(&mut self) {
        self.next_tab = Tab::Updates;
    }
}
