use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Read the whole list. Try again `retries` times, a second apart, if it fails.
    FetchList { request: u32, retries: u8 },
    FetchDetail {
        slug: String,
        request: u32,
        retries: u8,
    },
    /// Download one picture. The view decodes it, so the bytes come back as they are.
    FetchArtwork { url: String },
}
names!("Catalog", Effect, FetchList, FetchDetail, FetchArtwork);
