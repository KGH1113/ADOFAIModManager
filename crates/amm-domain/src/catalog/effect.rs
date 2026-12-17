use crate::trace::names;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Read the whole list. Try again `retries` times, a second apart, if it fails.
    FetchList { request: u32, retries: u8 },
    FetchDetail {
        slug: String,
        request: u32,
        retries: u8,
    },
    /// Download one picture. The store decodes it, so the bytes come back as they are.
    FetchArtwork { url: String },
    /// Make a downloaded picture drawable. It needs the window's image type, so the store runs it
    /// and answers with `ArtworkDecoded`.
    DecodeArtwork { url: String, bytes: Arc<[u8]> },
}
names!(
    "Catalog",
    Effect,
    FetchList,
    FetchDetail,
    FetchArtwork,
    DecodeArtwork
);
