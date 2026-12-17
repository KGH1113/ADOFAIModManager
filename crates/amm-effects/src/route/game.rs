use crate::{
    Deps, Sink,
    engine::{status, umm},
    os::steam,
};
use amm_domain::{
    Action,
    game::{Action as GameAction, Effect, umm::Job},
};
use tokio::task::spawn_blocking;

pub async fn run(effect: Effect, deps: &Deps, sink: Sink) {
    let send = |action: GameAction| sink(Action::Game(action));
    match effect {
        Effect::LoadStatus(target) => {
            let result = status::read(&deps.runtime, &target).await.map(Box::new);
            if let Err(error) = &result {
                eprintln!("Engine status: {error}");
            }
            send(GameAction::StatusLoaded(result));
        }
        Effect::PollRunning(watch) => {
            let result = async {
                let (game, steam) = umm::running().await?;
                // The log tells how far Steam got with a launch the engine cannot see yet.
                if !game
                    && steam
                    && let Some((at, watch)) = watch
                {
                    let stage = spawn_blocking(move || steam::launch_stage(&watch))
                        .await
                        .ok()
                        .flatten();
                    return Ok((game, steam, stage.map(|stage| (at, stage))));
                }
                Ok((game, steam, None))
            }
            .await;
            send(GameAction::RunningChecked(result));
        }
        Effect::CheckSteam => {
            let running = umm::running().await.ok().map(|(_, steam)| steam);
            send(GameAction::SteamChecked(running));
        }
        Effect::LoadForUmm { path, account } => {
            let result = umm::load_status(&deps.runtime, path, account).await;
            send(GameAction::UmmLoaded(result));
        }
        Effect::RunUmm(run) => {
            let result = umm::run(&deps.runtime, &run).await;
            send(match run.job {
                Job::Remove | Job::Restore => GameAction::ChangeFinished(result),
                _ => GameAction::UmmFinished(result),
            });
        }
        Effect::PollQuit => {
            let running = umm::running_later().await.ok().map(|(_, steam)| steam);
            send(GameAction::QuitPolled(running));
        }
        Effect::PollReturn => {
            let running = umm::running_later().await.ok().map(|(_, steam)| steam);
            send(GameAction::ReturnPolled(running));
        }
        Effect::CheckBeforeLaunch { path, after } => {
            let result = umm::running().await;
            send(GameAction::LaunchChecked {
                path,
                after,
                result,
            });
        }
        // The store runs these. They need the window, the settings or the toasts.
        Effect::RememberGame(_)
        | Effect::RejectGame
        | Effect::SaveAccount { .. }
        | Effect::RefreshWhenIdle
        | Effect::ChooseFolder
        | Effect::Notify { .. }
        | Effect::QuitSteam(_)
        | Effect::OpenSteam(_)
        | Effect::StartGame { .. }
        | Effect::ResendGame(_)
        | Effect::OpenSystem { .. }
        | Effect::OpenLink(_)
        | Effect::Reveal(_)
        | Effect::Copy(_) => {}
    }
}
