use gpui::ScrollHandle;

#[derive(Default)]
pub struct ViewState {
    pub(super) scroll: ScrollHandle,
    /// The `epoch` of the log the scroll position belongs to.
    pub(super) epoch: u32,
}
