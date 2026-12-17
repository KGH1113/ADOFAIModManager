use super::{Browser, CatalogMod, Detail, QUERY};
use std::{collections::HashMap, fmt, sync::Arc};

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

/// Where one picture is. The bytes wait only until the view has decoded them.
#[derive(Clone)]
pub enum Artwork {
    Loading,
    /// Downloaded, not decoded yet. Decoding is the view's work.
    Fetched(Arc<[u8]>),
    /// Decoded and on screen. The view keeps the picture.
    Shown,
    Failed,
}
impl fmt::Debug for Artwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loading => f.write_str("Loading"),
            Self::Fetched(bytes) => write!(f, "Fetched({} bytes)", bytes.len()),
            Self::Shown => f.write_str("Shown"),
            Self::Failed => f.write_str("Failed"),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct State {
    pub browser: Browser,
    pub list: Query<Vec<CatalogMod>>,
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
