use crate::{catalog::CatalogMod, trace::names};

#[derive(Debug, Clone)]
pub enum Effect {
    // shared with wave C mods worker: until mods moves, the store hands these to the old page.
    DownloadFromCatalog {
        slug: String,
        version: String,
        url: String,
    },
    CancelDownload,
    SetCatalog(Vec<CatalogMod>),
}
names!(
    "Mods",
    Effect,
    DownloadFromCatalog,
    CancelDownload,
    SetCatalog
);
