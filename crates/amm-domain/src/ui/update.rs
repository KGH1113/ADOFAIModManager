use super::{action::Action, effect::Effect, state::State};
use crate::env::Env;

pub fn update(state: &mut State, action: Action, _env: &Env) -> Vec<Effect> {
    match action {
        Action::OpenSettings => state.settings_open = true,
        Action::CloseSettings => state.settings_open = false,
    }
    vec![]
}
