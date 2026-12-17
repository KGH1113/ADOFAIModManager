use super::{LogSource, QUERY, action::Action, effect::Effect, state::State};
use crate::env::Env;

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    match action {
        Action::Open => {
            state.open = true;
            if state.selected != state.game_path {
                return load(state, state.source);
            }
            vec![]
        }
        Action::Close => {
            state.open = false;
            state.invalidate();
            vec![]
        }
        Action::Select(source) if source != state.source => load(state, source),
        Action::Select(_) => vec![],
        Action::Refresh if !state.loading => load(state, state.source),
        Action::Refresh => vec![],
        Action::GameChanged(path) => {
            state.selected = path;
            if state.open && state.selected != state.game_path {
                return load(state, state.source);
            }
            vec![]
        }
        Action::Loaded {
            source,
            game_path,
            result,
        } => {
            // The user switched source or game while this was loading.
            let current = state.loading
                && source == state.source
                && state.game_path.as_deref() == Some(game_path.as_str());
            if current {
                state.loading = false;
                state.copied = false;
                state.result = Some(result);
            }
            vec![]
        }
        Action::Copy => {
            let Some(log) = state.log() else {
                return vec![];
            };
            let text = log.text.clone();
            state.copied = true;
            state.copy_seq = state.copy_seq.wrapping_add(1);
            vec![Effect::Copy(text)]
        }
        Action::CopiedTick(seq) => {
            if seq == state.copy_seq {
                state.copied = false;
            }
            vec![]
        }
        Action::Invalidate => {
            state.invalidate();
            if state.open {
                return load(state, state.source);
            }
            vec![]
        }
        Action::Reveal => match state.log().and_then(|log| log.path.clone()) {
            Some(path) if !env.preview => vec![Effect::Reveal(path)],
            _ => vec![],
        },
    }
}

/// Show `source` for the selected game, throwing the old log away if either changed.
fn load(state: &mut State, source: LogSource) -> Vec<Effect> {
    if source != state.source || state.selected != state.game_path {
        state.invalidate();
        state.source = source;
        state.game_path = state.selected.clone();
    }
    let Some(game_path) = state.game_path.clone().filter(|path| !path.is_empty()) else {
        return vec![];
    };
    state.loading = true;
    vec![Effect::Load {
        source,
        game_path,
        retries: QUERY.retries,
    }]
}
