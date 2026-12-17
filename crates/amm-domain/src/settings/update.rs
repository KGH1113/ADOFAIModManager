use super::{LANGS, action::Action, effect::Effect, state::State};
use crate::{env::Env, i18n::Locale};
use std::sync::Arc;

pub fn update(state: &mut State, action: Action, _env: &Env) -> Vec<Effect> {
    match action {
        Action::ChooseLanguage(i) => {
            let Some(&lang) = LANGS.get(i) else {
                return vec![];
            };
            if state.prefs.language == lang {
                return vec![];
            }
            state.prefs.language = lang.into();
            save(state)
        }
        Action::ToggleAutoUpdate => {
            state.prefs.auto_update = !state.prefs.auto_update;
            save(state)
        }
        Action::ToggleUpdateNotify => {
            state.prefs.update_notify = !state.prefs.update_notify;
            save(state)
        }
        Action::RememberGame(path) => {
            state.prefs.game_path = Some(path);
            save(state)
        }
        Action::RememberAccount { path, id } => {
            state.prefs.account = Some((path, id));
            save(state)
        }
        Action::SeeWelcome => {
            state.prefs.welcome_seen = true;
            save(state)
        }
        Action::CompleteGuide => {
            state.prefs.completed = true;
            state.prefs.welcome_seen = true;
            save(state)
        }
        // `flow` closes the dialog and restarts the guide.
        Action::Replay => vec![],
        Action::Saved(Ok(())) => vec![],
        Action::Saved(Err(_)) => vec![Effect::SaveFailed],
    }
}

/// Apply the language, then write the file.
fn save(state: &mut State) -> Vec<Effect> {
    state.locale = Arc::new(Locale::new(
        &state.prefs.language,
        state.system_locale.as_deref(),
    ));
    state.saves += 1;
    vec![Effect::Save {
        settings: state.prefs.clone(),
        seq: state.saves,
    }]
}
