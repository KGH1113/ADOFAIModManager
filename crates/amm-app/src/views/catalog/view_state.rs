use super::search::Input;
use amm_domain::catalog::{Filter, Tag};
use gpui::{Entity, FocusHandle, RenderImage, ScrollHandle};
use std::{collections::HashMap, sync::Arc};

/// What only the window needs for the catalog: scroll, focus, the search box, and what is made
/// from the state (decoded pictures, card text).
#[derive(Default)]
pub struct ViewState {
    pub(super) scroll: ScrollHandle,
    pub(super) search: Option<Entity<Input>>,
    /// The title that gets the focus when the user comes back from a detail.
    pub(crate) title: Option<FocusHandle>,
    pub(super) return_id: Option<String>,
    /// Decoded pictures by address.
    pub(super) images: HashMap<String, Arc<RenderImage>>,
    /// Card text by slug.
    pub(super) summaries: HashMap<String, String>,
    /// Indices into the catalog list, in display order, for one `(list_epoch, filter)`. The
    /// filter/sort itself runs on every render otherwise, scroll frames included.
    pub(super) filtered: Option<(u32, Filter, Vec<u32>)>,
    /// The tag choices for one `list_epoch`, owned so the toolbar need not rebuild them.
    pub(super) tags: Option<(u32, Vec<Tag>)>,
    /// Installed-mod matches as `(catalog index, installed index)` pairs, for one
    /// `(list_epoch, installed signature)`. Matching scans the whole list per mod
    /// (regex identities, URL parses); that is paid once per change, not per frame.
    pub(super) matches: Option<(u32, u64, Vec<(u32, u32)>)>,
    /// The `scroll_epoch` and `list_epoch` of the state this was last in line with.
    pub(super) scroll_epoch: u32,
    pub(super) list_epoch: u32,
}
