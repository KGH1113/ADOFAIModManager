use Key::*;
use amm_domain::{
    catalog::{self, CatalogMod},
    engine::{self, Inspection, InstalledMod},
    installation::{Installation, Manager},
    onboarding::{
        Recommendation as Key, Route, Setup,
        keys::*,
        recommendations::{Effect, Flow},
    },
};
use serde_json::json;

fn game() -> Installation {
    engine::parse(json!({"ok":true,"detected":true,"status":{"managerInstalled":true,"injectionMethod":"doorstop","appPath":"/game"}})).unwrap().into()
}
fn local(k: Key, v: &str) -> InstalledMod {
    let id = k.info().installed_id;
    serde_json::from_value(json!({"id":id,"name":id,"version":v,"installed":true,"enabled":true,"status":"installed","path":id})).unwrap()
}
fn catalog() -> Vec<CatalogMod> {
    let all: Vec<_> = Key::ALL
        .into_iter()
        .map(|k| {
            let v = match k {
                Jalib => "1.0.0.45 beta45",
                Jrp => "1.5.2.0",
                Tuf => "3.1.1",
                Element => "1.6.0",
                _ => "1.0",
            };
            json!({"id":1,"slug":k.info().slug,"name":k.info().name,"version":v})
        })
        .collect();
    catalog::parse_list(json!(all)).unwrap()
}
#[derive(Default)]
enum Fault {
    #[default]
    None,
    Catalog,
    Download,
    Cancel,
    Wrong,
    Setup,
}
struct Run {
    manager: Manager,
    flow: Flow,
    items: Vec<CatalogMod>,
    fault: Fault,
    installed: Vec<Key>,
    inspected: Vec<Key>,
    discarded: Vec<String>,
    urls: Vec<String>,
    setup: Vec<Setup>,
    catalog_calls: usize,
}
impl Default for Run {
    fn default() -> Self {
        Self {
            manager: Manager {
                game: Some(game()),
                ..Default::default()
            },
            flow: Flow::default(),
            items: catalog(),
            fault: Fault::None,
            installed: vec![],
            inspected: vec![],
            discarded: vec![],
            urls: vec![],
            setup: vec![],
            catalog_calls: 0,
        }
    }
}
impl Run {
    fn game(&self) -> &Installation {
        self.manager.game.as_ref().unwrap()
    }
    fn game_mut(&mut self) -> &mut Installation {
        self.manager.game.as_mut().unwrap()
    }
    fn single(&mut self, k: Key) -> bool {
        self.run(&[k], false)
    }
    fn run(&mut self, keys: &[Key], batch: bool) -> bool {
        let mut effect = self.flow.begin(&mut self.manager, keys, batch).unwrap();
        let mut tokens = std::collections::HashMap::new();
        loop {
            effect = match effect {
                Effect::Load(path) => {
                    assert_eq!(&path, self.game().game_path.as_ref().unwrap());
                    self.flow.loaded(self.game().clone())
                }
                Effect::Catalog => {
                    self.catalog_calls += 1;
                    if matches!(self.fault, Fault::Catalog) {
                        self.flow.fail("offline")
                    } else {
                        self.flow.catalog(&self.items, || "request".into())
                    }
                }
                Effect::Download { url, request_id } => {
                    self.urls.push(url.clone());
                    let remote = self.items.iter().find(|m| m.url == url).unwrap();
                    let key = Key::ALL
                        .into_iter()
                        .find(|k| k.info().slug == remote.id)
                        .unwrap();
                    let token = format!("archive-{}", self.urls.len());
                    tokens.insert(token.clone(), (key, remote.version.clone()));
                    if matches!(self.fault, Fault::Cancel) {
                        assert_eq!(self.flow.cancel(), Some(request_id.as_str()))
                    }
                    if matches!(self.fault, Fault::Download) {
                        self.flow.fail("offline")
                    } else {
                        self.flow.downloaded(token)
                    }
                }
                Effect::Inspect { token, .. } => {
                    let (k, v) = &tokens[&token];
                    self.inspected.push(*k);
                    let id = if matches!(self.fault, Fault::Wrong) && *k == Jrp {
                        "WrongMod"
                    } else {
                        k.info().installed_id
                    };
                    self.flow.inspected(
                        &Inspection {
                            id: id.into(),
                            name: id.into(),
                            version: v.clone(),
                            already_installed: false,
                        },
                        || "next".into(),
                    )
                }
                Effect::Install { token, .. } => {
                    assert!(self.inspected.len() > self.installed.len());
                    let (k, v) = &tokens[&token];
                    self.installed.push(*k);
                    self.game_mut()
                        .mods
                        .retain(|m| m.id != k.info().installed_id);
                    self.game_mut().mods.push(local(*k, v));
                    self.flow.changed(self.game().clone())
                }
                Effect::Enable { id, .. } => {
                    self.game_mut()
                        .mods
                        .iter_mut()
                        .find(|m| m.id == id)
                        .unwrap()
                        .enabled = true;
                    self.flow.changed(self.game().clone())
                }
                Effect::Configure { setup, .. } => {
                    self.setup.push(setup);
                    if matches!(self.fault, Fault::Setup) {
                        self.flow.fail("write failed")
                    } else {
                        self.flow.configured()
                    }
                }
                Effect::Cleanup(archives) => {
                    self.discarded.extend(archives);
                    self.flow.cleaned(&mut self.manager)
                }
                Effect::Finished(ok) => {
                    assert!(!self.manager.operations.busy());
                    assert!(self.manager.take_changes().reload_all_installations);
                    return ok;
                }
            }
        }
    }
}
#[test]
fn updates_an_old_dependency_but_never_downgrades_a_newer_one() {
    for (v, n) in [("1.0.0.1", 2), ("2.0.0.0", 1)] {
        let mut r = Run::default();
        assert!(r.single(Jrp));
        r.game_mut().mods[0].version = v.into();
        assert!(r.single(Calibration));
        assert_eq!(r.installed.len(), 2 + n);
    }
}
#[test]
fn inspects_all_archives_first_installs_jalib_before_jrp_and_reuses_existing_dependencies() {
    let mut r = Run::default();
    assert!(r.single(Jrp));
    assert_eq!(r.installed, [Jalib, Jrp]);
    assert_eq!(r.inspected, r.installed);
    assert_eq!(r.discarded.len(), 2);
    r.game_mut().mods[0].enabled = false;
    assert!(r.single(Calibration));
    assert_eq!(r.installed, [Jalib, Jrp, Calibration]);
    assert!(r.game().mods[0].enabled);
}
#[test]
fn installs_element_on_its_own_without_dependencies_or_onboarding_settings() {
    let mut r = Run::default();
    assert!(r.single(Element));
    assert_eq!(r.installed, [Element]);
    assert_eq!(
        r.urls,
        ["https://api.tuforums.com/v2/mods/element/1.6.0/download"]
    );
    assert!(r.setup.is_empty());
}
#[test]
fn rejects_mismatched_archives_before_installing_any_dependency_and_discards_downloads() {
    let mut r = Run {
        fault: Fault::Wrong,
        ..Default::default()
    };
    assert!(!r.single(Jrp));
    assert_eq!(
        r.manager.operations.error_key(),
        Some("onboarding.recommend.archiveMismatch")
    );
    assert_eq!(r.inspected, [Jalib, Jrp]);
    assert!(r.installed.is_empty());
    assert_eq!(r.discarded.len(), 2);
}
#[test]
fn applies_defaults_to_new_recommendations_and_preserves_previously_installed_mods() {
    let mut r = Run::default();
    for k in [Jrp, Chatter, Tuf] {
        assert!(r.single(k));
    }
    assert_eq!(
        r.setup,
        [
            Setup::JrpDefaults,
            Setup::ChatterDefaults,
            Setup::TufOverlay
        ]
    );
    r.flow = Flow::default();
    assert!(r.single(Tuf));
    assert_eq!(r.setup.len(), 3);
}
#[test]
fn retries_configuration_failures_without_reinstalling_a_mod() {
    let mut r = Run {
        fault: Fault::Setup,
        ..Default::default()
    };
    assert!(!r.single(Tuf));
    assert_eq!(r.manager.operations.error.as_deref(), Some("write failed"));
    r.fault = Fault::None;
    assert!(r.single(Tuf));
    assert_eq!(r.installed, [Tuf]);
    assert_eq!(r.setup, [Setup::TufOverlay; 2]);
}
#[test]
fn cancels_after_download_without_writing_mods_and_releases_the_temporary_archive() {
    let mut r = Run {
        fault: Fault::Cancel,
        ..Default::default()
    };
    assert!(!r.single(Jrp));
    assert!(
        r.installed.is_empty() && r.inspected.is_empty() && r.manager.operations.error.is_none()
    );
    assert_eq!(r.discarded.len(), 1);
}
#[test]
fn stops_before_downloading_or_installing_when_tuf_is_unavailable() {
    let mut r = Run {
        fault: Fault::Catalog,
        ..Default::default()
    };
    assert!(!r.single(Jrp));
    assert_eq!(r.catalog_calls, 1);
    assert!(r.urls.is_empty() && r.installed.is_empty());
}
#[test]
fn downloads_recommendations_and_dependencies_through_tuf() {
    let mut r = Run::default();
    assert!(r.single(Tuf));
    assert!(r.single(Jrp));
    assert_eq!(
        r.urls,
        [
            "https://api.tuforums.com/v2/mods/tufhelper/3.1.1/download",
            "https://api.tuforums.com/v2/mods/jalib/1.0.0.45%20beta45/download",
            "https://api.tuforums.com/v2/mods/jrp/1.5.2.0/download"
        ]
    );
}
#[test]
fn resolves_the_complete_tuf_plan_before_downloading_when_a_recommendation_is_missing() {
    let mut r = Run::default();
    r.items.retain(|m| m.id != "jrp");
    assert!(!r.single(Jrp));
    assert_eq!(
        r.manager.operations.error_key(),
        Some("error.download_unavailable")
    );
    assert!(r.urls.is_empty() && r.installed.is_empty());
}
#[test]
fn installs_lite_without_ipc_and_enables_beta_updates_for_countdown() {
    let mut r = Run::default();
    r.items.retain(|m| m.id != "adofaiipc");
    assert!(r.single(TufLite));
    assert_eq!(r.installed, [TufLite]);
    assert!(r.setup.is_empty());
    assert!(r.single(Countdown));
    assert_eq!(r.setup, [Setup::CountdownDefaults]);
}
#[test]
fn installs_all_remaining_mods_on_the_s_screen() {
    for (keys, remaining) in [(Key::TUF.as_slice(), 1), (Route::Element.more(false), 4)] {
        let mut r = Run::default();
        assert!(r.single(keys[0]));
        let n = r.urls.len();
        assert!(r.run(keys, true));
        assert_eq!(r.urls.len() - n, remaining);
        assert!(r.flow.complete(r.game(), keys));
    }
}
#[test]
fn stops_install_all_on_failure_and_retries_the_remaining_tuf_mods() {
    let mut r = Run {
        fault: Fault::Download,
        ..Default::default()
    };
    assert!(!r.run(&Key::TUF, true));
    assert_eq!(r.urls.len(), 1);
    assert_eq!(r.flow.failed, Some(Tuf));
    assert_eq!(r.manager.operations.error.as_deref(), Some("offline"));
    r.fault = Fault::None;
    assert!(r.run(&Key::TUF, true));
    assert_eq!(r.urls.len(), 3);
    assert!(r.flow.complete(r.game(), &Key::TUF));
}
#[test]
fn shows_both_tuf_previews_and_keeps_setup_details_and_independent_installs_available() {
    let mut r = Run::default();
    assert_eq!(TufLite.setup(), None);
    assert_eq!(Tuf.setup(), Some(Setup::TufOverlay));
    assert!(r.single(TufLite));
    assert_eq!(r.installed, [TufLite]);
    assert!(r.single(Tuf));
    assert!(r.flow.complete(r.game(), &Key::TUF));
}
#[test]
fn installs_the_new_recommendations_independently_configures_only_onboarding_installs_and_finishes()
{
    let mut r = Run::default();
    for (frame, ctrl, f10) in [
        (159, false, false),
        (160, true, false),
        (176, true, false),
        (177, true, true),
        (200, true, true),
        (201, false, false),
        (144, false, false),
    ] {
        let time = frame as f64 / 60.;
        assert_eq!(shortcut_pressed(time, false, true), ctrl);
        assert_eq!(shortcut_pressed(time, false, false), f10)
    }
    let s = UmmShortcut::capture(
        "KeyK",
        Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.labels(), ["Ctrl", "Shift", "K"]);
    assert_eq!(s.modifiers, 3);
    assert!(r.setup.is_empty());
    for k in [Jrp, Chatter, TufLite, Tuf] {
        assert!(r.single(k))
    }
    assert_eq!(
        r.setup,
        [
            Setup::JrpDefaults,
            Setup::ChatterDefaults,
            Setup::TufOverlay
        ]
    );
    assert!(!Route::Jrp.more(false).contains(&Effects));
}
#[test]
fn keeps_installation_and_navigation_in_their_own_slots_throughout_s_setup() {
    for key in [Jrp, Chatter, Effects] {
        let mut r = Run::default();
        let b = r.flow.buttons(r.game(), key, false);
        assert!(!b.install_disabled && !b.navigation_disabled);
        assert_eq!(b.navigation_key, "onboarding.skip");
        r.flow.begin(&mut r.manager, &[key], false);
        let b = r.flow.buttons(r.game(), key, r.manager.operations.busy());
        assert!(b.install_disabled && b.navigation_disabled);
        r.flow.fail("cancelled");
        r.flow.cleaned(&mut r.manager);
        assert!(r.single(key));
        let b = r.flow.buttons(r.game(), key, false);
        assert!(b.install_disabled && !b.navigation_disabled);
        assert_eq!(b.install_key, "onboarding.mods.installed");
        assert_eq!(b.navigation_key, "onboarding.continue");
    }
}
#[test]
fn propagates_tuf_outages_instead_of_supplying_a_fallback_catalog() {
    let mut r = Run {
        fault: Fault::Catalog,
        ..Default::default()
    };
    assert!(!r.single(Jrp));
    assert_eq!(r.manager.operations.error.as_deref(), Some("offline"));
    assert_eq!(r.catalog_calls, 1);
}
#[test]
fn session_state_does_not_cross_game_paths_or_skip_a_failed_configuration_in_a_batch() {
    let mut r = Run {
        fault: Fault::Setup,
        ..Default::default()
    };
    assert!(!r.run(&Key::TUF, true));
    r.fault = Fault::None;
    assert!(r.run(&Key::TUF, true));
    assert_eq!(r.installed, [Tuf, TufLite]);
    assert_eq!(r.setup, [Setup::TufOverlay; 2]);
    r.game_mut().game_path = Some("/other".into());
    r.game_mut().mods.clear();
    assert!(r.single(Tuf));
    assert_eq!(r.setup.len(), 3);
}

#[test]
fn offers_element_only_on_supported_platforms_unless_already_installed() {
    use amm_domain::{Platform::*, onboarding::recommendations::ElementAction::*};
    let mut r = Run::default();
    assert_eq!(
        r.flow.element_action(r.game(), Linux, false),
        (Unsupported, false)
    );
    assert_eq!(
        r.flow.element_action(r.game(), Macos, false),
        (Install, true)
    );
    assert!(r.single(Element));
    assert_eq!(
        r.flow.element_action(r.game(), Linux, false),
        (Continue, true)
    );
    assert_eq!(
        r.flow.element_action(r.game(), Windows, true),
        (Continue, false)
    );
}
