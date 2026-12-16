//! Not migrated yet: the feature has no effects.
use crate::{Deps, Sink};
use amm_domain::onboarding::effect::Effect;

pub async fn run(effect: Effect, _deps: &Deps, _sink: Sink) {
    match effect {}
}
