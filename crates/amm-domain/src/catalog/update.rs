use super::{action::Action, effect::Effect, state::State};
use crate::env::Env;

pub fn update(_state: &mut State, action: Action, _env: &Env) -> Vec<Effect> {
    match action {}
}
