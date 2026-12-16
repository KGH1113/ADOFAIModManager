use super::{
    Event, Installation, Mod, Platform, Route, Step, batch, first_run, install, model, present,
};
use amm_domain::installation::{
    Manager,
    umm::{Kind, Step as InstallStep, UmmUpdate},
};
use amm_effects::settings::Settings;
use model::recommendations::{Effect, Flow};
use serde_json::json;

fn game(keys: &[Mod]) -> Installation {
    let mods = keys.iter().map(|k| {
        let id=k.info().installed_id.to_lowercase();
        json!({"id":id,"name":id,"installed":true,"enabled":true,"version":"1","status":"installed","path":id})
    }).collect::<Vec<_>>();
    batch::parse_reply(
        "status",
        json!({"ok":true,"detected":true,"mods":mods,
            "status":{"managerInstalled":true,"doorstopInstalled":true,"appPath":"/fixture"},
            "launch":{"required":true,"state":"missing","steamFound":true}
        }),
    )
    .unwrap()
    .into()
}

#[test]
fn first_launch_is_once_even_if_closed_before_completion() {
    for (welcome_seen, completed) in [(false, false), (false, true), (true, false), (true, true)] {
        let prefs = Settings {
            welcome_seen,
            completed,
            ..Default::default()
        };
        assert_eq!(first_run(&prefs), !welcome_seen && !completed);
    }
}

#[test]
fn returning_and_deferred_routes_both_retain_the_update_and_go_back_to_their_origin() {
    let mut g = game(&[]);
    g.update_available = true;
    let mut state = model::State::default().transition(Event::Continue, false, false);
    for (event, origin) in [
        (Event::Returning, Step::Experience),
        (Event::Defer, Step::Installation),
    ] {
        state.step = origin;
        let ready = state.transition(event, false, false);
        assert_eq!(ready.step, Step::Ready);
        let (progress, count) = ready.progress(false, false);
        assert_eq!(progress, Some(count - 1));
        assert!(install::outdated(&g));
        assert_eq!(ready.transition(Event::Back, false, false).step, origin);
    }
    g.assembly_patch_kept = true;
    assert!(!install::outdated(&g));
}

#[test]
fn installation_uses_a_single_notice_and_requires_an_option_or_manual_acknowledgement() {
    let mut g = game(&[]);
    let mut u = UmmUpdate::default();
    let notice = |g: &Installation, u: &UmmUpdate| install::notice(g, u, Platform::Macos);
    assert_eq!(notice(&g, &u), "onboarding.launch.noMods");
    assert!(!g.can_continue(false));
    u.open_manual(None);
    assert!(u.close_dialog(true));
    assert!(g.can_continue(true));
    g.update_available = true;
    assert_eq!(notice(&g, &u), "onboarding.install.outdated");
    u.kind = Kind::Update;
    for (step, expected) in [
        (InstallStep::Quit, "quit"),
        (InstallStep::Install, "update"),
        (InstallStep::Relaunch, "relaunch"),
    ] {
        u.step = Some(step);
        assert_eq!(
            notice(&g, &u),
            format!("onboarding.install.progress.{expected}")
        );
    }
}

#[test]
fn alpha_and_jrp_status_refreshes_change_the_route_without_skipping_the_active_guide() {
    let state = model::State::default().transition(Event::New, false, false);
    assert_eq!(state.step, Step::Alpha);
    assert_eq!(state.progress(true, false).0, Some(2));
    let installed = state.transition(Event::Next, true, false);
    assert_eq!(installed.step, Step::Installation);
    assert_eq!(
        installed.transition(Event::Back, true, false).step,
        Step::Experience
    );
    let shortcut = installed.transition(Event::Next, true, false);
    assert_eq!(shortcut.step, Step::ModSettings);
    let route = shortcut.transition(Event::Next, true, false);
    assert_eq!(route.step, Step::Route);
    for (r, first, next) in [
        (Route::Jrp, Step::Jrp, Step::KeyBindings),
        (Route::Element, Step::Element, Step::ElementKeys),
        (Route::Skip, Step::TufIntro, Step::Tuf),
    ] {
        let selected = route.transition(Event::Choose(r), true, false);
        assert_eq!(selected.step, first);
        assert_eq!(
            selected
                .transition(Event::Next, true, present(&game(&[Mod::Jrp]), Mod::Jrp))
                .step,
            next
        );
        assert_eq!(
            selected.transition(Event::Back, true, false).step,
            Step::Route
        );
        if r == Route::Jrp {
            assert_eq!(
                selected.transition(Event::Next, true, false).step,
                Step::Chatter
            );
        }
    }
}

#[test]
fn navigation_and_install_actions_remain_independent_and_retry_only_pending_mods() {
    let mut flow = Flow::default();
    for k in Route::Jrp.mods() {
        let busy = flow.buttons(&game(&[]), *k, true);
        assert!(busy.install_disabled && busy.navigation_disabled);
        let ready = flow.buttons(&game(&[*k]), *k, false);
        assert!(ready.install_disabled && !ready.navigation_disabled);
        assert_eq!(ready.navigation_key, "onboarding.continue");
    }
    let mut manager = Manager {
        game: Some(game(&[Mod::Tuf])),
        ..Default::default()
    };
    assert!(matches!(
        flow.begin(&mut manager, &Mod::TUF, true),
        Some(Effect::Load(_))
    ));
    assert_eq!(flow.active.unwrap().key, Mod::TufLite);
    assert!(matches!(flow.fail("offline"), Effect::Cleanup(_)));
    assert_eq!(flow.cleaned(&mut manager), Effect::Finished(false));
    assert_eq!(flow.failed, Some(Mod::TufLite));
    assert!(flow.begin(&mut manager, &Mod::TUF, true).is_some());
    assert_eq!(flow.active.unwrap().key, Mod::TufLite);
    assert!(!Route::Element.more(true).contains(&Mod::Effects));
    assert!(Route::Skip.more(false).contains(&Mod::Effects));
}

#[test]
fn failures_preserve_details_and_reject_empty_key_responses() {
    let e=batch::parse_reply("installmod",json!({"ok":false,"detected":true,"errorCode":"access_denied","error":"Access denied","errorPath":"/fixture","errorDetail":"details","rolledBack":true})).unwrap_err();
    for field in ["access_denied", "/fixture", "details", "rolledBack=true"] {
        assert!(e.contains(field), "{e}");
    }
    for action in ["saveummshortcut", "jrpkeys", "inspectmod"] {
        assert!(batch::parse_reply(action, json!({"ok":true,"detected":true})).is_err());
    }
}
