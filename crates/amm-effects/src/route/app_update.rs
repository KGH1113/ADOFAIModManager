//! Every app update effect needs the updater entity, which lives in GPUI, so the store
//! runs them all with `AppUpdates::run`. Its answers come back as `app_update::Action`s.
use crate::{Deps, Sink};
use amm_domain::app_update::effect::Effect;

pub async fn run(effect: Effect, _deps: &Deps, _sink: Sink) {
    match effect {
        Effect::Check { .. }
        | Effect::Download
        | Effect::Install { .. }
        | Effect::Restart
        | Effect::Cancel
        | Effect::ResetAttempt
        | Effect::AcquireLock
        | Effect::ReleaseLock
        | Effect::SetDeadline { .. }
        | Effect::ClearDeadline
        | Effect::Schedule { .. }
        | Effect::Unschedule => {}
    }
}
