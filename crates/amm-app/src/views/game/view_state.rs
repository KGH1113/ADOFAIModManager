use amm_domain::Platform;
use gpui::Pixels;
use std::{cell::Cell, rc::Rc};

/// What only the window needs for the install page, its dialogs and the launch button.
#[derive(Default)]
pub struct ViewState {
    /// Where the open dialog's top edge is, so growing its details does not move the toggle.
    pub(super) dialog_top: Rc<Cell<Pixels>>,
    /// The mouse is over the sidebar's launch button.
    pub(crate) hovered: bool,
    /// A tool may make the window pretend to run on this platform.
    pub(crate) platform: Option<Platform>,
}
