use super::search::Input;
use gpui::{Entity, FocusHandle, RenderImage, ScrollHandle};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// What only the window needs for the catalog: scroll, focus, the search box, and what is made
/// from the state (decoded pictures, card text).
#[derive(Default)]
pub struct ViewState {
    pub(super) scroll: ScrollHandle,
    pub(super) search: Option<Entity<Input>>,
    /// The title that gets the focus when the user comes back from a detail.
    pub(super) title: Option<FocusHandle>,
    pub(super) return_id: Option<String>,
    /// Decoded pictures by address.
    pub(super) images: HashMap<String, Arc<RenderImage>>,
    /// Pictures being decoded now.
    pub(super) decoding: HashSet<String>,
    /// Card text by slug.
    pub(super) summaries: HashMap<String, String>,
    /// The `scroll_epoch` and `list_epoch` of the state this was last in line with.
    pub(super) scroll_epoch: u32,
    pub(super) list_epoch: u32,
}
