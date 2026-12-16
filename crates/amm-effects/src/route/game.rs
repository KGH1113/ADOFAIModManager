use crate::{Deps, Sink, engine::status};
use amm_domain::{
    Action,
    game::{Action as GameAction, Effect},
};

pub async fn run(effect: Effect, deps: &Deps, sink: Sink) {
    match effect {
        Effect::LoadStatus(target) => {
            let result = status::read(&deps.runtime, &target).await.map(Box::new);
            if let Err(error) = &result {
                eprintln!("Engine status: {error}");
            }
            sink(Action::Game(GameAction::StatusLoaded(result)));
        }
        // The store runs these. They need the window, the settings or the toasts.
        Effect::PollRunning | Effect::RememberGame(_) | Effect::RejectGame => {}
    }
}
