use crate::{Deps, Sink, engine::logs};
use amm_domain::{
    Action,
    logs::{Action as LogsAction, Effect},
};
use std::time::Duration;

pub async fn run(effect: Effect, deps: &Deps, sink: Sink) {
    match effect {
        Effect::Load {
            source,
            game_path,
            retries,
        } => {
            let mut result = logs::read(&deps.runtime, source, &game_path).await;
            for _ in 0..retries {
                if result.is_ok() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                result = logs::read(&deps.runtime, source, &game_path).await;
            }
            sink(Action::Logs(LogsAction::Loaded {
                source,
                game_path,
                result,
            }));
        }
        // The store runs these. The clipboard and the file manager are GPUI's.
        Effect::Copy(_) | Effect::Reveal(_) => {}
    }
}
