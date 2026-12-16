use super::{
    action::{Action, Target},
    effect::Effect,
    state::State,
};
use crate::{engine::EngineResponse, env::Env};

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    match action {
        Action::RefreshStatus(target) => load(state, target),
        Action::ChooseGame(target) => {
            state.chosen = target.game_path.clone();
            load(state, target)
        }
        Action::StatusLoaded(result) => loaded(state, result),
        Action::StatusTick => {
            // Previews have no game process to look for.
            if env.preview || state.polling || !state.detected() {
                return vec![];
            }
            state.polling = true;
            vec![Effect::PollRunning]
        }
        Action::RunningChecked(result) => {
            state.polling = false;
            if let Ok((game, steam)) = result {
                state.set_game_running(game);
                state.set_steam_running(steam);
            }
            vec![]
        }
    }
}

fn load(state: &mut State, target: Target) -> Vec<Effect> {
    state.status_error = None;
    state.loading = true;
    vec![Effect::LoadStatus(target)]
}

fn loaded(state: &mut State, result: Result<Box<EngineResponse>, String>) -> Vec<Effect> {
    // A newer snapshot replaced the read this answer belongs to.
    if !state.loading {
        return vec![];
    }
    state.loading = false;
    let chosen = state.chosen.take();
    match result {
        Ok(status) if chosen.is_some() && !is_game(&status) => vec![Effect::RejectGame],
        Ok(status) => {
            let kept = chosen
                .and(status.status.as_ref())
                .and_then(|s| s.app_path.clone());
            state.replace(*status);
            kept.map(Effect::RememberGame).into_iter().collect()
        }
        Err(error) => {
            state.status_error = Some(error);
            vec![]
        }
    }
}

/// A picked folder only counts if the engine found a game with a path in it.
fn is_game(status: &EngineResponse) -> bool {
    status.detected
        && status
            .status
            .as_ref()
            .and_then(|s| s.app_path.as_deref())
            .is_some_and(|path| !path.is_empty())
}
