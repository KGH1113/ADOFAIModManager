use super::{CatalogMod, Detail, Sort};
use crate::trace::names;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Action {
    /// The Catalog page was opened.
    Open,
    /// The user left the Catalog page.
    Close,
    /// Read the list again.
    Refresh,
    Search(String),
    SortBy(Sort),
    /// Show one tag, or all of them.
    FilterTag(Option<i64>),
    ClearFilters,
    /// The user scrolled near the end of the cards: show more.
    ShowMore,
    /// Positions of the cards the window currently shows, in filter order.
    VisibleCards(std::ops::Range<usize>),
    OpenDetail(String),
    CloseDetail,
    /// Show the release with this id in the detail.
    PickVersion(String),
    /// Read the selected mod's detail again.
    RetryDetail,
    ListLoaded {
        request: u32,
        result: Result<Vec<CatalogMod>, String>,
    },
    DetailLoaded {
        slug: String,
        request: u32,
        result: Result<Box<Detail>, String>,
    },
    ArtworkLoaded {
        url: String,
        request: u32,
        result: Result<Arc<[u8]>, String>,
    },
    /// The view tried to decode a picture.
    ArtworkDecoded {
        url: String,
        request: u32,
        ok: bool,
    },
}
names!(
    "Catalog",
    Action,
    Open,
    Close,
    Refresh,
    Search,
    SortBy,
    FilterTag,
    ClearFilters,
    ShowMore,
    VisibleCards,
    OpenDetail,
    CloseDetail,
    PickVersion,
    RetryDetail,
    ListLoaded,
    DetailLoaded,
    ArtworkLoaded,
    ArtworkDecoded
);
