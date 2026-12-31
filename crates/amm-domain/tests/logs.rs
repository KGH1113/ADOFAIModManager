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

fn load_text(app: &mut AppState, body: &str) {
    let source = app.logs.source;
    logs(
        app,
        logs::Action::Loaded {
            source,
            game_path: "/game".into(),
            result: Ok(text(body)),
        },
    );
}

#[test]
fn searching_and_filtering_keep_utf8_offsets_counts_and_original_line_numbers() {
    use logs::{Action::*, Filter as Criteria, Severity::*};
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, Open);
    let body = "No errors\r\n\r\n[모드] [Warning] a.b\r\n[Mod] [ERROR] AxB\r\nNullReferenceException: 한글 A.B a.b\r\n";
    load_text(&mut app, body);
    assert_eq!(app.logs.rows.total, 5);
    assert_eq!(app.logs.rows.errors, 2);
    logs(
        &mut app,
        Filter(Criteria {
            query: "a.b".into(),
            severity: Some(Error),
        }),
    );
    let rows = &app.logs.rows;
    assert_eq!((rows.found, rows.errors, rows.warnings), (2, 1, 1));
    assert_eq!(rows.lines.len(), 1);
    let line = &rows.lines[0];
    assert_eq!(line.number, 5);
    let raw = &body[line.text.clone()];
    assert_eq!(
        line.matches
            .iter()
            .map(|r| &raw[r.clone()])
            .collect::<Vec<_>>(),
        ["A.B", "a.b"]
    );
    assert!(matches!(&logs(&mut app, Copy)[0], Effect::Logs(logs::Effect::Copy(t)) if t == raw));
    logs(&mut app, Context(Some(3)));
    assert_eq!(
        app.logs.context, None,
        "only a visible result can be expanded"
    );
    logs(&mut app, Context(Some(5)));
    assert_eq!(app.logs.rows.lines.len(), 5);
    assert!(matches!(&logs(&mut app, Copy)[0], Effect::Logs(logs::Effect::Copy(t)) if t == body));
    logs(&mut app, Context(None));
    assert_eq!(app.logs.rows.lines[0].number, 5);
    assert_eq!(app.logs.filter().query, "a.b");
    assert!(!app.logs.copied);
}

#[test]
fn filters_follow_the_source_and_do_not_leak_into_a_different_game() {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    load_text(&mut app, "first\nsecond");
    let filter = logs::Filter {
        query: "숨김".into(),
        severity: None,
    };
    logs(&mut app, logs::Action::Filter(filter.clone()));
    assert!(logs(&mut app, logs::Action::Copy).is_empty());
    logs(&mut app, logs::Action::Select(LogSource::Umm));
    load_text(&mut app, "first\nsecond");
    assert_eq!(app.logs.rows.lines.len(), 2);
    logs(&mut app, logs::Action::Select(LogSource::Game));
    load_text(&mut app, "first\n숨김");
    assert_eq!(app.logs.filter(), &filter);
    assert_eq!(app.logs.rows.lines.len(), 1);
    logs(&mut app, logs::Action::Context(Some(2)));
    logs(&mut app, logs::Action::Refresh);
    load_text(&mut app, "changed");
    assert!(app.logs.context.is_none());
    assert_eq!(app.logs.filter(), &filter);
    assert!(app.logs.rows.lines.is_empty());
    detect(&mut app, Some("/another"));
    assert!(!app.logs.filter().active());
}

fn with_log(body: &str) -> AppState {
    let mut app = AppState::default();
    detect(&mut app, Some("/game"));
    logs(&mut app, logs::Action::Open);
    load_text(&mut app, body);
    app
}

#[test]
fn nested_exceptions_are_one_searchable_and_copyable_entry() {
    use logs::{Action::*, Filter as Criteria, Severity::*};
    let exception = [
        "[Tools] [Error] System.AggregateException: 외부 오류 ---> System.IO.IOException: open",
        "dyld[123]: tried: 'example.dylib'",
        "",
        "  at Example.Tools.Probe (System.String path) [0x0010] in <abc>:0",
        "  at Example.Tools.InstallAsync () [0x0001] in <abc>:0",
        "   --- End of inner exception stack trace ---",
        "  at System.Threading.Tasks.Task.Wait () [0x0021] in <abc>:0",
        "   --- End of inner exception stack trace ---",
        "---> (Inner Exception #0) System.InvalidOperationException: failed",
        "dyld[123]: tried: 'example.dylib'",
        "",
        "  at Example.Tools.Probe (System.String path) [0x0010] in <abc>:0",
        "  at Example.Tools.InstallAsync () [0x0001] in <abc>:0",
        "   --- End of inner exception stack trace ---",
        "  at System.Threading.Tasks.Task.Wait () [0x0021] in <abc>:0 <---",
    ]
    .join("\r\n");
    let body = format!("startup\r\n{exception}\r\n\r\n[Next] Active.\r\n[Next] [Error] Other\r\n");
    let mut app = with_log(&body);
    let rows = &app.logs.rows;
    assert_eq!((rows.total, rows.found, rows.errors), (19, 5, 2));
    assert_eq!(rows.lines[1].line_count, 15);
    assert_eq!(rows.lines[2].number, 17);
    assert_eq!(rows.lines[4].number, 19);
    logs(
        &mut app,
        Filter(Criteria {
            query: "tools.probe".into(),
            severity: Some(Error),
        }),
    );
    let rows = &app.logs.rows;
    assert_eq!((rows.found, rows.errors, rows.lines.len()), (1, 1, 1));
    let line = &rows.lines[0];
    assert_eq!(line.number, 2);
    assert_eq!(line.matches.len(), 2);
    assert!(
        line.matches
            .iter()
            .all(|m| &exception[m.clone()] == "Tools.Probe")
    );
    assert!(
        matches!(&logs(&mut app, Copy)[0], Effect::Logs(logs::Effect::Copy(t)) if t == &exception)
    );
    logs(&mut app, Context(Some(2)));
    assert_eq!(app.logs.rows.lines[1].number, 2);
    logs(&mut app, Context(None));
    assert_eq!(app.logs.rows.lines[0].line_count, 15);
    logs(&mut app, Refresh);
    load_text(&mut app, "new");
    assert!(app.logs.rows.lines.is_empty());
    assert_eq!(app.logs.rows.total, 1);
}

#[test]
fn unity_frames_mono_wrappers_and_adjacent_exceptions_keep_their_own_headers() {
    use logs::Severity::*;
    let app = with_log(concat!(
        "First message\n",
        "UnityEngine.StackTraceUtility:ExtractStackTrace ()\n",
        "UnityEngine.Debug:LogWarning (object)\n",
        "Example.Hook:Update () (at Assets/Hook.cs:42)\n",
        "(Filename: Assets/Hook.cs Line: 42)\n",
        "NullReferenceException: missing\n",
        "  at (wrapper managed-to-native) Example.Init(int)\n",
        "  --- End of stack trace from previous location where exception was thrown ---\n",
        "Example.Run () (at Assets/Run.cs:2)\n",
        "[Next] [Error] preflight failed\n",
        "  a separate indented message\n",
        "Shader.WarmupAllShaders ();\n",
        "Simple log\n",
        "UnityEngine.Debug:Log (object)\n",
        "last message\n",
        "UnityEngine.Debug:LogError (object)"
    ));
    let rows = &app.logs.rows;
    assert_eq!((rows.warnings, rows.errors), (1, 3));
    assert_eq!(
        rows.lines
            .iter()
            .map(|l| (l.number, l.line_count, l.severity))
            .collect::<Vec<_>>(),
        [
            (1, 5, Some(Warning)),
            (6, 4, Some(Error)),
            (10, 1, Some(Error)),
            (11, 1, None),
            (12, 1, None),
            (13, 2, None),
            (15, 2, Some(Error)),
        ]
    );
}

#[test]
fn unhandled_exception_headings_and_native_traces_stop_at_the_next_error() {
    let app = with_log(concat!(
        "Unhandled Exception:\n",
        "System.IO.IOException: read failed\n",
        "  at Sample.Loader.Run\n",
        "Caused by: System.InvalidOperationException: missing file\n",
        "  at Sample.Read ()\n",
        "Crash!!!\n",
        "Stacktrace:\n",
        "0x00000000 (Unity) ExampleFrame\n",
        "[Mod] [Warning] recovered\n",
        "\n",
        "Normal output",
    ));
    let rows = &app.logs.rows;
    assert_eq!((rows.total, rows.errors, rows.warnings), (11, 2, 1));
    assert_eq!(
        rows.lines.iter().map(|e| e.line_count).collect::<Vec<_>>(),
        [5, 3, 1, 1, 1]
    );
}

#[test]
fn recognizes_diagnostics_without_counting_gameplay_failures_as_runtime_errors() {
    use logs::Severity::*;
    let errors = [
        "[Mod] [Render] Hardware encoder preflight failed: no encoder",
        "[Mod] [Webcam] capture.end failed: no frames",
        "[Mod] [Microphone] Pending recording metadata is invalid. error=Could not find file",
        "2026-01-01 12:34:56.123 [Mod] [ERR] unavailable",
        "[모드] [오류] 시작할 수 없습니다",
        "System.IO.FileNotFoundException: resource",
    ];
    let warnings = [
        "The referenced script on this Behaviour (Game Object 'Example') is missing!",
        "The referenced script (Example.Script) on this Behaviour is missing!",
        "Async Input >> WARNING: Async input is not working properly!",
        "<b>DOTWEEN ► </b>Max Tweens reached: capacity has automatically been increased",
        "[Mod] [FFmpeg] Shared FFmpeg installation is still missing after waiting.",
        "[Mod] [Render] Render cancelled; hardware encoder was unavailable.",
        "[Mod] [Recording/Input] 1 input event reached Mod over 2 s late.",
        "[Mod] [Recording/Input] 3 input events reached Mod over 1 s late.",
        "[Mod] This run will be saved without playable replay. reason=input_event_delayed",
        "[Mod] Discarded recording without a capture timeline anchor.",
        "[Mod] CaptureRunState finished after the run ended, so its value was not saved.",
        "[Mod] [Warning] Retry failed: will try again",
    ];
    let info = [
        "Error reporting enabled",
        "No Exception",
        "Copy finished. Failed: 0",
        "[Mod] Error=0.0 error=0x0",
        "[Mod] result=failed: no progress",
        "No errors",
        "Mods detected! Disabling exception capturing",
        "Skipping audio break checking. Detected delta time: 0.4",
        "[Mod] Skipped activity run without forward progress. result=failed, start=0",
        "[Mod] Skipped activity run without native input. result=aborted",
        "[Mod] error=0 error=none error=false error=null",
        "Loaded Mods/Warning/Error.wav",
        "Initialized fallback backend.",
        "Manager FINISH. SUCCESSFUL LOADED 20/20 MODS",
    ];
    for (expected, group) in [
        (Some(Error), &errors[..]),
        (Some(Warning), &warnings[..]),
        (None, &info[..]),
    ] {
        let app = with_log(&group.join("\n"));
        assert_eq!(app.logs.rows.lines.len(), group.len());
        for (line, sample) in app.logs.rows.lines.iter().zip(group) {
            assert_eq!(line.severity, expected, "{sample}");
        }
    }
}
