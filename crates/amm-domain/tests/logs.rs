//! Scenarios for the Logs feature, run through `amm_domain::update` like the app does.
use amm_domain::{
    Action, AppState, Effect, Env, Platform, engine, game,
    logs::{self, GameLog, LogSource},
    update,
};
use serde_json::json;

const ENV: Env = Env {
    now_ms: 0,
    platform: Platform::Macos,
    preview: false,
};

fn status(path: Option<&str>) -> engine::EngineResponse {
    let status = path.map_or(json!(null), |p| json!({"appPath": p}));
    engine::parse(match path {
        Some(_) => json!({"ok":true,"detected":true,"status":status}),
        None => json!({"ok":false,"detected":false}),
    })
    .unwrap()
}

/// The status of `path` arrives, as `Game::StatusLoaded` brings it.
fn detect(app: &mut AppState, path: Option<&str>) -> Vec<Effect> {
    app.game.loading = true;
    update(
        app,
        Action::Game(game::Action::StatusLoaded(Ok(Box::new(status(path))))),
        &ENV,
    )
}

fn logs(app: &mut AppState, action: logs::Action) -> Vec<Effect> {
    update(app, Action::Logs(action), &ENV)
}

fn loads(effects: &[Effect]) -> Vec<(LogSource, &str, u8)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Logs(logs::Effect::Load {
                source,
                game_path,
                retries,
            }) => Some((*source, game_path.as_str(), *retries)),
            _ => None,
        })
        .collect()
}

fn text(log: &str) -> GameLog {
    GameLog {
        exists: true,
        text: log.into(),
        path: Some("/game/Log.txt".into()),
    }
}

#[test]
fn game_log_defaults_and_query_policy() {
    // A log is only read for a detected game, and one failure is tried again.
    let mut app = AppState::default();
    assert!(loads(&logs(&mut app, logs::Action::Open)).is_empty());
    assert!(!app.logs.loading);
    let effects = detect(&mut app, Some("/game"));
    assert_eq!(loads(&effects), [(LogSource::Game, "/game", 1)]);
    assert_eq!(logs::QUERY.retries, 1);
    let missing = GameLog::from(engine::parse(json!({"ok":true,"detected":true})).unwrap());
    assert!(!missing.exists && missing.text.is_empty() && missing.path.is_none());
}

#[test]
fn opening_the_page_reads_the_log_of_the_detected_game() {
    let mut app = AppState::default();
    assert!(detect(&mut app, Some("/game")).is_empty(), "page closed");
    let effects = logs(&mut app, logs::Action::Open);
    assert_eq!(loads(&effects), [(LogSource::Game, "/game", 1)]);
    assert!(app.logs.loading);
    assert_eq!(app.logs.game_path.as_deref(), Some("/game"));
}

#[test]
fn a_game_that_is_found_while_the_page_is_open_is_read_at_once() {
    let mut app = AppState::default();
    logs(&mut app, logs::Action::Open);
    assert!(!app.logs.loading);
    let effects = detect(&mut app, Some("/game"));
    assert_eq!(loads(&effects), [(LogSource::Game, "/game", 1)]);
}

#[test]
fn the_loaded_log_is_shown_and_a_stale_one_is_dropped() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    let loaded = |source, path: &str, body: &str| logs::Action::Loaded {
        source,
        game_path: path.into(),
        result: Ok(text(body)),
    };
    // The user switched to the UMM log while the game log was loading.
    let effects = logs(&mut app, logs::Action::Select(LogSource::Umm));
    assert_eq!(loads(&effects), [(LogSource::Umm, "/game", 1)]);
    logs(&mut app, loaded(LogSource::Game, "/game", "game"));
    assert!(app.logs.log().is_none() && app.logs.loading);
    logs(&mut app, loaded(LogSource::Umm, "/game", "umm"));
    assert_eq!(app.logs.log().unwrap().text, "umm");
    assert!(!app.logs.loading);
    // Answers for a game that is no longer selected are dropped too.
    logs(&mut app, loaded(LogSource::Umm, "/other", "other"));
    assert_eq!(app.logs.log().unwrap().text, "umm");
}

#[test]
fn selecting_the_shown_source_does_nothing_and_refresh_keeps_the_old_text() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    let loaded = logs::Action::Loaded {
        source: LogSource::Game,
        game_path: "/game".into(),
        result: Ok(text("old")),
    };
    logs(&mut app, loaded);
    assert!(logs(&mut app, logs::Action::Select(LogSource::Game)).is_empty());
    let effects = logs(&mut app, logs::Action::Refresh);
    assert_eq!(loads(&effects).len(), 1);
    assert_eq!(
        app.logs.log().unwrap().text,
        "old",
        "shown until the new one arrives"
    );
    assert!(
        logs(&mut app, logs::Action::Refresh).is_empty(),
        "already loading"
    );
}

#[test]
fn leaving_the_page_throws_the_log_away_and_coming_back_reads_it_again() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    logs(
        &mut app,
        logs::Action::Loaded {
            source: LogSource::Game,
            game_path: "/game".into(),
            result: Ok(text("text")),
        },
    );
    let epoch = app.logs.epoch;
    logs(&mut app, logs::Action::Close);
    assert!(app.logs.result.is_none() && app.logs.epoch != epoch);
    assert!(!app.logs.open);
    let effects = logs(&mut app, logs::Action::Open);
    assert_eq!(loads(&effects), [(LogSource::Game, "/game", 1)]);
}

#[test]
fn the_source_survives_leaving_the_page() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    logs(&mut app, logs::Action::Select(LogSource::Umm));
    logs(&mut app, logs::Action::Close);
    let effects = logs(&mut app, logs::Action::Open);
    assert_eq!(loads(&effects), [(LogSource::Umm, "/game", 1)]);
}

#[test]
fn changing_the_game_reloads_and_losing_it_clears_the_page() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    let effects = detect(&mut app, Some("/other"));
    assert_eq!(loads(&effects), [(LogSource::Game, "/other", 1)]);
    let effects = detect(&mut app, None);
    assert!(loads(&effects).is_empty());
    assert!(app.logs.game_path.is_none() && app.logs.log().is_none());
}

#[test]
fn a_failed_read_is_kept_for_the_page_to_explain() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    logs(
        &mut app,
        logs::Action::Loaded {
            source: LogSource::Game,
            game_path: "/game".into(),
            result: Err("engine_timeout".into()),
        },
    );
    assert!(matches!(app.logs.result, Some(Err(_))) && !app.logs.loading);
}

#[test]
fn a_log_file_that_does_not_exist_shows_no_text() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    let mut log = text("");
    log.exists = false;
    logs(
        &mut app,
        logs::Action::Loaded {
            source: LogSource::Game,
            game_path: "/game".into(),
            result: Ok(log),
        },
    );
    assert!(app.logs.log().is_none());
    assert!(logs(&mut app, logs::Action::Copy).is_empty());
    assert!(logs(&mut app, logs::Action::Reveal).is_empty());
}

#[test]
fn copying_marks_the_button_until_its_own_timer_fires() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    logs(
        &mut app,
        logs::Action::Loaded {
            source: LogSource::Game,
            game_path: "/game".into(),
            result: Ok(text("hello")),
        },
    );
    let first = logs(&mut app, logs::Action::Copy);
    assert!(matches!(&first[0], Effect::Logs(logs::Effect::Copy(t)) if t == "hello"));
    let Effect::After { delay_ms, then } = first.last().unwrap() else {
        panic!("flow should start the timer");
    };
    assert_eq!(*delay_ms, 2000);
    assert!(app.logs.copied);
    // A second copy restarts the check mark: the first timer must not clear it.
    logs(&mut app, logs::Action::Copy);
    let Action::Logs(logs::Action::CopiedTick(first_tick)) = **then else {
        panic!("timer should send CopiedTick");
    };
    logs(&mut app, logs::Action::CopiedTick(first_tick));
    assert!(app.logs.copied);
    let latest = app.logs.copy_seq;
    logs(&mut app, logs::Action::CopiedTick(latest));
    assert!(!app.logs.copied);
}

#[test]
fn revealing_the_file_is_an_effect_except_in_a_preview() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    logs(
        &mut app,
        logs::Action::Loaded {
            source: LogSource::Game,
            game_path: "/game".into(),
            result: Ok(text("x")),
        },
    );
    let effects = logs(&mut app, logs::Action::Reveal);
    assert!(matches!(&effects[0], Effect::Logs(logs::Effect::Reveal(p)) if p == "/game/Log.txt"));
    let preview = Env {
        preview: true,
        ..ENV
    };
    assert!(update(&mut app, Action::Logs(logs::Action::Reveal), &preview).is_empty());
}

#[test]
fn mods_changing_throws_the_open_log_away_and_reads_it_again() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    let effects = logs(&mut app, logs::Action::Invalidate);
    assert_eq!(loads(&effects), [(LogSource::Game, "/game", 1)]);
    logs(&mut app, logs::Action::Close);
    assert!(
        logs(&mut app, logs::Action::Invalidate).is_empty(),
        "page closed"
    );
}

#[test]
fn names_for_tracing_are_feature_paths() {
    assert_eq!(Action::Logs(logs::Action::Open).name(), "Logs::Open");
    assert_eq!(
        Action::Game(game::Action::StatusTick).name(),
        "Game::StatusTick"
    );
    assert_eq!(
        Effect::Logs(logs::Effect::Copy(String::new())).name(),
        "Logs::Copy"
    );
    assert_eq!(Effect::Quit.name(), "Quit");
}
