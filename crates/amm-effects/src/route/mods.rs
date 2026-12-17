//! Not migrated yet: the old Mods page does the work.
use crate::{Deps, Sink};
use amm_domain::mods::effect::Effect;

pub async fn run(effect: Effect, _deps: &Deps, _sink: Sink) {
    match effect {
        // shared with wave C mods worker: the store runs these on the old Mods page.
        Effect::DownloadFromCatalog { .. } | Effect::CancelDownload | Effect::SetCatalog(_) => {}
    }
}
