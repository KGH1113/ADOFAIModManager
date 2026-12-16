use crate::{Deps, Sink};
use amm_domain::{
    Action,
    settings::{Action as SettingsAction, Effect},
};

pub async fn run(effect: Effect, deps: &Deps, sink: Sink) {
    match effect {
        Effect::Save { settings, seq } => {
            let result = deps.settings.save(settings, seq).await;
            if let Err(error) = &result {
                eprintln!("Settings: {error}");
            }
            sink(Action::Settings(SettingsAction::Saved(result)));
        }
        // The store runs these. The notice and the guide still belong to the old shell.
        Effect::SaveFailed | Effect::Replay => {}
    }
}
