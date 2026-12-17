use super::{action::Action, effect::Effect, state::State};
use crate::env::Env;

pub fn update(_state: &mut State, action: Action, _env: &Env) -> Vec<Effect> {
    // shared with wave C mods worker: forwarding arms. The store runs these on the old Mods page.
    match action {
        Action::DownloadFromCatalog { slug, version, url } => {
            vec![Effect::DownloadFromCatalog { slug, version, url }]
        }
        Action::CancelDownload => vec![Effect::CancelDownload],
        Action::SetCatalog(items) => vec![Effect::SetCatalog(items)],
    }
}
