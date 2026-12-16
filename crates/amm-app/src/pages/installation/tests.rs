use super::{
    dialogs::avatar,
    flow::{can_elevate, decode},
    preview::mock_snapshot,
};
use amm_domain::{
    Page, Platform,
    installation::{
        Action, Code, Command, Failure, Installation, Manager, Operation, WriteOption,
        failure::FileState,
        launch::{self, Status},
        overview::RowAction,
        umm::{Dialog, Effect, Kind, Phase, Source},
    },
};
use amm_effects::engine::{Action as EngineAction, EngineRequest};
use serde_json::json;

fn game(scene: &str) -> Installation {
    decode("status", Ok(mock_snapshot(scene))).unwrap().1
}
fn manager(scene: &str) -> Manager {
    Manager {
        game: Some(game(scene)),
        ..Default::default()
    }
}
fn execution(effect: Option<Effect>) -> (EngineRequest, bool) {
    let Some(Effect::Execute { request, elevated }) = effect else {
        panic!("Expected Execute, got {effect:?}")
    };
    (serde_json::from_value(request).unwrap(), elevated)
}
#[test]
fn overview_and_row_notices_share_the_same_snapshot() {
    let mut m = manager("22-installed");
    let installed = m.game.as_ref().unwrap();
    assert!(installed.doorstop_installed && installed.installed);
    assert_eq!(installed.summary_key(), "install.installedWith.doorstop");
    assert_eq!(installed.warning_key(&m.update), None);
    assert_eq!(
        game("22-both").warning_key(&m.update),
        Some("install.bothMethods")
    );
    assert_eq!(game("22-config").warning_key(&m.update), Some("Config.xml"));
    let blank = game("20-no-game");
    assert!(!blank.detected && !blank.installed);
    let mut no_loader = mock_snapshot("22-installed");
    no_loader["status"]["doorstopInstalled"] = json!(false);
    assert!(!decode("status", Ok(no_loader)).unwrap().1.installed);
    let old = game("23-update");
    assert_eq!(
        old.launch_row(Phase::Idle).unwrap().text,
        "launch.row.pendingSteam"
    );
    assert_eq!(old.welcome_action(), Some(Kind::Update));
    assert_eq!(old.update_description(), "0.32.5 → 0.34.2");
    m.update.completed = Some(Kind::Install);
    m.update.restore_inexact = true;
    assert_eq!(
        game("22-both").warning_key(&m.update),
        Some("launch.restore.body")
    );
    assert_eq!(
        game("23-linux-proton")
            .overview(&m.update, Platform::Linux)
            .1,
        "launch.done.subtitle.proton"
    );
}

#[test]
fn steam_picker_png_jpeg_and_initial_fallback_are_local_only() {
    let g = game("26-accounts");
    let accounts = g.launch.unwrap().accounts;
    assert_eq!(accounts[0].name(), "Planet");
    let image = avatar(accounts[0].avatar.as_deref().unwrap()).unwrap();
    assert_eq!(image.format, gpui::ImageFormat::Png);
    assert!(accounts[1].avatar.is_none());
    assert_eq!(
        avatar("data:image/jpeg;base64,/9j/2Q==").unwrap().format,
        gpui::ImageFormat::Jpeg
    );
    for invalid in [
        "https://example.org/a.png",
        "data:image/svg+xml;base64,AAAA",
        "data:image/jpeg;base64,iVBORw==",
        "data:image/png;base64,!",
    ] {
        assert!(avatar(invalid).is_none());
    }
}

#[test]
fn account_lookup_and_option_use_the_picked_game_and_do_not_quit_if_already_set() {
    let mut m = manager("24-unknown");
    assert_eq!(
        m.game
            .as_ref()
            .unwrap()
            .launch_row(Phase::Idle)
            .unwrap()
            .action,
        Some(RowAction::Account)
    );
    assert!(m.launch_button(false).unverified);
    assert_eq!(m.start_umm(Source::Page, Kind::Option, true), None);
    assert_eq!(m.update.dialog, Some(Dialog::Account));
    let Some(Effect::Load(value)) = m.pick_account("2".into()) else {
        panic!()
    };
    let req: EngineRequest = serde_json::from_value(value).unwrap();
    assert!(matches!(req.action, EngineAction::Status));
    assert_eq!(req.account_id.as_deref(), Some("2"));
    assert_eq!(req.game_path.as_deref(), m.path());
    assert_eq!(m.account_for(Some("/another-game")), None);
    assert!(matches!(
        m.umm_loaded(Some(game("22-installed"))),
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
    assert!(matches!(m.steam_checked(None), Some(Effect::Load(_))));
    m.umm_loaded(None);
    assert_eq!(m.update.dialog, Some(Dialog::Quit));
    assert!(matches!(m.quit_steam(), Some(Effect::QuitSteam(_))));
    m.quit_sent(0);
    assert!(m.operations.busy());
    assert!(m.begin(Operation::Execute(Action::Remove)).is_none());
    assert!(m.quit_poll(None, 1_000).is_none());
    let (request, elevated) = execution(m.quit_poll(Some(false), 2_000));
    assert!(!elevated);
    assert!(matches!(request.action, EngineAction::Setlaunchoption));
    assert_eq!(request.game_path.as_deref(), m.path());
    assert!(matches!(
        m.umm_result(Ok(game("22-installed"))),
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
            m.update.cancel_quit();
            assert!(matches!(
                m.quit_poll(Some(false), 2_000),
                Some(Effect::OpenSteam(_))
            ));
            m.steam_open_sent(2_000);
            assert!(!m.operations.busy());
        } else {
            assert_eq!(m.quit_poll(None, 30_000), None);
            assert_eq!(m.update.dialog, Some(Dialog::StillOpen));
            let (request, _) = execution(m.paste_instead());
            assert_eq!(request.launch_option, Some(json!(false)));
        }
    }
}
#[test]
fn bridge_request_contract_for_install_repair_update_remove_restore_and_admin_retry() {
    for action in [
        Action::Install,
        Action::Repair,
        Action::Update,
        Action::Remove,
        Action::Restore,
    ] {
        let req: EngineRequest =
            serde_json::from_value(action.request("/fixture", Some("1"), WriteOption::Auto))
                .unwrap();
        assert_eq!(req.force_payload, action == Action::Repair);
        assert_eq!(req.account_id.as_deref(), Some("1"));
        assert!(req.download_token.is_none() && req.launch_option.is_none());
        assert!(match action {
            Action::Remove => matches!(req.action, EngineAction::Remove),
            Action::Restore => matches!(req.action, EngineAction::Restore),
            _ => matches!(req.action, EngineAction::Install),
        });
    }
    let mut m = manager("21-windows");
    let (_, admin) = execution(m.start_umm(Source::Page, Kind::Install, false));
    assert!(!admin);
    let f = decode(
        "install",
        Ok(
            json!({"ok":false,"detected":true,"errorCode":"access_denied","rolledBack":false,
        "errorPath":"/fixture/0Harmony.dll","errorDetail":"Denied"}),
        ),
    )
    .unwrap_err();
    assert_eq!(f.state, FileState::Partial);
    assert_eq!(f.path.as_deref(), Some("/fixture/0Harmony.dll"));
    assert_eq!(f.detail.as_deref(), Some("Denied"));
    assert!(can_elevate(Platform::Windows, Kind::Install, Some(&f)));
    assert!(!can_elevate(Platform::Windows, Kind::Option, Some(&f)));
    assert!(!can_elevate(Platform::Linux, Kind::Install, Some(&f)));
    assert!(!can_elevate(Platform::Macos, Kind::Repair, Some(&f)));
    m.umm_result(Err(f));
    assert!(m.update.details_open);
    let (req, admin) = execution(m.retry_elevated());
    assert!(admin && matches!(req.action, EngineAction::Install) && req.download_token.is_none());
    assert!(m.retry_elevated().is_none());
    assert!(matches!(
        manager("22-installed").begin(Operation::Execute(Action::Remove)),
        Some(Command::Engine(_))
    ));
}
#[test]
fn transport_failures_and_a_running_game_take_distinct_paths() {
    for (raw, code) in [
        ("engine_missing: app", Code::AppFilesMissing),
        ("engine_timeout: test", Code::EngineTimeout),
        ("elevation_cancelled: test", Code::ElevationCancelled),
    ] {
        let f = decode("install", Err(raw.into())).unwrap_err();
        assert_eq!(f.code, code);
        assert_eq!(
            can_elevate(Platform::Windows, Kind::Repair, Some(&f)),
            code == Code::ElevationCancelled
        );
    }
    let mut m = manager("23-update-windows");
    m.start_umm(Source::Toast, Kind::Update, false);
    m.umm_result(Err(Box::new(Failure::desktop("game_running", 0))));
    assert_eq!(m.update.phase, Phase::Idle);
    assert!(!m.update.details_open && !m.can_change(false));
    m.set_running(false);
    assert!(m.take_changes().reload_status);
    assert!(!m.operations.busy());
}
#[test]
fn kept_patch_and_unverified_option_have_different_toast_and_launch_policies() {
    let kept = manager("23-patch-kept");
    let g = kept.game.as_ref().unwrap();
    assert_eq!(g.welcome_action(), Some(Kind::Option));
    assert_eq!(kept.update.toast(g, Page::Mods, false), Some(Kind::Option));
    assert_eq!(kept.update.toast(g, Page::Install, false), None);
    assert_eq!(kept.launch_button(false).status, Status::Ready);
    let unknown = manager("24-unknown");
    assert_eq!(
        unknown
            .update
            .toast(unknown.game.as_ref().unwrap(), Page::Mods, false),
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
