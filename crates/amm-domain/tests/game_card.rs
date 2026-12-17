//! What the install card, the toast and the launch button read from the game state. These
//! scenarios used to live with the screens; they need no window.
use amm_domain::{
    Page, Platform,
    engine::{self, EngineResponse},
    game::{
        State,
        fixture::snapshot,
        installation::Installation,
        launch::{self, Status},
        overview::RowAction,
        umm::{Dialog, Effect, Job, Kind, Phase, Run, Source, WriteOption},
    },
};

fn scene(name: &str) -> EngineResponse {
    engine::parse(snapshot(name)).unwrap()
}
fn game(name: &str) -> Installation {
    scene(name).into()
}
fn manager(name: &str) -> State {
    let mut state = State::default();
    state.replace(scene(name));
    state
}
fn execution(effect: Option<Effect>) -> Run {
    let Some(Effect::Execute(run)) = effect else {
        panic!("Expected Execute, got {effect:?}")
    };
    run
}

#[test]
fn overview_and_row_notices_share_the_same_snapshot() {
    let mut m = manager("22-installed");
    let installed = m.installation.clone().unwrap();
    assert!(installed.doorstop_installed && installed.installed);
    assert_eq!(installed.summary_key(), "install.installedWith.doorstop");
    assert_eq!(installed.warning_key(&m.umm), None);
    assert_eq!(
        game("22-both").warning_key(&m.umm),
        Some("install.bothMethods")
    );
    assert_eq!(game("22-config").warning_key(&m.umm), Some("Config.xml"));
    let blank = game("20-no-game");
    assert!(!blank.detected && !blank.installed);
    let mut no_loader = snapshot("22-installed");
    no_loader["status"]["doorstopInstalled"] = serde_json::json!(false);
    assert!(!Installation::from(engine::parse(no_loader).unwrap()).installed);
    let old = game("23-update");
    assert_eq!(
        old.launch_row(Phase::Idle).unwrap().text,
        "launch.row.pendingSteam"
    );
    assert_eq!(old.welcome_action(), Some(Kind::Update));
    assert_eq!(old.update_description(), "0.32.5 → 0.34.2");
    m.umm.completed = Some(Kind::Install);
    m.umm.restore_inexact = true;
    assert_eq!(
        game("22-both").warning_key(&m.umm),
        Some("launch.restore.body")
    );
    assert_eq!(
        game("23-linux-proton").overview(&m.umm, Platform::Linux).1,
        "launch.done.subtitle.proton"
    );
}

#[test]
fn account_lookup_and_option_use_the_picked_game_and_do_not_quit_if_already_set() {
    let mut m = manager("24-unknown");
    assert_eq!(
        m.installation
            .as_ref()
            .unwrap()
            .launch_row(Phase::Idle)
            .unwrap()
            .action,
        Some(RowAction::Account)
    );
    assert!(m.launch_button(false).unverified);
    assert_eq!(m.start_umm(Source::Page, Kind::Option, true), None);
    assert_eq!(m.umm.dialog, Some(Dialog::Account));
    let Some(Effect::Load { path, account }) = m.pick_account("2".into()) else {
        panic!()
    };
    assert_eq!(account.as_deref(), Some("2"));
    assert_eq!(Some(path.as_str()), m.path());
    assert_eq!(m.account_for(Some("/another-game")), None);
    assert!(matches!(
        m.umm_loaded(Some(scene("22-installed"))),
        Some(Effect::LaunchGame {
            steam_was_running: None,
            ..
        })
    ));
    assert!(!m.operations.busy());
}

#[test]
fn steam_quit_holds_the_lock_until_an_explicit_option_write_and_single_game_launch() {
    let mut m = manager("24-missing-option");
    assert_eq!(m.launch_button(false).status, Status::NoOption);
    assert_eq!(
        m.start_umm(Source::Page, Kind::Option, true),
        Some(Effect::CheckSteam)
    );
    assert!(matches!(m.steam_checked(None), Some(Effect::Load { .. })));
    m.umm_loaded(None);
    assert_eq!(m.umm.dialog, Some(Dialog::Quit));
    assert!(matches!(m.quit_steam(), Some(Effect::QuitSteam(_))));
    m.quit_sent(0);
    assert!(m.operations.busy());
    assert!(m.begin_change(Job::Remove).is_none());
    assert!(m.quit_poll(None, 1_000).is_none());
    let run = execution(m.quit_poll(Some(false), 2_000));
    assert!(!run.elevated);
    assert_eq!(run.job, Job::Option);
    assert_eq!(Some(run.path.as_str()), m.path());
    assert!(matches!(
        m.umm_result(Ok(scene("22-installed"))),
        Some(Effect::LaunchGame {
            steam_was_running: Some(false),
            ..
        })
    ));
    assert!(m.launch_sent(true).is_none());
    assert!(!m.operations.busy());
}

#[test]
fn quit_timeout_and_cancelled_quit_never_force_an_option_write() {
    for cancel in [true, false] {
        let mut m = manager("21-uninstalled");
        m.start_umm(Source::Page, Kind::Install, false);
        m.steam_checked(Some(true));
        m.umm_loaded(None);
        m.quit_steam();
        m.quit_sent(0);
        if cancel {
            m.umm.cancel_quit();
            assert!(matches!(
                m.quit_poll(Some(false), 2_000),
                Some(Effect::OpenSteam(_))
            ));
            m.steam_open_sent(2_000);
            assert!(!m.operations.busy());
        } else {
            assert_eq!(m.quit_poll(None, 30_000), None);
            assert_eq!(m.umm.dialog, Some(Dialog::StillOpen));
            let run = execution(m.paste_instead());
            assert_eq!(run.option, WriteOption::Skip);
        }
    }
}

#[test]
fn kept_patch_and_unverified_option_have_different_toast_and_launch_policies() {
    let kept = manager("23-patch-kept");
    let g = kept.installation.as_ref().unwrap();
    assert_eq!(g.welcome_action(), Some(Kind::Option));
    assert_eq!(kept.umm.toast(g, Page::Mods, false), Some(Kind::Option));
    assert_eq!(kept.umm.toast(g, Page::Install, false), None);
    assert_eq!(kept.launch_button(false).status, Status::Ready);
    let unknown = manager("24-unknown");
    assert_eq!(
        unknown
            .umm
            .toast(unknown.installation.as_ref().unwrap(), Page::Mods, false),
        None
    );
    assert_eq!(unknown.launch_button(false).status, Status::NoOption);
}

#[test]
fn launch_checks_before_one_resend_and_before_reporting_timeout() {
    let mut m = manager("22-installed");
    m.launch.start(m.path().map(str::to_owned), Some(false), 0);
    assert_eq!(m.press_launch(false), None);
    m.launch.steam_seen(2000);
    assert_eq!(m.launch.timer(11999), None);
    let effect = m.launch.timer(12000).unwrap();
    assert_eq!(effect, launch::Effect::CheckBeforeResend);
    assert!(matches!(
        m.launch.checked(0, effect, Some(false)),
        Some(launch::Effect::Run(_))
    ));
    assert_eq!(m.launch.timer(16000), None);
    let effect = m.launch.timer(60000).unwrap();
    assert_eq!(effect, launch::Effect::FinalCheck);
    assert!(m.launch.checked(0, effect, Some(true)).is_none());
    assert!(!m.launch.failed && m.launch.launching.is_none());
}
