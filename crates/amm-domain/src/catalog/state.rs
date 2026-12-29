use super::{BATCH_SIZE, Browser, CatalogMod, Detail, QUERY};
use std::{collections::HashMap, ops::Range};

/// One answer from the TUF API, with the request it waits for.
#[derive(Debug, Clone)]
pub struct Query<T> {
    pub data: Option<T>,
    /// When `data` arrived (`Env::now_ms`).
    pub fetched_ms: Option<u64>,
    /// The request being waited for. A result that carries another number is thrown away.
    pub loading: Option<u32>,
    pub failed: bool,
}
impl<T> Default for Query<T> {
    fn default() -> Self {
        Self {
            data: None,
            fetched_ms: None,
            loading: None,
            failed: false,
        }
    }
}
impl<T> Query<T> {
    /// Nothing is on its way and the data is missing or older than the policy allows.
    pub fn stale(&self, now_ms: u64) -> bool {
        self.loading.is_none()
            && self
                .fetched_ms
                .is_none_or(|t| now_ms.saturating_sub(t) >= QUERY.stale_ms)
    }
    /// The request is answered. A failure keeps the last good `data`.
    pub fn finish(&mut self, result: Result<T, String>, now_ms: u64) {
        self.loading = None;
        self.failed = result.is_err();
        if let Ok(data) = result {
            self.data = Some(data);
            self.fetched_ms = Some(now_ms);
        }
    }
}

/// A URL can leave the viewport and come back before its previous request finishes.
/// Only the matching request can advance to the next stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artwork {
    Loading(u32),
    /// The decode task owns the compressed bytes.
    Decoding(u32),
    /// Decoded and on screen. The view keeps the picture.
    Shown,
    Failed,
}

#[derive(Debug, Default, Clone)]
pub struct State {
    pub browser: Browser,
    pub list: Query<Vec<CatalogMod>>,
    /// Indices into the current list, shared by the grid and its artwork requests.
    pub(super) filtered: Vec<usize>,
    /// Positions in the filtered list, excluding rows drawn ahead of the viewport.
    pub visible_cards: Range<usize>,
    /// Details by slug.
    pub details: HashMap<String, Query<Detail>>,
    pub images: HashMap<String, Artwork>,
    /// The Catalog page is the page on screen. Pictures are fetched only then.
    pub open: bool,
    /// Counts requests, so every request has its own number.
    pub requests: u32,
    /// Counts accepted lists. A view that caches what it made from the list starts over when
    /// this changes.
    pub list_epoch: u32,
    /// Counts the changes that send the list back to the top. A view resets its scroll
    /// position when this changes.
    pub scroll_epoch: u32,
}

impl State {
    pub fn filtered(&self) -> &[usize] {
        &self.filtered
    }

    /// One batch around the visible rows, including a few cards above for
    /// reverse scrolling. A very tall window may need more than a batch.
    pub fn nearby(&self) -> &[usize] {
        let shown = self.filtered.len().min(self.browser.limit());
        let start = self
            .visible_cards
            .start
            .saturating_sub(BATCH_SIZE / 3)
            .min(shown);
        let end = (start + BATCH_SIZE).max(self.visible_cards.end).min(shown);
        &self.filtered[start..end]
    }

    pub fn items(&self) -> &[CatalogMod] {
        self.list.data.as_deref().unwrap_or_default()
    }
    /// The release of `slug` to download: the detail's item (or the list's) at `version`.
    pub fn release(&self, slug: &str, version: &str, url: &str) -> Option<CatalogMod> {
        let base = self
            .details
            .get(slug)
            .and_then(|q| q.data.as_ref())
            .map(|d| &d.item)
            .or_else(|| self.items().iter().find(|m| m.id == slug))?;
        Some(CatalogMod {
            version: version.into(),
            url: url.into(),
            ..base.clone()
        })
    }
}
