use crate::{catalog::CatalogMod, trace::names};

#[derive(Debug, Clone)]
pub enum Action {
    // shared with wave C mods worker: the catalog page asks, mods does the work.
    /// Download this release of a catalog mod and start the install.
    DownloadFromCatalog {
        slug: String,
        version: String,
        url: String,
    },
    /// Stop the running catalog download.
    CancelDownload,
    /// The catalog list arrived: update badges can be compared against it.
    SetCatalog(Vec<CatalogMod>),
}
names!(
    "Mods",
    Action,
    DownloadFromCatalog,
    CancelDownload,
    SetCatalog
);
