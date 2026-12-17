//! The app update state machine. The first group is the old controller tests, moved here with
//! the machine and run on its methods; the second runs whole scenarios through `update`,
//! which is how the app reaches them.
use amm_domain::{
    Action, AppState, Effect, Env, Platform,
    app_update::{
        self, Busy, ErrorKind, Phase, UpdateError, UpdateStatus, Version,
        state::{CHECK_INTERVAL, CHECK_TIMEOUT, DOWNLOAD_TIMEOUT, Lock, State, Step},
    },
    mods::imports::Download,
    settings::{self, Settings},
    update,
};
use std::time::Duration;

fn ms(d: Duration) -> u64 {
    d.as_millis() as u64
}

fn setup(automatic: Option<bool>, admin: bool) -> State {
    State::new(
        Version::new(0, 3, 2),
        "es".into(),
        automatic,
        false,
        true,
        admin,
    )
}

/// What a check reports for a feed that offers `version`.
fn checked(state: &mut State, version: Version) -> Step {
    if version > state.running {
        state.observe(
            &UpdateStatus::Available(version),
            Some("release notes".into()),
        )
    } else {
        state.observe(&UpdateStatus::UpToDate, None)
    }
}

fn found(state: &mut State) {
    assert_eq!(checked(state, Version::new(0, 4, 0)), Step::Download);
    assert_eq!(state.status_key(), "updates.downloading");
    assert_eq!(
        state.observe(
            &UpdateStatus::Downloading {
                downloaded: 12,
                total: Some(128)
            },
            None
        ),
        Step::None
    );
    assert_eq!(state.progress, Some((12, Some(128))));
}

fn verified(state: &mut State) {
    assert_eq!(
        state.observe(&UpdateStatus::Available(Version::new(0, 4, 0)), None),
        Step::None
    );
    assert_eq!(state.status_key(), "updates.ready");
    assert_eq!(state.action_key(), "updates.restart");
    assert!(state.progress.is_none());
}

fn ready(admin: bool) -> State {
    let mut state = setup(None, admin);
    assert_eq!(state.startup(0), Step::Check);
    found(&mut state);
    verified(&mut state);
    state
}

fn fail(state: &mut State, kind: ErrorKind) {
    assert_eq!(
        state.observe(&UpdateStatus::Errored(UpdateError::new(kind, "test")), None),
        Step::None
    );
    assert_eq!(state.status_key(), "updates.error");
    assert!(!state.blocking());
}

/// `install`, with the native engine lock granted.
fn install(state: &mut State, from_dialog: bool) -> Step {
    match state.install(from_dialog) {
        Step::Lock => state.locked(true),
        step => step,
    }
}

#[test]
fn startup_uses_loaded_language_and_asks_once_before_installing() {
    let mut state = ready(false);
    assert_eq!(state.language, "es");
    assert_eq!(state.running, Version::new(0, 3, 2));
    assert_eq!(state.available, Some(Version::new(0, 4, 0)));
    assert_eq!(state.notes.as_deref(), Some("release notes"));
    assert!(state.confirming());
    assert_eq!(state.admin_warning_key(), None);
    assert_eq!(install(&mut state, false), Step::None);
    assert_eq!(install(&mut state, true), Step::Install);
    assert_eq!(state.status_key(), "updates.installing");
    assert!(!state.confirming());
    state.defer();
    assert!(state.blocking());
    assert_eq!(
        state.observe(&UpdateStatus::Staged(Version::new(0, 4, 0)), None),
        Step::Restart
    );
    assert_eq!(install(&mut state, true), Step::None);
    assert_eq!(install(&mut state, false), Step::None);
    assert_eq!(state.check(0, true), Step::None);
}

#[test]
fn package_warning_only_during_prompt_and_close_preserves_download() {
    let mut state = ready(true);
    assert_eq!(state.admin_warning_key(), Some("updates.confirmAdmin"));
    state.defer();
    assert_eq!(state.admin_warning_key(), None);
    assert!(!state.blocking());
    assert_eq!(install(&mut state, true), Step::None);
    assert_eq!(state.check(0, true), Step::None);
    assert_eq!(install(&mut state, false), Step::Install);
}

#[test]
fn later_during_check_or_download_revokes_prompt_but_download_finishes() {
    for during_check in [true, false] {
        let mut state = setup(None, false);
        assert_eq!(state.startup(0), Step::Check);
        if during_check {
            state.defer();
        }
        found(&mut state);
        if !during_check {
            state.defer();
        }
        assert!(!state.blocking());
        verified(&mut state);
        assert!(!state.confirming());
        assert_eq!(install(&mut state, false), Step::Install);
    }
}

#[test]
fn legacy_preferences_default_on_and_startup_and_manual_checks_deduplicate() {
    let mut state = setup(None, false);
    let now = 0;
    assert!(state.automatic);
    assert_eq!(state.startup(now), Step::Check);
    assert_eq!(state.startup(now), Step::None);
    assert_eq!(state.check(now, true), Step::None);
    assert_eq!(state.status_key(), "updates.checking");
    assert_eq!(checked(&mut state, Version::new(0, 3, 2)), Step::None);
    assert_eq!(state.status_key(), "updates.current");
    assert!(!state.blocking());
    assert_eq!(state.action_key(), "updates.check");
    assert_eq!(state.check(now, true), Step::Check);
    assert_eq!(checked(&mut state, Version::new(0, 2, 9)), Step::None);
    assert_eq!(state.phase, Phase::Idle);
}

#[test]
fn automatic_off_allows_manual_and_enabling_does_not_block() {
    for manual in [false, true] {
        let mut state = setup(Some(false), false);
        assert_eq!(state.startup(0), Step::None);
        assert_eq!(state.status_key(), "updates.hintManual");
        assert_eq!(state.check(0, false), Step::None);
        if !manual {
            state.automatic = true;
        }
        assert_eq!(state.check(0, manual), Step::Check);
        assert!(!state.blocking());
        found(&mut state);
        verified(&mut state);
        assert!(!state.confirming());
        assert_eq!(install(&mut state, false), Step::Install);
    }
}

#[test]
fn periodic_focus_recovery_and_reenable_share_the_last_check() {
    let mut state = setup(None, false);
    let now = 0;
    let interval = ms(CHECK_INTERVAL);
    assert_eq!(state.startup(now), Step::Check);
    fail(&mut state, ErrorKind::Network);
    state.automatic = false;
    assert_eq!(state.check(now + interval, false), Step::None);
    state.automatic = true;
    assert_eq!(state.check(now + 1_799_000, false), Step::None);
    assert_eq!(state.due_in(now + 1_799_000), Duration::from_secs(1));
    assert_eq!(state.check(now + 1_800_000, false), Step::Check);
    assert_eq!(state.check(now + interval, false), Step::None);
    found(&mut state);
    verified(&mut state);
    assert!(!state.confirming());
    assert_eq!(state.check(now + interval * 2, false), Step::None);
}

#[test]
fn blocked_install_opens_workspace_until_every_operation_finishes() {
    for busy in [
        Busy {
            engine: true,
            ..Busy::default()
        },
        Busy {
            mod_download: true,
            ..Busy::default()
        },
        Busy {
            import_confirmation: true,
            ..Busy::default()
        },
    ] {
        let mut state = ready(false);
        state.busy = busy;
        assert!(!state.can_restart());
        assert_eq!(install(&mut state, true), Step::None);
        assert!(!state.blocking());
        assert_eq!(install(&mut state, false), Step::None);
        state.busy = Busy::default();
        assert!(state.can_restart());
        assert_eq!(install(&mut state, false), Step::Install);
    }
}

#[test]
fn failed_download_or_signature_requires_fresh_check() {
    for kind in [ErrorKind::Verification, ErrorKind::Network] {
        let mut state = setup(None, false);
        state.startup(0);
        found(&mut state);
        fail(&mut state, kind);
        assert_eq!(state.action_key(), "updates.retry");
        assert_eq!(install(&mut state, false), Step::None);
        assert_eq!(state.check(0, true), Step::Check);
        found(&mut state);
        verified(&mut state);
        assert!(!state.confirming());
    }
}

#[test]
fn cancelling_install_authorization_returns_quietly_to_ready() {
    let mut state = ready(true);
    for from_dialog in [true, false] {
        assert_eq!(install(&mut state, from_dialog), Step::Install);
        assert_eq!(state.lock, Lock::Held);
        let cancelled = UpdateError::new(ErrorKind::Cancelled, "cancelled");
        assert_eq!(
            state.observe(&UpdateStatus::Errored(cancelled), None),
            Step::None
        );
        assert_eq!(state.lock, Lock::Free);
        assert!(!state.blocking());
        assert!(!state.confirming());
        assert!(state.error.is_none());
        assert_eq!(state.status_key(), "updates.ready");
        assert_eq!(state.action_key(), "updates.restart");
        assert!(state.can_restart());
    }
}

#[test]
fn install_failure_unlocks_and_retries_without_downloading() {
    let mut state = ready(false);
    assert_eq!(install(&mut state, true), Step::Install);
    fail(&mut state, ErrorKind::Permission);
    assert_eq!(state.action_key(), "updates.restart");
    assert_eq!(install(&mut state, false), Step::Install);
    assert!(state.error.is_none());
    fail(&mut state, ErrorKind::Verification);
    assert_eq!(state.phase, Phase::Error);
    assert_eq!(install(&mut state, false), Step::None);
}

#[test]
fn deadline_unblocks_and_discards_late_results() {
    assert_eq!(CHECK_TIMEOUT, Duration::from_secs(10));
    assert_eq!(DOWNLOAD_TIMEOUT, Duration::from_secs(300));
    for downloading in [false, true] {
        let mut state = setup(None, false);
        state.startup(0);
        if downloading {
            found(&mut state);
        }
        assert_eq!(state.timeout(), Step::Cancel);
        assert!(!state.blocking());
        assert_eq!(checked(&mut state, Version::new(0, 4, 0)), Step::None);
        assert_eq!(state.phase, Phase::Error);
    }
    assert_eq!(ready(false).timeout(), Step::None);
}

#[test]
fn native_lock_race_retains_download_and_holds_guard_through_restart() {
    let mut state = ready(false);
    // Another job holds the engine: the lock is refused, the download stays.
    assert_eq!(state.install(true), Step::Lock);
    assert_eq!(state.lock, Lock::Acquiring);
    assert_eq!(state.locked(false), Step::None);
    assert_eq!(state.lock, Lock::Free);
    assert!(!state.blocking());
    assert!(state.can_restart());

    assert_eq!(install(&mut state, false), Step::Install);
    assert_eq!(state.lock, Lock::Held);
    fail(&mut state, ErrorKind::Permission);
    assert_eq!(state.lock, Lock::Free);
    assert_eq!(install(&mut state, false), Step::Install);
    assert_eq!(
        state.observe(&UpdateStatus::Staged(Version::new(0, 4, 0)), None),
        Step::Restart
    );
    assert_eq!(state.lock, Lock::Held);
}

fn options(automatic: bool, notify: bool) -> State {
    State::new(
        Version::new(0, 3, 2),
        "ko".into(),
        Some(automatic),
        notify,
        true,
        false,
    )
}

#[test]
fn notification_only_finds_without_downloading_or_blocking() {
    let mut state = options(false, true);
    assert_eq!(state.status_key(), "updates.hintNotify");
    assert_eq!(state.startup(0), Step::Check);
    assert!(!state.blocking(), "notifications never hold the window");
    assert_eq!(checked(&mut state, Version::new(0, 4, 0)), Step::None);
    assert_eq!(state.phase, Phase::Available);
    assert_eq!(state.status_key(), "updates.available");
    assert_eq!(state.action_key(), "updates.download");
    assert_eq!(state.available, Some(Version::new(0, 4, 0)));
    assert!(state.notes.is_some());
    assert!(!state.blocking() && !state.can_check());
    // No new check repeats the notification while the release waits.
    assert_eq!(state.check(ms(CHECK_INTERVAL), false), Step::None);
    assert_eq!(state.download(), Step::Download);
    assert_eq!(state.phase, Phase::Downloading);
    assert_eq!(state.download(), Step::None);
    verified(&mut state);
}

#[test]
fn automatic_updates_download_and_win_over_notifications() {
    let mut state = options(true, true);
    assert_eq!(state.status_key(), "updates.hint");
    assert_eq!(state.startup(0), Step::Check);
    assert!(state.blocking());
    found(&mut state);
    assert_eq!(state.download(), Step::None);
}

#[test]
fn both_options_off_only_check_manually_and_then_download() {
    let mut state = options(false, false);
    assert_eq!(state.status_key(), "updates.hintManual");
    assert_eq!(state.startup(0), Step::None);
    let later = ms(CHECK_INTERVAL);
    assert_eq!(state.check(later, false), Step::None);
    assert_eq!(state.check(later, true), Step::Check);
    found(&mut state);
}

#[test]
fn a_manual_check_downloads_even_with_notifications_only() {
    let mut state = options(false, true);
    assert_eq!(state.check(0, true), Step::Check);
    found(&mut state);
}

#[test]
fn up_to_date_notification_checks_stay_quiet() {
    let mut state = options(false, true);
    assert_eq!(state.startup(0), Step::Check);
    assert_eq!(checked(&mut state, Version::new(0, 3, 2)), Step::None);
    assert_eq!(state.phase, Phase::Idle);
    assert_eq!(state.status_key(), "updates.current");
}

// ── Scenarios through `update`: effects, stale results, timers ──

const ENV: Env = Env {
    now_ms: 1_000,
    platform: Platform::Macos,
    preview: false,
};

fn at(now_ms: u64) -> Env {
    Env { now_ms, ..ENV }
}

fn app(automatic: bool, notify: bool) -> AppState {
    let prefs = Settings {
        language: "ko".into(),
        auto_update: automatic,
        update_notify: notify,
        ..Default::default()
    };
    AppState {
        app_update: State::new(
            Version::new(0, 3, 2),
            "ko".into(),
            Some(automatic),
            notify,
            true,
            false,
        ),
        settings: settings::State::new(prefs, None),
        ..Default::default()
    }
}

fn send(app: &mut AppState, now_ms: u64, action: app_update::Action) -> Vec<app_update::Effect> {
    update(app, Action::AppUpdate(action), &at(now_ms))
        .into_iter()
        .filter_map(|e| match e {
            Effect::AppUpdate(e) => Some(e),
            _ => None,
        })
        .collect()
}

/// A settings change, and the update effects the flow derives from it.
fn saved(app: &mut AppState, now_ms: u64, action: settings::Action) -> Vec<app_update::Effect> {
    update(app, Action::Settings(action), &at(now_ms))
        .into_iter()
        .filter_map(|e| match e {
            Effect::AppUpdate(e) => Some(e),
            _ => None,
        })
        .collect()
}

fn names(effects: &[app_update::Effect]) -> Vec<&'static str> {
    effects
        .iter()
        .map(|e| e.name().strip_prefix("AppUpdate::").unwrap())
        .collect()
}

fn observed(attempt: u64, status: UpdateStatus) -> app_update::Action {
    app_update::Action::Observed {
        attempt,
        status,
        notes: None,
    }
}

/// An automatic update that has been found, downloaded and verified: ready to install.
fn ready_app() -> AppState {
    let mut app = app(true, true);
    send(&mut app, 1_000, app_update::Action::Startup);
    let v = Version::new(0, 4, 0);
    send(
        &mut app,
        1_100,
        observed(1, UpdateStatus::Available(v.clone())),
    );
    send(&mut app, 1_200, observed(1, UpdateStatus::Available(v)));
    assert_eq!(app.app_update.phase, Phase::Ready);
    app
}

#[test]
fn startup_arms_the_check_deadline_and_runs_attempt_one() {
    let mut app = app(true, true);
    let effects = send(&mut app, 1_000, app_update::Action::Startup);
    assert_eq!(names(&effects), ["SetDeadline", "Check"]);
    assert!(matches!(
        effects[0],
        app_update::Effect::SetDeadline { ms: 10_000, .. }
    ));
    assert!(matches!(
        effects[1],
        app_update::Effect::Check { attempt: 1 }
    ));
    assert_eq!(app.app_update.phase, Phase::Checking);
    assert!(
        app.app_update.blocking(),
        "automatic updates hold the window for a startup offer"
    );
    // Starting twice does nothing.
    assert!(send(&mut app, 1_001, app_update::Action::Startup).is_empty());
}

#[test]
fn a_current_version_clears_the_deadline_and_plans_the_next_check() {
    let mut app = app(true, false);
    send(&mut app, 1_000, app_update::Action::Startup);
    let effects = send(&mut app, 1_500, observed(1, UpdateStatus::UpToDate));
    assert_eq!(
        names(&effects),
        ["ClearDeadline", "ResetAttempt", "Schedule"]
    );
    // 30 minutes after the check began, not after the answer came.
    assert!(matches!(
        effects[2],
        app_update::Effect::Schedule { in_ms: 1_799_500 }
    ));
    assert_eq!(app.app_update.status_key(), "updates.current");
    // The timer runs out and the next attempt starts.
    let effects = send(&mut app, 1_801_000, app_update::Action::CheckTick);
    assert_eq!(names(&effects), ["SetDeadline", "Check"]);
    assert!(matches!(
        effects[1],
        app_update::Effect::Check { attempt: 2 }
    ));
}

#[test]
fn results_of_an_old_attempt_are_dropped() {
    let mut app = app(true, true);
    send(&mut app, 1_000, app_update::Action::Startup);
    send(&mut app, 1_100, observed(1, UpdateStatus::UpToDate));
    // The next check is attempt 2. A late answer to attempt 1 must not finish it.
    send(&mut app, 1_801_000, app_update::Action::CheckTick);
    assert!(send(&mut app, 1_801_100, observed(1, UpdateStatus::UpToDate)).is_empty());
    assert_eq!(app.app_update.phase, Phase::Checking);
    // After the attempt was thrown away nothing it sends counts either.
    send(&mut app, 1_801_200, observed(2, UpdateStatus::UpToDate));
    assert!(send(&mut app, 1_801_300, observed(2, UpdateStatus::UpToDate)).is_empty());
}

#[test]
fn a_found_release_starts_the_download_with_its_own_deadline() {
    let mut app = app(true, true);
    send(&mut app, 1_000, app_update::Action::Startup);
    let effects = send(
        &mut app,
        1_100,
        observed(1, UpdateStatus::Available(Version::new(0, 4, 0))),
    );
    assert_eq!(names(&effects), ["SetDeadline", "Download"]);
    assert!(matches!(
        effects[0],
        app_update::Effect::SetDeadline { ms: 300_000, .. }
    ));
    let effects = send(
        &mut app,
        1_200,
        observed(
            1,
            UpdateStatus::Downloading {
                downloaded: 5,
                total: Some(10),
            },
        ),
    );
    assert!(effects.is_empty());
    assert_eq!(app.app_update.progress, Some((5, Some(10))));
    let effects = send(
        &mut app,
        1_300,
        observed(1, UpdateStatus::Available(Version::new(0, 4, 0))),
    );
    assert_eq!(names(&effects), ["ClearDeadline"]);
    assert_eq!(app.app_update.phase, Phase::Ready);
}

#[test]
fn a_result_that_waited_past_the_deadline_counts_as_a_timeout() {
    let mut app = app(true, false);
    send(&mut app, 1_000, app_update::Action::Startup);
    // The check was due at 11_000 but the answer is only handled at 11_050.
    let effects = send(&mut app, 11_050, observed(1, UpdateStatus::UpToDate));
    assert_eq!(
        names(&effects),
        ["Cancel", "ClearDeadline", "ResetAttempt", "Schedule"]
    );
    assert_eq!(app.app_update.phase, Phase::Error);
    assert!(!app.app_update.blocking());
}

#[test]
fn only_the_current_deadline_times_out() {
    let mut app = app(true, true);
    let effects = send(&mut app, 1_000, app_update::Action::Startup);
    let app_update::Effect::SetDeadline { id, .. } = effects[0] else {
        panic!("a check sets a deadline")
    };
    assert!(send(&mut app, 2_000, app_update::Action::Timeout { id: id + 1 }).is_empty());
    assert_eq!(app.app_update.phase, Phase::Checking);
    let effects = send(&mut app, 11_000, app_update::Action::Timeout { id });
    assert_eq!(names(&effects)[0], "Cancel");
    assert_eq!(app.app_update.phase, Phase::Error);
    // Once it has fired, it is spent.
    assert!(send(&mut app, 11_001, app_update::Action::Timeout { id }).is_empty());
}

#[test]
fn installing_takes_the_lock_first_and_gives_it_back_on_failure() {
    let mut app = ready_app();
    let effects = send(&mut app, 2_000, app_update::Action::Confirm);
    assert_eq!(names(&effects), ["AcquireLock"]);
    assert_eq!(
        app.app_update.phase,
        Phase::Ready,
        "not installing until the lock is held"
    );
    // A second click while waiting for the lock does nothing.
    assert!(send(&mut app, 2_001, app_update::Action::Confirm).is_empty());
    let effects = send(&mut app, 2_002, app_update::Action::LockResult(true));
    assert_eq!(names(&effects), ["Install"]);
    assert!(matches!(&effects[0], app_update::Effect::Install { language } if language == "ko"));
    assert_eq!(app.app_update.phase, Phase::Installing);
    let failure = UpdateError::new(ErrorKind::Permission, "denied");
    let effects = send(&mut app, 2_100, observed(1, UpdateStatus::Errored(failure)));
    assert_eq!(names(&effects), ["ReleaseLock"]);
    assert_eq!(app.app_update.phase, Phase::Ready);
    assert!(app.app_update.can_restart());
}

#[test]
fn a_refused_lock_defers_and_a_late_one_is_handed_back() {
    let mut app = ready_app();
    send(&mut app, 2_000, app_update::Action::Confirm);
    assert!(send(&mut app, 2_001, app_update::Action::LockResult(false)).is_empty());
    assert!(!app.app_update.blocking());
    assert_eq!(app.app_update.lock, Lock::Free);
    // A grant that nobody waits for is released.
    let effects = send(&mut app, 2_002, app_update::Action::LockResult(true));
    assert_eq!(names(&effects), ["ReleaseLock"]);
    // So is one that arrives after something else started.
    send(&mut app, 3_000, app_update::Action::Primary);
    app.ui.busy = Some("test");
    settle(&mut app);
    assert!(app.app_update.busy.engine);
    let effects = send(&mut app, 3_002, app_update::Action::LockResult(true));
    assert_eq!(names(&effects), ["ReleaseLock"]);
    assert_eq!(app.app_update.phase, Phase::Ready);
}

#[test]
fn the_restart_keeps_the_lock_and_busy_work_blocks_the_button() {
    let mut app = ready_app();
    app.mods.imports.download = Some(Download {
        id: "keyboardchatterblocker".into(),
        request_id: "test".into(),
    });
    settle(&mut app);
    assert!(app.app_update.busy.mod_download);
    // The startup dialog's button gives up and opens the workspace; the status button waits.
    assert!(send(&mut app, 2_001, app_update::Action::Confirm).is_empty());
    assert!(!app.app_update.blocking());
    assert!(send(&mut app, 2_001, app_update::Action::Primary).is_empty());
    app.mods.imports.download = None;
    settle(&mut app);
    assert_eq!(app.app_update.busy, Busy::default());
    assert_eq!(
        names(&send(&mut app, 2_003, app_update::Action::Primary)),
        ["AcquireLock"]
    );
    send(&mut app, 2_004, app_update::Action::LockResult(true));
    let effects = send(
        &mut app,
        2_100,
        observed(1, UpdateStatus::Staged(Version::new(0, 4, 0))),
    );
    assert_eq!(names(&effects), ["Restart"]);
    assert_eq!(app.app_update.lock, Lock::Held);
}

#[test]
fn the_primary_button_checks_downloads_or_restarts_by_phase() {
    // Idle: a manual check, even with everything automatic off.
    let mut app = app(false, false);
    app.app_update.checked = true;
    let effects = send(&mut app, 1_000, app_update::Action::Primary);
    assert_eq!(names(&effects), ["SetDeadline", "Check"]);
    // A notification-only finding: the button downloads it.
    let mut app = app_with_notification();
    let effects = send(&mut app, 1_000, app_update::Action::Primary);
    assert_eq!(names(&effects), ["SetDeadline", "Download"]);
}

/// Let the rules see what a test changed in another feature's state.
fn settle(app: &mut AppState) {
    update(
        app,
        Action::Ui(amm_domain::ui::Action::SetCompact(false)),
        &ENV,
    );
}

fn app_with_notification() -> AppState {
    let mut app = app(false, true);
    send(&mut app, 1_000, app_update::Action::Startup);
    send(
        &mut app,
        1_100,
        observed(1, UpdateStatus::Available(Version::new(0, 4, 0))),
    );
    assert_eq!(app.app_update.phase, Phase::Available);
    app
}

#[test]
fn turning_automatic_updates_on_downloads_what_a_notification_found() {
    let mut app = app_with_notification();
    let effects = saved(&mut app, 2_000, settings::Action::ToggleAutoUpdate);
    assert_eq!(names(&effects), ["SetDeadline", "Download"]);
    assert_eq!(app.app_update.phase, Phase::Downloading);
    // The same value again changes nothing.
    assert!(send(&mut app, 2_001, app_update::Action::SetAutomatic(true)).is_empty());
}

#[test]
fn turning_both_options_off_stops_the_periodic_timer() {
    let mut app = app(true, true);
    send(&mut app, 1_000, app_update::Action::Startup);
    send(&mut app, 1_100, observed(1, UpdateStatus::UpToDate));
    assert!(app.app_update.scheduled.is_some());
    assert!(saved(&mut app, 2_000, settings::Action::ToggleAutoUpdate).is_empty());
    let effects = saved(&mut app, 2_001, settings::Action::ToggleUpdateNotify);
    assert_eq!(names(&effects), ["Unschedule"]);
    assert!(app.app_update.scheduled.is_none());
    // Turning one on again asks right away; the last check is still recent, so it only plans.
    let effects = saved(&mut app, 3_000, settings::Action::ToggleUpdateNotify);
    assert_eq!(names(&effects), ["Schedule"]);
}

#[test]
fn closing_the_dialog_collapses_the_notes_and_never_interrupts_an_install() {
    let mut app = ready_app();
    send(&mut app, 2_000, app_update::Action::ToggleNotes);
    assert!(app.app_update.notes_open);
    send(&mut app, 2_001, app_update::Action::Defer);
    assert!(!app.app_update.notes_open && !app.app_update.blocking());

    let mut app = ready_app();
    send(&mut app, 2_000, app_update::Action::Confirm);
    send(&mut app, 2_001, app_update::Action::LockResult(true));
    send(&mut app, 2_002, app_update::Action::ToggleNotes);
    send(&mut app, 2_003, app_update::Action::Defer);
    assert!(
        app.app_update.blocking(),
        "Esc does not close the install screen"
    );
    assert!(app.app_update.notes_open);
}

#[test]
fn a_toast_closed_for_one_release_stays_closed() {
    let mut app = app_with_notification();
    let v = Version::new(0, 4, 0);
    send(&mut app, 2_000, app_update::Action::CloseToast(v.clone()));
    assert_eq!(app.app_update.toast_closed, Some(v));
}

#[test]
fn migration_notice_opens_for_appimage_and_its_button_opens_the_download_page() {
    let mut app = app(true, true);
    app.app_update = app.app_update.clone().with_appimage(Some("deb"));
    assert!(app.app_update.migration_open && app.app_update.appimage);
    send(&mut app, 1_000, app_update::Action::DismissMigration);
    assert!(!app.app_update.migration_open);
    let effects = update(
        &mut app,
        Action::AppUpdate(app_update::Action::OpenDownloadPage),
        &ENV,
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::OpenUrl(url) if url == app_update::state::DOWNLOAD_PAGE))
    );
}

#[test]
fn saved_settings_reach_the_update_machine_through_the_flow() {
    let mut app = app(true, true);
    send(&mut app, 1_000, app_update::Action::Startup);
    send(&mut app, 1_100, observed(1, UpdateStatus::UpToDate));
    // The auto-update checkbox: the machine follows the saved value.
    update(
        &mut app,
        Action::Settings(settings::Action::ToggleAutoUpdate),
        &ENV,
    );
    assert!(!app.settings.prefs.auto_update);
    assert!(!app.app_update.automatic);
    update(
        &mut app,
        Action::Settings(settings::Action::ToggleUpdateNotify),
        &ENV,
    );
    assert!(!app.app_update.notify);
    assert!(
        app.app_update.scheduled.is_none(),
        "nothing is due any more"
    );
    // The language picker: 2 is English.
    update(
        &mut app,
        Action::Settings(settings::Action::ChooseLanguage(2)),
        &ENV,
    );
    assert_eq!(app.app_update.language, "en");
    // A preview scene keeps its own update state.
    let mut scene = AppState::default();
    scene.app_update.automatic = false;
    let preview = Env {
        preview: true,
        ..ENV
    };
    update(
        &mut scene,
        Action::Settings(settings::Action::ToggleUpdateNotify),
        &preview,
    );
    assert!(!scene.app_update.automatic && scene.app_update.notify);
}
