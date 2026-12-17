//! The update badge of each installed mod, worked out from a TUF catalog once per change.
use super::{Update, updates};
use crate::{catalog::CatalogMod, engine::InstalledMod};
use std::collections::HashMap;

/// Keep only the row text key and an optional actionable release. Matching a
/// whole TUF list on every frame would also run during scrolling and hovering.
#[derive(Debug, Default, Clone)]
pub struct Badges {
    pub available: Option<usize>,
    pub by_path: HashMap<String, Badge>,
}

#[derive(Debug, Clone)]
pub struct Badge {
    pub key: &'static str,
    pub release: Option<Box<CatalogMod>>,
}

impl Badges {
    pub fn new(mods: &[InstalledMod], catalog: Option<&[CatalogMod]>, failed: bool) -> Self {
        let results = updates(mods, catalog, failed);
        let Some(rows) = results.results else {
            return Self::default();
        };
        let by_path = rows
            .into_iter()
            .map(|(path, state)| {
                let (key, release) = match state {
                    Update::Available(m) => ("mods.update.available", Some(Box::new(m.clone()))),
                    Update::Current(_) => ("mods.update.current", None),
                    Update::Unknown(_) => ("mods.update.unknown", None),
                    Update::Unlisted => ("mods.update.unlisted", None),
                };
                (path.to_owned(), Badge { key, release })
            })
            .collect();
        Self {
            available: Some(results.available),
            by_path,
        }
    }
}
