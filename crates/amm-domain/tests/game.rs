//! Scenarios for the status of the game, run through `amm_domain::update`.
use amm_domain::{
    Action, AppState, Effect, Env, Platform, engine,
    game::{self, action::Target},
    update,
};
use serde_json::json;

const ENV: Env = Env {
    now_ms: 0,
    platform: Platform::Macos,
    preview: false,
};

fn game(app: &mut AppState, action: game::Action) -> Vec<Effect> {
    update(app, Action::Game(action), &ENV)
}

fn status(value: serde_json::Value) -> engine::EngineResponse {
    engine::parse(value).unwrap()
}

fn found(path: &str) -> engine::EngineResponse {
    status(
        json!({"ok":true,"detected":true,"status":{"appPath":path,"managerInstalled":true,
        "injectionMethod":"doorstop"},"launch":{"required":true,"steamRunning":true}}),
    )
}

fn target(path: Option<&str>) -> Target {
    Target {
        game_path: path.map(str::to_owned),
        account: Some(("/game".into(), "12".into())),
    }
}

#[test]
fn refreshing_asks_for_the_status_and_clears_the_old_error() {
    let mut app = AppState::default();
    app.game.status_error = Some("engine_timeout".into());
    let effects = game(&mut app, game::Action::RefreshStatus(target(Some("/game"))));
    assert!(app.game.loading && app.game.status_error.is_none());
    assert!(matches!(
        &effects[..],
        [Effect::Game(game::Effect::LoadStatus(t))] if *t == target(Some("/game"))
    ));
}

#[test]
fn a_loaded_status_is_stored_and_a_failed_one_leaves_the_old_status_with_an_error() {
    let mut app = AppState::default();
    game(&mut app, game::Action::RefreshStatus(target(None)));
    assert!(
        game(
            &mut app,
            game::Action::StatusLoaded(Ok(Box::new(found("/game"))))
        )
        .is_empty()
    );
    assert!(app.game.detected() && !app.game.loading);
    assert_eq!(app.game.app_path(), Some("/game"));
    assert_eq!(app.game.revision, 1);
    game(&mut app, game::Action::RefreshStatus(target(None)));
    game(
        &mut app,
        game::Action::StatusLoaded(Err("engine_timeout".into())),
    );
    assert_eq!(app.game.status_error.as_deref(), Some("engine_timeout"));
    assert!(app.game.detected(), "the last status stays");
}

#[test]
fn an_answer_that_nobody_waits_for_is_ignored() {
    let mut app = AppState::default();
    game(&mut app, game::Action::RefreshStatus(target(None)));
    // An install delivered a newer snapshot while the read was running.
    app.game.replace(found("/new"));
    game(
        &mut app,
        game::Action::StatusLoaded(Ok(Box::new(found("/old")))),
    );
    assert_eq!(app.game.app_path(), Some("/new"));
}

#[test]
fn a_picked_folder_is_kept_only_when_the_engine_finds_a_game_in_it() {
    let mut app = AppState::default();
    game(&mut app, game::Action::ChooseGame(target(Some("/picked"))));
    let effects = game(
        &mut app,
        game::Action::StatusLoaded(Ok(Box::new(found("/picked/game")))),
    );
    assert!(
        matches!(&effects[..], [Effect::Game(game::Effect::RememberGame(p))] if p == "/picked/game")
    );

    let mut app = AppState::default();
    game(&mut app, game::Action::ChooseGame(target(Some("/nothing"))));
    let none = status(json!({"ok":false,"detected":false}));
    let effects = game(&mut app, game::Action::StatusLoaded(Ok(Box::new(none))));
    assert!(matches!(
        &effects[..],
        [Effect::Game(game::Effect::RejectGame)]
    ));
    assert!(
        !app.game.loaded(),
        "a rejected pick does not replace the status"
    );

    // A game without a path in its status does not count either.
    let mut app = AppState::default();
    game(&mut app, game::Action::ChooseGame(target(Some("/x"))));
    let pathless = status(json!({"ok":true,"detected":true,"status":{"appPath":""}}));
    assert!(matches!(
        &game(&mut app, game::Action::StatusLoaded(Ok(Box::new(pathless))))[..],
        [Effect::Game(game::Effect::RejectGame)]
    ));

    // A plain refresh never changes the saved game.
    let mut app = AppState::default();
    game(&mut app, game::Action::RefreshStatus(target(Some("/x"))));
    assert!(
        game(
            &mut app,
            game::Action::StatusLoaded(Ok(Box::new(found("/x"))))
        )
        .is_empty()
    );
}

#[test]
fn the_tick_checks_a_detected_game_once_at_a_time_and_never_in_a_preview() {
    let mut app = AppState::default();
    assert!(
        game(&mut app, game::Action::StatusTick).is_empty(),
        "no game yet"
    );
    app.game.replace(found("/game"));
    let effects = game(&mut app, game::Action::StatusTick);
    assert!(matches!(
        &effects[..],
        [Effect::Game(game::Effect::PollRunning(None))]
    ));
    assert!(app.game.polling);
    assert!(
        game(&mut app, game::Action::StatusTick).is_empty(),
        "already checking"
    );
    game(
        &mut app,
        game::Action::RunningChecked(Ok((true, false, None))),
    );
    assert!(!app.game.polling && app.game.game_running());
    assert!(!app.game.launch().unwrap().steam_running);
    let preview = Env {
        preview: true,
        ..ENV
    };
    assert!(update(&mut app, Action::Game(game::Action::StatusTick), &preview).is_empty());
}

#[test]
fn a_failed_running_check_keeps_the_known_flags() {
    let mut app = AppState::default();
    app.game.replace(found("/game"));
    game(&mut app, game::Action::StatusTick);
    game(
        &mut app,
        game::Action::RunningChecked(Err("engine_timeout".into())),
    );
    assert!(!app.game.polling && !app.game.game_running());
    assert!(app.game.launch().unwrap().steam_running);
}

#[test]
fn installed_needs_the_manager_and_an_active_loader() {
    let installed = |extra: serde_json::Value| {
        let mut app = AppState::default();
        let mut value = json!({"ok":true,"detected":true,"status":{"managerInstalled":true}});
        for (k, v) in extra.as_object().unwrap() {
            value["status"][k] = v.clone();
        }
        app.game.replace(status(value));
        app.game.installed()
    };
    assert!(!installed(json!({})));
    assert!(installed(json!({"injectionMethod":"assembly"})));
    assert!(installed(json!({"injectionMethod":"both"})));
    assert!(!installed(json!({"injectionMethod":"none"})));
    assert!(installed(
        json!({"injectionMethod":"none","doorstopInstalled":true})
    ));
    assert!(installed(json!({"hookInstalled":true})));
    assert!(!AppState::default().game.installed());
}

#[test]
fn the_detected_game_is_only_selected_when_the_engine_found_one() {
    let mut app = AppState::default();
    app.game
        .replace(status(json!({"ok":false,"detected":false})));
    assert_eq!(app.game.selected_path(), None);
    app.game.replace(found("/game"));
    assert_eq!(app.game.selected_path(), Some("/game"));
}
