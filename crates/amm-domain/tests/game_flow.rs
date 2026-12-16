//! The jobs and the launch as the store runs them: an action goes in, effects come out, and the
//! answers go back in. Each test reads as a trace of `action -> effect -> result action`.
use amm_domain::{
    Action, AppState, Effect, Env, Platform,
    engine::{self, EngineResponse},
    game::{
        self,
        fixture::snapshot,
        umm::{Answer, Dialog, Job, Kind, Phase, Source, WriteOption},
    },
    update,
};

const ENV: Env = Env {
    now_ms: 1_000,
    platform: Platform::Macos,
    preview: false,
};

fn scene(name: &str) -> EngineResponse {
    engine::parse(snapshot(name)).unwrap()
}
fn app(name: &str) -> AppState {
    let mut app = AppState::default();
    app.game.replace(scene(name));
    app
}
/// Send one game action and name the effects that came out, in order.
fn go(app: &mut AppState, action: game::Action) -> Vec<String> {
    update(app, Action::Game(action), &ENV)
        .iter()
        .map(|e| match e {
            Effect::Game(e) => format!("Game::{}", &e.name()[6..]),
            Effect::After { delay_ms, .. } => format!("After {delay_ms}"),
            other => other.name().to_string(),
        })
        .collect()
}
fn start(kind: Kind) -> game::Action {
    game::Action::Start {
        source: Source::Page,
        kind,
        launch_after: false,
    }
}

#[test]
fn a_repair_with_steam_open_asks_to_quit_it_then_runs_the_job_and_opens_steam_again() {
    let mut app = app("24-missing-option");
    // Start -> is Steam running? -> read the status again -> Steam still runs -> ask.
    assert_eq!(go(&mut app, start(Kind::Repair)), ["Game::CheckSteam"]);
    assert_eq!(
        go(&mut app, game::Action::SteamChecked(Some(true))),
        ["Game::LoadForUmm"]
    );
    let fresh = Ok(Box::new(scene("24-missing-option")));
    assert!(go(&mut app, game::Action::UmmLoaded(fresh)).is_empty());
    assert_eq!(app.game.umm.dialog, Some(Dialog::Quit));
    assert!(app.game.hold().is_none());
    // The person agrees: Steam is asked to quit, polled until it is gone, then the job runs.
    assert_eq!(
        go(&mut app, game::Action::Answer(Answer::Quit)),
        ["Game::QuitSteam"]
    );
    assert!(app.game.hold().is_some());
    assert_eq!(go(&mut app, game::Action::QuitSent), ["Game::PollQuit"]);
    assert_eq!(
        go(&mut app, game::Action::QuitPolled(Some(true))),
        ["Game::PollQuit"]
    );
    let Effect::Game(game::Effect::RunUmm(run)) = update(
        &mut app,
        Action::Game(game::Action::QuitPolled(Some(false))),
        &ENV,
    )
    .remove(0) else {
        panic!("expected the job")
    };
    assert_eq!((run.job, run.option), (Job::Repair, WriteOption::Write));
    // The engine answers: Steam is opened again and watched until it is back.
    let done = Ok(Box::new(scene("22-installed")));
    assert_eq!(
        go(&mut app, game::Action::UmmFinished(done)),
        ["Game::OpenSteam"]
    );
    assert_eq!(
        go(&mut app, game::Action::SteamOpened),
        ["Game::PollReturn", "After 4500"]
    );
    assert!(go(&mut app, game::Action::ReturnPolled(Some(true))).is_empty());
    assert_eq!(app.game.umm.phase, Phase::Done);
    assert!(app.game.hold().is_none());
}

#[test]
fn a_finished_page_job_leaves_a_notice_that_a_timer_clears() {
    let mut app = app("22-installed");
    let effects = go(&mut app, start(Kind::Repair));
    assert_eq!(effects, ["Game::RunUmm"]);
    let done = Ok(Box::new(scene("22-installed")));
    // The notice shows, and `flow` schedules the timer that takes it away.
    assert_eq!(
        go(&mut app, game::Action::UmmFinished(done)),
        ["After 4500"]
    );
    let key = app.game.notice;
    assert!(key.is_some());
    let seq = app.game.notice_seq;
    go(&mut app, game::Action::NoticeTick(seq.wrapping_sub(1)));
    assert_eq!(app.game.notice, key, "an older timer does not clear it");
    go(&mut app, game::Action::NoticeTick(seq));
    assert!(app.game.notice.is_none());
}

#[test]
fn the_done_toast_counts_down_from_the_first_tick_after_it_appears() {
    let mut app = app("22-installed");
    app.game.umm.phase = Phase::Done;
    assert_eq!(
        go(&mut app, game::Action::StatusTick),
        ["Game::PollRunning", "After 4500"]
    );
    // A second tick while it counts does not start a second timer.
    app.game.polling = false;
    assert_eq!(
        go(&mut app, game::Action::StatusTick),
        ["Game::PollRunning"]
    );
    let seq = app.game.done_seq;
    go(&mut app, game::Action::DoneTick(seq));
    assert_eq!(app.game.umm.phase, Phase::Idle);
}

#[test]
fn a_removal_asks_to_confirm_holds_the_lock_and_reports_with_a_notice() {
    let mut app = app("22-installed");
    assert!(go(&mut app, game::Action::AskChange(Job::Remove)).is_empty());
    assert_eq!(app.game.confirm, Some(Job::Remove));
    assert_eq!(go(&mut app, game::Action::ConfirmChange), ["Game::RunUmm"]);
    assert_eq!(app.game.hold(), Some("operation.busy"));
    let removed = Ok(Box::new(scene("21-uninstalled")));
    assert_eq!(
        go(&mut app, game::Action::ChangeFinished(removed)),
        ["After 4500"]
    );
    assert!(app.game.hold().is_none() && app.game.confirm.is_none());
    assert!(!app.game.installed());
}

#[test]
fn the_launch_button_checks_steam_asks_it_to_start_the_game_and_follows_the_poll() {
    let mut app = app("22-installed");
    let locked = false;
    assert_eq!(
        go(&mut app, game::Action::PressLaunch { locked }),
        ["Game::CheckBeforeLaunch"]
    );
    assert!(app.game.launch_pending());
    let checked = game::Action::LaunchChecked {
        path: "/Preview/ADanceOfFireAndIce.app".into(),
        after: false,
        result: Ok((false, true)),
    };
    assert_eq!(go(&mut app, checked), ["Game::StartGame"]);
    let at = app.game.launch.launching.as_ref().unwrap().at;
    let sent = game::Action::LaunchSent {
        at,
        after: false,
        ok: true,
        watch: None,
    };
    assert!(go(&mut app, sent).is_empty());
    assert_eq!(
        go(&mut app, game::Action::StatusTick),
        ["Game::PollRunning"]
    );
    // The poll sees the game: the attempt is over and the button says running.
    assert!(
        go(
            &mut app,
            game::Action::RunningChecked(Ok((true, true, None)))
        )
        .is_empty()
    );
    assert!(app.game.launch.launching.is_none() && app.game.game_running());
}

#[test]
fn a_launch_that_steam_cannot_be_asked_for_fails_and_can_be_dismissed() {
    let mut app = app("22-installed");
    go(&mut app, game::Action::PressLaunch { locked: false });
    let checked = game::Action::LaunchChecked {
        path: "/Preview/ADanceOfFireAndIce.app".into(),
        after: false,
        result: Ok((false, true)),
    };
    go(&mut app, checked);
    let at = app.game.launch.launching.as_ref().unwrap().at;
    go(
        &mut app,
        game::Action::LaunchSent {
            at,
            after: false,
            ok: false,
            watch: None,
        },
    );
    assert!(app.game.launch.failed && app.game.launch.launching.is_none());
    go(&mut app, game::Action::DismissLaunchFailure);
    assert!(!app.game.launch.failed);
}
