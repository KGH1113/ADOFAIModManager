use amm_domain::{
    Page,
    Platform::*,
    engine,
    installation::{
        failure::{Action as Fix, FileState},
        launch::{self, Status},
        overview::RowAction,
        umm::*,
        *,
    },
    onboarding,
};
use serde_json::{Value, json};
fn game(method: &str, old: bool, state: &str) -> Installation {
    let mut v = json!({"ok":true,"detected":true,"ummUpdateAvailable":old,"bundledVersion":"0.34.2.0","status":{"managerInstalled":true,"injectionMethod":method,"appPath":"/game","gameRoot":"/folder","managerVersion":"0.32.5.0"}});
    if !state.is_empty() {
        v["launch"] = json!({"required":true,"steamFound":true,"steamRunning":true,"state":state,"option":"\"/Preview/run.sh\" %command%"})
    }
    engine::parse(v).unwrap().into()
}
fn manager(g: Installation) -> Manager {
    Manager {
        game: Some(g),
        ..Default::default()
    }
}
fn steam() -> Manager {
    manager(game("doorstop", false, "missing"))
}
fn ambiguous(old: bool) -> Manager {
    let mut g = game("doorstop", old, "unknown");
    let l = g.launch.as_mut().unwrap();
    l.account_ambiguous = true;
    l.reason = Some("steam_account_ambiguous".into());
    manager(g)
}
fn outdated() -> Manager {
    manager(game("assembly", true, ""))
}
fn failed(code: &str) -> Box<Failure> {
    Box::new(Failure::engine(&engine::parse(json!({"ok":false,"detected":true,"errorCode":code,"errorPath":"/game/0Harmony.dll","rolledBack":true})).unwrap(),123))
}
fn ask_quit(m: &mut Manager, k: Kind, after: bool) {
    assert_eq!(
        m.start_umm(Source::Page, k, after),
        Some(Effect::CheckSteam)
    );
    assert!(m.start_umm(Source::Page, k, after).is_none());
    assert!(matches!(m.steam_checked(Some(true)), Some(Effect::Load(_))));
    m.umm_loaded(None);
    assert_eq!(m.update.dialog, Some(Dialog::Quit));
    assert!(!m.operations.busy());
    assert_eq!(m.quit_steam(), Some(Effect::QuitSteam("/game".into())));
    m.quit_sent(0);
    assert!(m.operations.busy());
}
fn execute(e: Option<Effect>) -> Value {
    let Some(Effect::Execute {
        request,
        elevated: false,
    }) = e
    else {
        panic!("{e:?}")
    };
    request
}
fn run_steam(m: &mut Manager, k: Kind, after: bool) -> Value {
    ask_quit(m, k, after);
    execute(m.quit_poll(Some(false), 1_000))
}
fn finish_steam(m: &mut Manager) {
    assert_eq!(
        m.umm_result(Ok(game("doorstop", false, "set"))),
        Some(Effect::OpenSteam("/game".into()))
    );
    assert!(m.operations.busy());
    m.steam_open_sent(2000);
    assert!(!m.operations.busy());
    assert_eq!(m.update.phase, Phase::Done)
}
#[test]
fn shows_a_doorstop_deployment_as_installed_without_a_double_injection_warning() {
    let g = game("doorstop", false, "");
    assert_eq!(g.summary_key(), "install.installedWith.doorstop");
    assert!(g.warning_key(&UmmUpdate::default()).is_none());
}
#[test]
fn warns_when_an_assembly_patch_and_doorstop_are_both_active() {
    let g = game("both", false, "");
    assert_eq!(g.summary_key(), "install.installedWith.both");
    assert_eq!(
        g.warning_key(&UmmUpdate::default()),
        Some("install.bothMethods")
    );
}
#[test]
fn keeps_a_manager_without_an_injection_method_not_installed() {
    let g = game("none", false, "");
    assert_eq!(g.summary_key(), "install.notInstalled");
    assert!(g.warning_key(&UmmUpdate::default()).is_none());
}
#[test]
fn asks_for_the_update_when_the_installed_umm_is_older_than_the_bundled_one() {
    let g = game("assembly", true, "");
    assert_eq!(
        g.overview(&UmmUpdate::default(), Windows),
        ("umm.update.outdatedTitle", "launch.outdated.windows")
    );
    assert_eq!(g.summary_key(), "install.installedWith.assembly");
    assert_eq!(g.update_description(), "0.32.5 → 0.34.2");
}
#[test]
fn shows_steams_launch_option_before_a_macos_update_and_says_steam_will_quit() {
    let g = game("assembly", true, "missing");
    assert_eq!(
        g.launch_row(Phase::Idle).unwrap().text,
        "launch.row.pendingSteam"
    );
    assert_eq!(
        g.overview(&UmmUpdate::default(), Macos).1,
        "launch.outdated.steam"
    );
}
#[test]
fn asks_only_for_the_launch_option_while_the_old_patch_is_kept_on_purpose() {
    let mut g = game("assembly", true, "missing");
    g.assembly_patch_kept = true;
    assert_eq!(
        g.launch_row(Phase::Idle).unwrap().action,
        Some(RowAction::Add)
    );
    assert_eq!(
        g.overview(&UmmUpdate::default(), Macos).0,
        "launch.kept.title"
    );
}
#[test]
fn puts_the_file_check_and_the_launch_reminder_in_the_card_instead_of_extra_boxes() {
    let mut m = outdated();
    m.start_umm(Source::Page, Kind::Update, false);
    let mut g = game("none", false, "set");
    g.doorstop_installed = true;
    g.installed = true;
    g.game_files_restored = false;
    m.umm_result(Ok(g));
    let g = m.game.unwrap();
    assert_eq!(g.overview(&m.update, Linux).1, "launch.done.subtitle.linux");
    assert_eq!(g.warning_key(&m.update), Some("launch.restore.body"));
}
#[test]
fn offers_the_umm_update_in_a_toast_and_updates_from_it() {
    let mut m = outdated();
    assert_eq!(
        m.update.toast(m.game.as_ref().unwrap(), Page::Mods, false),
        Some(Kind::Update)
    );
    assert_eq!(
        execute(m.start_umm(Source::Toast, Kind::Update, false))["action"],
        "install"
    );
    m.umm_result(Ok(game("doorstop", false, "")));
    assert_eq!(m.update.phase, Phase::Done);
    assert!(m.operations.notice.is_none());
}
#[test]
fn hides_the_toast_on_the_install_tab_where_the_card_asks_for_the_update() {
    let m = outdated();
    let g = m.game.as_ref().unwrap();
    assert!(m.update.toast(g, Page::Install, false).is_none());
    assert_eq!(g.overview(&m.update, Windows).0, "umm.update.outdatedTitle");
}
#[test]
fn quits_steam_before_writing_the_launch_option_on_macos_and_starts_it_again() {
    let mut m = manager(game("assembly", true, "missing"));
    let request = run_steam(&mut m, Kind::Update, false);
    assert_eq!(request["launchOption"], json!({"accountId":null}));
    assert_eq!(request["action"], "install");
    assert_eq!(m.update.step, Some(Step::Install));
    finish_steam(&mut m);
    assert_eq!(
        m.game.unwrap().overview(&m.update, Macos).0,
        "launch.done.title"
    );
}
#[test]
fn uses_the_picked_steam_account_when_refreshing_an_auto_detected_game() {
    let mut m = ambiguous(true);
    m.start_umm(Source::Page, Kind::Update, false);
    assert_eq!(m.update.dialog, Some(Dialog::Account));
    assert_eq!(
        m.pick_account("2".into()),
        Some(Effect::Load(
            json!({"action":"status","gamePath":"/game","accountId":"2"})
        ))
    );
    assert_eq!(
        m.umm_loaded(Some(game("assembly", true, "missing"))),
        Some(Effect::CheckSteam)
    );
    let request = execute(m.steam_checked(Some(false)));
    assert_eq!(request["accountId"], "2");
    assert_eq!(request["launchOption"], json!({"accountId":"2"}));
    assert_eq!(m.load(None), json!({"gamePath":null,"action":"status"}));
    let a = m.update.account.as_ref().unwrap();
    let mut g = game("doorstop", false, "set");
    assert_eq!(
        a.reload_after_detection(None, &g),
        Some(m.load(Some("/game")))
    );
    g.launch.as_mut().unwrap().selected_account = Some("2".into());
    assert!(a.reload_after_detection(None, &g).is_none());
    g.game_path = Some("/other".into());
    assert!(a.reload_after_detection(None, &g).is_none());
}
#[test]
fn offers_only_the_launch_option_when_the_old_patch_was_kept_on_purpose() {
    let mut g = game("assembly", true, "missing");
    g.assembly_patch_kept = true;
    let mut m = manager(g.clone());
    assert_eq!(m.update.toast(&g, Page::Mods, false), Some(Kind::Option));
    assert_eq!(m.launch_button(false).status, Status::Ready);
    m.start_umm(Source::Toast, Kind::Option, false);
    assert_eq!(
        execute(m.steam_checked(Some(false))),
        json!({"action":"setlaunchoption","gamePath":"/game"})
    );
    m.umm_result(Ok(game("doorstop", false, "set")));
    assert_eq!(m.update.completed, Some(Kind::Option));
}
#[test]
fn launches_the_game_through_steam_from_the_sidebar() {
    let mut m = manager(game("doorstop", false, "set"));
    assert!(m.launch_button(false).visible);
    assert_eq!(m.press_launch(false), Some(launch::Effect::CheckSteam));
    assert_eq!(
        m.launch.start(Some("/game".into()), Some(true), 0),
        launch::Effect::Run(Some("/game".into()))
    );
    assert_eq!(m.launch_button(false).status, Status::Starting);
    m.set_running(true);
    assert_eq!(m.launch_button(false).status, Status::Running);
}
#[test]
fn warns_before_launching_without_steams_launch_option_and_can_add_it_first() {
    let mut m = steam();
    assert_eq!(m.launch_button(false).status, Status::NoOption);
    assert_eq!(m.press_launch(false), None);
    assert!(m.launch.no_option_open);
    m.launch.no_option_open = false;
    m.start_umm(Source::Page, Kind::Option, true);
    execute(m.steam_checked(Some(false)));
    assert!(matches!(
        m.umm_result(Ok(game("doorstop", false, "set"))),
        Some(Effect::LaunchGame { .. })
    ));
}
#[test]
fn leaves_an_unverified_steam_launch_option_distinct_from_a_missing_option() {
    let m = ambiguous(false);
    let g = m.game.unwrap();
    assert_eq!(g.overview(&m.update, Macos).0, "launch.unknown.title");
    assert_eq!(
        g.launch_row(Phase::Idle).unwrap().action,
        Some(RowAction::Account)
    );
    assert!(m.update.toast(&g, Page::Mods, false).is_none());
}
#[test]
fn asks_before_launching_while_the_launch_option_is_unverified() {
    let mut m = ambiguous(false);
    assert!(m.launch_button(false).unverified);
    assert!(m.press_launch(false).is_none());
    assert!(m.launch.no_option_open);
}
#[test]
fn leaves_the_account_to_the_update_while_umm_is_outdated() {
    let m = ambiguous(true);
    assert_eq!(
        m.game.unwrap().launch_row(Phase::Idle).unwrap().action,
        None
    );
}
#[test]
fn keeps_steam_open_when_the_selected_account_already_has_the_launch_option() {
    let mut m = ambiguous(false);
    m.start_umm(Source::Page, Kind::Option, false);
    m.pick_account("2".into());
    assert!(m.umm_loaded(Some(game("doorstop", false, "set"))).is_none());
    assert_eq!(m.account_for(Some("/game")), Some("2"));
    assert!(m.update.dialog.is_none() && !m.operations.busy());
}
#[test]
fn adds_the_launch_option_and_handles_s_after_quitting_steam() {
    for scenario in ["success", "write failure", "link failure"] {
        let mut m = steam();
        assert_eq!(
            run_steam(&mut m, Kind::Option, true)["action"],
            "setlaunchoption"
        );
        let effect = if scenario == "write failure" {
            m.umm_result(Err(failed("access_denied")))
        } else {
            assert_eq!(
                m.umm_result(Ok(game("doorstop", false, "set"))),
                Some(Effect::LaunchGame {
                    path: "/game".into(),
                    steam_was_running: Some(false)
                })
            );
            m.launch_sent(scenario == "success")
        };
        if scenario == "success" {
            assert!(effect.is_none())
        } else {
            assert_eq!(effect, Some(Effect::OpenSteam("/game".into())));
            m.steam_open_sent(2000);
        }
        assert!(!m.operations.busy());
        assert_eq!(m.launch.failed, scenario == "link failure");
    }
}
#[test]
fn shows_manual_instructions_without_launching_when_another_loader_owns_the_option() {
    let mut g = game("doorstop", false, "missing");
    g.launch.as_mut().unwrap().reason = Some("steam_option_conflict".into());
    let mut m = manager(g.clone());
    execute(m.start_umm(Source::Page, Kind::Option, true));
    assert!(m.umm_result(Ok(g)).is_none());
    assert_eq!(m.update.dialog, Some(Dialog::Manual));
    assert_eq!(
        m.update.manual_reason.as_deref(),
        Some("steam_option_conflict")
    );
    assert_eq!(m.update.phase, Phase::Idle);
}
#[test]
fn reopens_steam_if_it_quits_after_canceling_the_install() {
    let mut m = steam();
    ask_quit(&mut m, Kind::Install, false);
    m.update.cancel_quit();
    assert!(m.operations.busy());
    assert_eq!(
        m.quit_poll(Some(false), 2000),
        Some(Effect::OpenSteam("/game".into()))
    );
    m.steam_open_sent(2100);
    assert!(!m.operations.busy());
    assert_eq!(m.update.phase, Phase::Idle);
}
#[test]
fn keeps_the_update_off_while_adofai_runs_and_turns_it_on_once_the_game_quits() {
    let mut m = outdated();
    m.set_running(true);
    assert!(!m.can_change(false));
    m.set_running(false);
    assert!(m.can_change(false) && !m.operations.busy());
}
#[test]
fn asks_to_close_adofai_when_the_update_finds_it_running_without_retrying_on_its_own() {
    let mut m = outdated();
    execute(m.start_umm(Source::Toast, Kind::Update, false));
    m.umm_result(Err(failed("game_running")));
    assert_eq!(m.update.phase, Phase::Idle);
    assert!(m.update.failure.is_none() && !m.can_change(false));
    m.set_running(false);
    assert!(!m.operations.busy());
    execute(m.start_umm(Source::Toast, Kind::Update, false));
    m.umm_result(Ok(game("doorstop", false, "")));
    assert_eq!(m.update.phase, Phase::Done);
}
#[test]
fn follows_adofai_starting_and_quitting_without_a_refresh() {
    let mut m = manager(game("none", false, ""));
    assert_eq!(m.poll(false).game_running_ms, Some(2000));
    assert!(m.set_running(true));
    assert!(!m.set_running(true));
    assert!(!m.can_change(false));
    assert!(!m.changes.reload_status);
    assert!(m.set_running(false));
    assert!(m.take_changes().reload_status && m.can_change(false));
}
#[test]
fn explains_a_failed_update_with_steps_its_state_and_the_error_details() {
    let mut m = outdated();
    m.start_umm(Source::Toast, Kind::Update, false);
    m.umm_result(Err(failed("access_denied")));
    assert!(!m.update.details_open);
    let f = m.update.failure.as_ref().unwrap();
    assert_eq!(f.state, FileState::Restored);
    assert_eq!(f.path.as_deref(), Some("/game/0Harmony.dll"));
    assert_eq!(f.guide(Macos).steps, 2);
    assert_eq!(
        m.game.as_ref().unwrap().update_description(),
        "0.32.5 → 0.34.2"
    );
    m.update.close_details();
    assert_eq!(m.update.phase, Phase::Failed);
    execute(m.retry_umm());
    m.umm_result(Ok(game("doorstop", false, "")));
    assert!(m.update.failure.is_none());
}
#[test]
fn opens_the_guide_right_away_when_the_install_page_update_fails() {
    let mut m = outdated();
    m.start_umm(Source::Page, Kind::Update, false);
    m.umm_result(Err(failed("app_management")));
    assert!(m.update.details_open);
    assert_eq!(
        m.update.failure.as_ref().unwrap().guide(Macos).actions,
        [Fix::ManageApp]
    );
    m.update.close_details();
    assert_eq!(m.update.phase, Phase::Idle);
    assert!(m.update.failure.is_none());
}
#[test]
fn guides_a_failed_windows_install_and_retries_it_as_administrator() {
    let mut m = manager(game("none", false, ""));
    m.start_umm(Source::Page, Kind::Install, false);
    m.umm_result(Err(failed("access_denied")));
    assert_eq!(
        m.update.failure.as_ref().unwrap().guide(Windows).actions,
        [Fix::Retry, Fix::Elevated]
    );
    assert!(matches!(
        m.retry_elevated(),
        Some(Effect::Execute { elevated: true, .. })
    ));
    m.umm_result(Ok(game("doorstop", false, "")));
    assert_eq!(
        m.game.unwrap().overview(&m.update, Windows).0,
        "manager.connected.title"
    );
}
#[test]
fn tells_a_returning_player_with_an_old_umm_to_update_before_getting_started() {
    let mut m = outdated();
    assert_eq!(
        onboarding::State::default()
            .transition(onboarding::Event::Returning, false, true)
            .step,
        onboarding::Step::Ready
    );
    assert_eq!(
        m.game.as_ref().unwrap().welcome_action(),
        Some(Kind::Update)
    );
    m.start_umm(Source::Page, Kind::Update, false);
    m.umm_result(Ok(game("doorstop", false, "")));
    assert!(m.game.unwrap().can_continue(false));
}
#[test]
fn offers_the_umm_update_on_the_welcome_installation_step_instead_of_the_toast() {
    let mut m = outdated();
    let g = m.game.as_ref().unwrap();
    assert_eq!(g.welcome_action(), Some(Kind::Update));
    assert!(m.update.toast(g, Page::Mods, true).is_none());
    execute(m.start_umm(Source::Page, Kind::Update, false));
    m.umm_result(Ok(game("doorstop", false, "")));
    assert_eq!(m.game.unwrap().welcome_action(), None);
}
#[test]
fn installs_umm_from_welcome_on_macos_by_quitting_steam_and_writing_the_launch_option() {
    let mut m = manager(game("none", false, "missing"));
    assert_eq!(
        run_steam(&mut m, Kind::Install, false)["launchOption"],
        json!({"accountId":null})
    );
    finish_steam(&mut m);
    assert!(m.game.unwrap().can_continue(false));
}
#[test]
fn goes_on_from_welcome_once_the_person_has_seen_how_to_paste_the_launch_option() {
    let mut g = game("none", false, "missing");
    g.launch.as_mut().unwrap().reason = Some("steam_config_unreadable".into());
    let mut m = manager(g);
    execute(m.start_umm(Source::Page, Kind::Install, false));
    let mut g = game("doorstop", false, "missing");
    g.launch_result = Some(LaunchResult {
        outcome: Outcome::Manual,
        reason: Some("steam_config_unreadable".into()),
    });
    m.umm_result(Ok(g));
    assert_eq!(m.update.dialog, Some(Dialog::Manual));
    assert!(m.update.close_dialog(true));
    assert!(m.game.unwrap().can_continue(true));
}
#[test]
fn keeps_welcome_on_the_install_step_while_the_launch_option_is_missing() {
    let g = steam().game.unwrap();
    assert_eq!(g.welcome_action(), Some(Kind::Option));
    assert!(!g.can_continue(false));
}
#[test]
fn detects_a_completed_alpha_update_automatically_while_the_guide_stays_open() {
    let mut m = steam();
    let p = m.poll(true);
    assert!(p.check_on_entry && p.alpha_on_focus);
    assert_eq!(p.alpha_ms, Some(3000));
    m.operations.begin("operation.busy");
    assert_eq!(m.poll(true).alpha_ms, None);
    m.operations.finish(None);
    m.game.as_mut().unwrap().alpha_installed = true;
    assert_eq!(
        onboarding::State {
            step: onboarding::Step::Alpha,
            ..Default::default()
        }
        .transition(
            onboarding::Event::Next,
            m.game.unwrap().alpha_installed,
            true
        )
        .step,
        onboarding::Step::Installation
    );
}
#[test]
fn timeouts_keep_the_restart_promise_after_retry() {
    let mut m = steam();
    ask_quit(&mut m, Kind::Install, false);
    assert!(m.quit_poll(None, 29_999).is_none());
    assert!(m.operations.busy());
    m.quit_poll(None, 30_000);
    assert_eq!(m.update.dialog, Some(Dialog::StillOpen));
    assert!(!m.operations.busy());
    assert_eq!(m.retry_umm(), Some(Effect::CheckSteam));
    execute(m.steam_checked(Some(false)));
    finish_steam(&mut m);
    assert!(!m.update.steam_returned(Some(false), 31_999));
    assert!(m.update.steam_returned(Some(false), 32_000) && m.update.steam_not_back);
}
#[test]
fn resends_once_after_steam_settles_and_checks_before_timeout() {
    use launch::Effect::*;
    let mut m = steam();
    let l = &mut m.launch;
    let sent = l.start(Some("/game".into()), Some(false), 1);
    assert_eq!(l.timer(2001), Some(CheckSteam));
    l.steam_seen(2001);
    assert!(l.timer(12000).is_none());
    assert_eq!(l.timer(12001), Some(CheckBeforeResend));
    assert!(l.checked(0, CheckBeforeResend, Some(false)).is_none());
    assert_eq!(l.checked(1, CheckBeforeResend, Some(false)), Some(sent));
    assert!(l.timer(13000).is_none());
    assert_eq!(l.timer(60001), Some(FinalCheck));
    l.checked(1, FinalCheck, None);
    assert!(l.failed);
    m.set_running(true);
    assert!(!m.launch.failed);
}
#[test]
fn steam_depot_preparation_prevents_duplicate_launches_and_extends_the_wait() {
    use launch::{Effect, Status, SteamStage};
    let mut m = steam();
    m.launch.start(Some("/game".into()), Some(false), 100);
    m.launch.steam_seen(2_100);
    m.launch.steam_stage(Some(SteamStage::Preparing), 2_100);
    assert!(m.launch.timer(12_100).is_none());
    m.launch.steam_stage(Some(SteamStage::Downloading), 60_100);
    assert_eq!(m.launch_button(false).status, Status::Busy);
    assert!(m.launch.timer(60_100).is_none());
    m.launch.steam_stage(None, 62_100);
    assert_eq!(m.launch_button(false).status, Status::Starting);
    assert!(m.launch.timer(66_100).is_none());
    assert_eq!(m.launch.timer(70_100), Some(Effect::FinalCheck));
    m.launch.started();
    assert!(!m.launch.failed);
    assert!(m.launch.timer(70_100).is_none());
}
#[test]
fn waiting_for_a_steam_prompt_pauses_the_budget_without_resending() {
    use launch::{Effect, SteamStage};
    let mut l = launch::GameLaunch::default();
    l.start(None, Some(false), 100);
    l.steam_seen(10_100);
    l.steam_stage(Some(SteamStage::WaitingForUser), 17_100);
    assert!(l.waiting_for_user());
    assert_eq!(l.timer(60_100), None);
    l.steam_stage(Some(SteamStage::WaitingForUser), 300_100);
    assert_eq!(l.timer(917_100), None);
    l.steam_stage(None, 917_100);
    assert!(!l.waiting_for_user());
    assert_eq!(l.timer(960_099), None);
    assert_eq!(l.timer(960_100), Some(Effect::FinalCheck));
    l.checked(100, Effect::FinalCheck, Some(true));
    assert!(!l.failed && l.launching.is_none());
}

#[test]
fn a_stuck_steam_stage_is_bounded_and_does_not_extend_the_next_attempt() {
    use launch::{Effect, SteamStage};
    let mut l = launch::GameLaunch::default();
    l.start(None, Some(true), 10);
    l.steam_stage(Some(SteamStage::Downloading), 300_009);
    assert!(l.timer(300_009).is_none());
    assert_eq!(l.timer(300_010), Some(Effect::FinalCheck));
    l.checked(10, Effect::FinalCheck, Some(false));
    assert!(l.failed);
    l.start(None, Some(true), 400_000);
    assert_eq!(l.timer(460_000), Some(Effect::FinalCheck));
}
#[test]
fn errors_and_cancellation_release_the_lock_and_path_selection_is_validated() {
    let mut m = Manager::default();
    assert!(m.begin(Operation::Execute(Action::Install)).is_none());
    assert_eq!(m.operations.error_key(), Some("error.choose_game"));
    m.begin(Operation::Choose);
    assert!(!m.operations.begin("operation.busy"));
    m.operations.finish(Some("cancelled".into()));
    assert!(m.operations.error.is_none());
    m.begin(Operation::Choose);
    let mut g = game("doorstop", false, "set");
    g.detected = false;
    m.choose_result(Some(g));
    assert_eq!(m.operations.error_key(), Some("error.invalid_game"));
    m.begin(Operation::Choose);
    m.choose_result(Some(game("doorstop", false, "set")));
    assert_eq!(m.path(), Some("/game"));
    m.begin(Operation::Execute(Action::Repair));
    m.mutation_result(game("doorstop", false, ""), true);
    assert!(m.game.unwrap().launch.is_some() && m.changes.reload_logs);
}

#[test]
fn timeout_or_unreadable_steam_is_conservative_and_paste_can_skip_writing() {
    let mut m = steam();
    m.start_umm(Source::Page, Kind::Install, false);
    assert!(matches!(m.steam_checked(None), Some(Effect::Load(_))));
    m.umm_loaded(None);
    assert_eq!(m.update.dialog, Some(Dialog::Quit));
    assert_eq!(execute(m.paste_instead())["launchOption"], false);
    let mut g = game("doorstop", false, "missing");
    g.launch_result = Some(LaunchResult {
        outcome: Outcome::Skipped,
        reason: None,
    });
    assert!(m.umm_result(Ok(g)).is_none());
    assert_eq!(m.update.phase, Phase::Done);
    assert_eq!(m.update.manual_reason.as_deref(), Some("skipped"));
    assert!(m.operations.notice.is_none());
    let mut m = steam();
    ask_quit(&mut m, Kind::Option, false);
    assert!(m.waiting_for_quit());
    m.update.cancel_quit();
    assert!(m.waiting_for_quit());
    m.quit_poll(None, 30_000);
    assert!(!m.waiting_for_quit() && !m.operations.busy());
    assert!(m.update.dialog.is_none());
}
#[test]
fn saved_account_is_paired_with_one_game_and_malformed_storage_is_ignored() {
    for value in [
        json!(null),
        json!({"id":2,"path":"x"}),
        json!(["2", "x"]),
        json!({"id":"2"}),
    ] {
        assert_eq!(Account::saved(value), None);
    }
    let a = Account::saved(json!({"id":"2","path":"x"})).unwrap();
    assert_eq!(a.for_path(Some("x")), Some("2"));
    assert_eq!(a.for_path(Some("y")), None);
}
