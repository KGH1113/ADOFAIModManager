use super::search::Input;
use amm_domain::catalog::Tag;
use gpui::{Entity, FocusHandle, ListState, RenderImage};
use std::{collections::HashMap, sync::Arc};

/// What only the window needs for the catalog: scroll, focus, the search box, and what is made
/// from the state (decoded pictures, card text).
#[derive(Default)]
pub struct ViewState {
    pub(super) scroll: Option<ListState>,
    pub(super) search: Option<Entity<Input>>,
    /// The title that gets the focus when the user comes back from a detail.
    pub(crate) title: Option<FocusHandle>,
    pub(super) return_id: Option<String>,
    /// Decoded pictures by address.
    pub(super) images: HashMap<String, Arc<RenderImage>>,
    /// Card text by slug.
    pub(super) summaries: HashMap<String, String>,
    pub(super) tags: Vec<Tag>,
    /// Catalog slug to position in the current game snapshot.
    pub(super) installed: HashMap<String, usize>,
    pub(super) game_revision: u32,
    /// The `scroll_epoch` and `list_epoch` of the state this was last in line with.
    pub(super) scroll_epoch: u32,
    pub(super) list_epoch: u32,
}
