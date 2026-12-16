//! Deterministic controller and view-model tests. A fake source exercises
//! the real version comparison. Model driver completions one at a time to
//! interleave foreground events without sleeping or touching a real install.
use super::*;
use gpui_updater::{Asset, EngineConfig, Release, UpdateEngine, UpdateError, UpdateSource};

struct FakeSource(Version);

impl UpdateSource for FakeSource {
    fn fetch_latest(&self) -> gpui_updater::Result<Release> {
        Ok(Release::new(
            self.0.clone(),
            Asset::new("test.dmg", "https://example.invalid/test.dmg", 128),
        )
        .with_notes("release notes"))
    }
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

fn checked(state: &mut State, version: Version) -> Effect {
    let engine = UpdateEngine::new(
        FakeSource(version),
        EngineConfig::new(state.view.running.clone()),
    );
    match engine.check().unwrap() {
        Some(release) => state.observe(
            &UpdateStatus::Available(release.version.clone()),
            Some(&release),
        ),
        None => state.observe(&UpdateStatus::UpToDate, None),
    }
}

fn found(state: &mut State) {
    assert_eq!(checked(state, Version::new(0, 4, 0)), Effect::Download);
    assert_eq!(state.view.status_key(), "updates.downloading");
    assert_eq!(
        state.observe(
            &UpdateStatus::Downloading {
                downloaded: 12,
                total: Some(128)
            },
            None
        ),
        Effect::None
    );
    assert_eq!(state.view.progress, Some((12, Some(128))));
}

fn verified(state: &mut State) {
    assert_eq!(
        state.observe(&UpdateStatus::Available(Version::new(0, 4, 0)), None),
        Effect::None
    );
    assert_eq!(state.view.status_key(), "updates.ready");
    assert_eq!(state.view.action_key(), "updates.restart");
    assert!(state.view.progress.is_none());
}

fn ready(admin: bool) -> State {
    let mut state = setup(None, admin);
    assert_eq!(state.startup(Instant::now()), Effect::Check);
    found(&mut state);
    verified(&mut state);
    state
}

fn fail(state: &mut State, kind: ErrorKind) {
    assert_eq!(
        state.observe(&UpdateStatus::Errored(UpdateError::new(kind, "test")), None),
        Effect::None
    );
    assert_eq!(state.view.status_key(), "updates.error");
    assert!(!state.view.blocking());
}

#[test]
fn startup_uses_loaded_language_and_asks_once_before_installing() {
    let mut state = ready(false);
    assert_eq!(state.view.language, "es");
    assert_eq!(state.view.running, Version::new(0, 3, 2));
    assert_eq!(state.view.available, Some(Version::new(0, 4, 0)));
    assert_eq!(state.view.notes.as_deref(), Some("release notes"));
    assert!(state.view.confirming());
    assert_eq!(state.view.admin_warning_key(), None);
    assert_eq!(state.install(false), Effect::None);
    assert_eq!(state.install(true), Effect::Install);
    assert_eq!(state.view.status_key(), "updates.installing");
    assert!(!state.view.confirming());
    state.defer();
    assert!(state.view.blocking());
    assert_eq!(
        state.observe(&UpdateStatus::Staged(Version::new(0, 4, 0)), None),
        Effect::Restart
    );
    assert_eq!(state.install(true), Effect::None);
    assert_eq!(state.install(false), Effect::None);
    assert_eq!(state.check(Instant::now(), true), Effect::None);
}

#[test]
fn package_warning_only_during_prompt_and_close_preserves_download() {
    let mut state = ready(true);
    assert_eq!(state.view.admin_warning_key(), Some("updates.confirmAdmin"));
    state.defer();
    assert_eq!(state.view.admin_warning_key(), None);
    assert!(!state.view.blocking());
    assert_eq!(state.install(true), Effect::None);
    assert_eq!(state.check(Instant::now(), true), Effect::None);
    assert_eq!(state.install(false), Effect::Install);
}

#[test]
fn later_during_check_or_download_revokes_prompt_but_download_finishes() {
    for during_check in [true, false] {
        let mut state = setup(None, false);
        assert_eq!(state.startup(Instant::now()), Effect::Check);
        if during_check {
            state.defer();
        }
        found(&mut state);
        if !during_check {
            state.defer();
        }
        assert!(!state.view.blocking());
        verified(&mut state);
        assert!(!state.view.confirming());
        assert_eq!(state.install(false), Effect::Install);
    }
}

#[test]
fn legacy_preferences_default_on_and_startup_and_manual_checks_deduplicate() {
    let mut state = setup(None, false);
    let now = Instant::now();
    assert!(state.view.automatic);
    assert_eq!(state.startup(now), Effect::Check);
    assert_eq!(state.startup(now), Effect::None);
    assert_eq!(state.check(now, true), Effect::None);
    assert_eq!(state.view.status_key(), "updates.checking");
    assert_eq!(checked(&mut state, Version::new(0, 3, 2)), Effect::None);
    assert_eq!(state.view.status_key(), "updates.current");
    assert!(!state.view.blocking());
    assert_eq!(state.view.action_key(), "updates.check");
    assert_eq!(state.check(now, true), Effect::Check);
    assert_eq!(checked(&mut state, Version::new(0, 2, 9)), Effect::None);
    assert_eq!(state.view.phase, Phase::Idle);
}

#[test]
fn automatic_off_allows_manual_and_enabling_does_not_block() {
    let now = Instant::now();
    for manual in [false, true] {
        let mut state = setup(Some(false), false);
        assert_eq!(state.startup(now), Effect::None);
        assert_eq!(state.view.status_key(), "updates.hintManual");
        assert_eq!(state.check(now, false), Effect::None);
        if !manual {
            state.view.automatic = true;
        }
        assert_eq!(state.check(now, manual), Effect::Check);
        assert!(!state.view.blocking());
        found(&mut state);
        verified(&mut state);
        assert!(!state.view.confirming());
        assert_eq!(state.install(false), Effect::Install);
    }
}

#[test]
fn periodic_focus_recovery_and_reenable_share_the_last_check() {
    let mut state = setup(None, false);
    let now = Instant::now();
    assert_eq!(state.startup(now), Effect::Check);
    fail(&mut state, ErrorKind::Network);
    state.view.automatic = false;
    assert_eq!(state.check(now + CHECK_INTERVAL, false), Effect::None);
    state.view.automatic = true;
    assert_eq!(
        state.check(now + Duration::from_secs(1799), false),
        Effect::None
    );
    assert_eq!(
        state.due_in(now + Duration::from_secs(1799)),
        Duration::from_secs(1)
    );
    assert_eq!(
        state.check(now + Duration::from_secs(1800), false),
        Effect::Check
    );
    assert_eq!(state.check(now + CHECK_INTERVAL, false), Effect::None);
    found(&mut state);
    verified(&mut state);
    assert!(!state.view.confirming());
    assert_eq!(state.check(now + CHECK_INTERVAL * 2, false), Effect::None);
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
        state.view.busy = busy;
        assert!(!state.view.can_restart());
        assert_eq!(state.install(true), Effect::None);
        assert!(!state.view.blocking());
        assert_eq!(state.install(false), Effect::None);
        state.view.busy = Busy::default();
        assert!(state.view.can_restart());
        assert_eq!(state.install(false), Effect::Install);
    }
}

#[test]
fn failed_download_or_signature_requires_fresh_check() {
    for kind in [ErrorKind::Verification, ErrorKind::Network] {
        let mut state = setup(None, false);
        state.startup(Instant::now());
        found(&mut state);
        fail(&mut state, kind);
        assert_eq!(state.view.action_key(), "updates.retry");
        assert_eq!(state.install(false), Effect::None);
        assert_eq!(state.check(Instant::now(), true), Effect::Check);
        found(&mut state);
        verified(&mut state);
        assert!(!state.view.confirming());
    }
}

#[test]
fn cancelling_install_authorization_returns_quietly_to_ready() {
    let mut state = ready(true);
    let guard = std::rc::Rc::new(());
    let shared = guard.clone();
    state.set_install_lock(move || Some(shared.clone()));
    for from_dialog in [true, false] {
        assert_eq!(state.install(from_dialog), Effect::Install);
        assert_eq!(std::rc::Rc::strong_count(&guard), 3);
        let cancelled = gpui_updater::Error::Cancelled.into();
        assert_eq!(
            state.observe(&UpdateStatus::Errored(cancelled), None),
            Effect::None
        );
        assert_eq!(std::rc::Rc::strong_count(&guard), 2);
        assert!(!state.view.blocking());
        assert!(!state.view.confirming());
        assert!(state.view.error.is_none());
        assert_eq!(state.view.status_key(), "updates.ready");
        assert_eq!(state.view.action_key(), "updates.restart");
        assert!(state.view.can_restart());
    }
}

#[test]
fn install_failure_unlocks_and_retries_without_downloading() {
    let mut state = ready(false);
    assert_eq!(state.install(true), Effect::Install);
    fail(&mut state, ErrorKind::Permission);
    assert_eq!(state.view.action_key(), "updates.restart");
    assert_eq!(state.install(false), Effect::Install);
    assert!(state.view.error.is_none());
    fail(&mut state, ErrorKind::Verification);
    assert_eq!(state.view.phase, Phase::Error);
    assert_eq!(state.install(false), Effect::None);
}

#[test]
fn deadline_unblocks_and_discards_late_results() {
    assert_eq!(CHECK_TIMEOUT, Duration::from_secs(10));
    assert_eq!(DOWNLOAD_TIMEOUT, Duration::from_secs(300));
    for downloading in [false, true] {
        let mut state = setup(None, false);
        state.startup(Instant::now());
        if downloading {
            found(&mut state);
        }
        assert_eq!(state.timeout(), Effect::Cancel);
        assert!(!state.view.blocking());
        assert_eq!(checked(&mut state, Version::new(0, 4, 0)), Effect::None);
        assert_eq!(state.view.phase, Phase::Error);
    }
    assert_eq!(ready(false).timeout(), Effect::None);
}

#[test]
fn native_lock_race_retains_download_and_holds_guard_through_restart() {
    use std::rc::Rc;
    let mut state = ready(false);
    state.set_install_lock(|| None::<()>);
    assert_eq!(state.install(true), Effect::None);
    assert!(!state.view.blocking());
    assert!(state.view.can_restart());

    let guard = Rc::new(());
    let acquire = Rc::downgrade(&guard);
    state.set_install_lock(move || acquire.upgrade());
    assert_eq!(state.install(false), Effect::Install);
    assert_eq!(Rc::strong_count(&guard), 2);
    fail(&mut state, ErrorKind::Permission);
    assert_eq!(Rc::strong_count(&guard), 1);
    assert_eq!(state.install(false), Effect::Install);
    assert_eq!(
        state.observe(&UpdateStatus::Staged(Version::new(0, 4, 0)), None),
        Effect::Restart
    );
    assert_eq!(Rc::strong_count(&guard), 2);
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
    assert_eq!(state.view.status_key(), "updates.hintNotify");
    assert_eq!(state.startup(Instant::now()), Effect::Check);
    assert!(
        !state.view.blocking(),
        "notifications never hold the window"
    );
    assert_eq!(checked(&mut state, Version::new(0, 4, 0)), Effect::None);
    assert_eq!(state.view.phase, Phase::Available);
    assert_eq!(state.view.status_key(), "updates.available");
    assert_eq!(state.view.action_key(), "updates.download");
    assert_eq!(state.view.available, Some(Version::new(0, 4, 0)));
    assert!(state.view.notes.is_some());
    assert!(!state.view.blocking() && !state.view.can_check());
    // No new check repeats the notification while the release waits.
    assert_eq!(
        state.check(Instant::now() + CHECK_INTERVAL, false),
        Effect::None
    );
    assert_eq!(state.download(), Effect::Download);
    assert_eq!(state.view.phase, Phase::Downloading);
    assert_eq!(state.download(), Effect::None);
    verified(&mut state);
}

#[test]
fn automatic_updates_download_and_win_over_notifications() {
    let mut state = options(true, true);
    assert_eq!(state.view.status_key(), "updates.hint");
    assert_eq!(state.startup(Instant::now()), Effect::Check);
    assert!(state.view.blocking());
    found(&mut state);
    assert_eq!(state.download(), Effect::None);
}

#[test]
fn both_options_off_only_check_manually_and_then_download() {
    let mut state = options(false, false);
    assert_eq!(state.view.status_key(), "updates.hintManual");
    assert_eq!(state.startup(Instant::now()), Effect::None);
    let later = Instant::now() + CHECK_INTERVAL;
    assert_eq!(state.check(later, false), Effect::None);
    assert_eq!(state.check(later, true), Effect::Check);
    found(&mut state);
}

#[test]
fn a_manual_check_downloads_even_with_notifications_only() {
    let mut state = options(false, true);
    assert_eq!(state.check(Instant::now(), true), Effect::Check);
    found(&mut state);
}

#[test]
fn up_to_date_notification_checks_stay_quiet() {
    let mut state = options(false, true);
    assert_eq!(state.startup(Instant::now()), Effect::Check);
    assert_eq!(checked(&mut state, Version::new(0, 3, 2)), Effect::None);
    assert_eq!(state.view.phase, Phase::Idle);
    assert_eq!(state.view.status_key(), "updates.current");
}
