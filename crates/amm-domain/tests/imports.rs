use amm_domain::{
    Page, Platform, catalog, engine,
    installation::{failure::Action as Fix, *},
    mods::{
        app_mods::{AppMods, short_path},
        imports::*,
        *,
    },
};
use serde_json::json;
fn manager(n: usize) -> Manager {
    let mut g:Installation=engine::parse(json!({"ok":true,"detected":true,"status":{"appPath":"/game","modsPath":"/Preview/Mods","managerInstalled":true,"doorstopInstalled":true},"launch":{"required":true,"state":"set"}})).unwrap().into();
    g.app_mods = (0..n)
        .map(|i| AppMod {
            folder: i.to_string(),
            id: i.to_string(),
            name: i.to_string(),
            version: "1".into(),
            already_installed: false,
        })
        .collect();
    Manager {
        game: Some(g),
        ..Default::default()
    }
}
fn local() -> InstalledMod {
    serde_json::from_value(json!({"id":"JipperResourcePack","name":"JRP","version":"1.0","installed":true,"enabled":true,"status":"installed","path":"/game/mod"})).unwrap()
}
fn catalog() -> Vec<catalog::CatalogMod> {
    catalog::parse_list(json!([{"id":1,"slug":"jrp","name":"JRP","version":"2.0"}])).unwrap()
}
fn info(id: &str, v: &str) -> Inspection {
    Inspection {
        id: id.into(),
        name: id.into(),
        version: v.into(),
        already_installed: true,
    }
}
fn finish(m: &mut Manager, a: &mut AppMods, moved: i64, kept: i64) {
    let mut g = manager(0).game.unwrap();
    g.launch = None;
    g.app_mods_move = Some(AppModsMove { moved, kept });
    g.mods = vec![local(); 5];
    a.moved(m, g);
    assert!(m.changes.cancel_status && m.changes.reload_logs);
    let g = m.game.as_ref().unwrap();
    assert_eq!(g.mods.len(), 5);
    assert!(g.launch.is_some());
    assert!(a.list_key(g).is_none());
    assert_eq!(a.result, Some(AppModsMove { moved, kept }));
}
#[test]
fn checks_installed_mods_against_tuf_and_downloads_updates_through_the_import_confirmation() {
    let mut m = manager(0);
    let mut i = Imports::default();
    let items = catalog();
    let mods = [local()];
    assert!(updates(&mods, None, false).results.is_none());
    let u = updates(&mods, Some(&items), false);
    assert_eq!(u.available, 1);
    let Update::Available(v) = u.results.unwrap()["/game/mod"] else {
        panic!()
    };
    assert!(matches!(
        i.from_catalog(&mut m, v, Some(&mods[0]), "id".into()),
        Some(Effect::Download { .. })
    ));
    assert!(matches!(
        i.downloaded("token".into()),
        Some(Effect::Inspect(_))
    ));
    i.inspected(&mut m, info("JipperResourcePack", "2.0"), true);
    assert!(i.pending.is_some() && i.locked(&m) && !m.operations.busy());
    assert_eq!(
        i.confirm(&mut m),
        Some(Effect::Install(
            json!({"gamePath":"/game","action":"installmod","downloadToken":"token"})
        ))
    );
    assert_eq!(
        i.installed(&mut m, "event".into()),
        Some(Effect::Discard("token".into()))
    );
    i.discarded(&mut m);
    assert_eq!(i.completed.unwrap().mod_id, "JipperResourcePack");
    assert!(m.changes.reload_all_installations);
}

#[test]
fn offers_to_move_the_mods_inside_the_app_from_a_toast_and_moves_them() {
    let mut m = manager(5);
    let mut a = AppMods::default();
    assert!(a.toast(&m, Page::Catalog, false));
    a.confirm_open = true;
    let g = m.game.as_ref().unwrap();
    assert_eq!(
        g.app_mods.iter().filter(|e| !e.already_installed).count(),
        5
    );
    assert_eq!(
        short_path("/Preview/ADanceOfFireAndIce.app/Mods"),
        "…/ADanceOfFireAndIce.app/Mods"
    );
    assert_eq!(short_path(g.mods_path.as_ref().unwrap()), "/Preview/Mods");
    assert!(!m.operations.busy());
    assert_eq!(
        a.begin(&mut m),
        Some(json!({"action":"moveappmods","gamePath":"/game"}))
    );
    assert!(!a.confirm_open);
    finish(&mut m, &mut a, 5, 0);
    assert_eq!(a.done_keys(), Some(("appMods.done", "appMods.doneHint")));
}
#[test]
fn asks_on_the_mods_page_instead_of_a_toast_in_the_empty_list_or_beside_the_count() {
    let mut m = manager(3);
    let mut a = AppMods::default();
    assert!(!a.toast(&m, Page::Mods, false));
    let g = m.game.as_mut().unwrap();
    g.mods.push(local());
    g.app_mods[0].already_installed = true;
    assert_eq!(a.list_key(g), Some("appMods.subtitle"));
    assert_eq!(g.app_mods.iter().filter(|m| m.already_installed).count(), 1);
    a.begin(&mut m);
    finish(&mut m, &mut a, 2, 1);
    assert_eq!(a.done_keys().unwrap().1, "appMods.doneKept");
}
#[test]
fn offers_the_move_from_the_empty_mods_list() {
    let m = manager(5);
    let a = AppMods::default();
    let g = m.game.as_ref().unwrap();
    assert_eq!(g.app_mods.len(), 5);
    assert_eq!(a.list_key(g), Some("appMods.empty.title"));
    assert!(!a.toast(&m, Page::Mods, false));
}
#[test]
fn waits_for_the_umm_update_toast_before_offering_to_move_the_mods() {
    let mut m = manager(5);
    m.game.as_mut().unwrap().update_available = true;
    let a = AppMods::default();
    assert!(!a.toast(&m, Page::Catalog, false));
    m.update.dismiss();
    assert!(a.toast(&m, Page::Catalog, false));
}
#[test]
fn explains_a_move_macos_blocked_and_says_how_many_mods_are_still_inside_the_app() {
    let mut m = manager(5);
    let mut a = AppMods::default();
    a.begin(&mut m);
    let f = Failure::engine(
        &engine::parse(json!({"ok":false,"detected":true,"errorCode":"app_management"})).unwrap(),
        0,
    );
    a.failed(&mut m, f);
    assert!(m.take_changes().reload_status);
    m.game = manager(4).game;
    assert_eq!(m.game.as_ref().unwrap().app_mods.len(), 4);
    assert_eq!(
        a.failure.unwrap().guide(Platform::Macos).actions,
        [Fix::ManageApp]
    );
}
#[test]
fn rejects_an_update_archive_for_another_mod_and_releases_the_download() {
    for (id, v) in [
        ("WrongMod", "2.0"),
        ("JipperResourcePack", "1.0"),
        ("JipperResourcePack", "nightly"),
    ] {
        let mut m = manager(0);
        let mut i = Imports::default();
        i.from_catalog(&mut m, &catalog()[0], Some(&local()), "id".into());
        i.downloaded("token".into());
        assert_eq!(
            i.inspected(&mut m, info(id, v), true),
            Some(Effect::Discard("token".into()))
        );
        i.discarded(&mut m);
        assert_eq!(
            m.operations.error_key(),
            Some("mods.update.archiveMismatch")
        );
        assert!(i.pending.is_none() && i.confirm(&mut m).is_none());
    }
}
#[test]
fn cancels_a_zip_import_without_installing_and_retains_the_inspected_game_when_selection_changes() {
    let mut m = manager(0);
    let mut i = Imports::default();
    for cancel in [true, false] {
        assert_eq!(i.choose(&mut m), Some(Effect::ChooseArchive));
        i.chosen(&mut m, Some("/Preview/mod.zip".into()));
        i.inspected(&mut m, info("Mod", "1"), true);
        if cancel {
            i.cancel(&m);
            assert!(i.pending.is_none() && i.completed.is_none());
        } else {
            m.game.as_mut().unwrap().game_path = Some("/other/game".into());
            assert_eq!(
                i.confirm(&mut m),
                Some(Effect::Install(
                    json!({"gamePath":"/game","action":"installmod","zipPath":"/Preview/mod.zip"})
                ))
            );
        }
    }
}
#[test]
fn downloads_and_confirms_the_selected_historical_version_instead_of_the_latest_release() {
    let d=catalog::parse_detail("chatter",json!({"mod":{"id":1,"slug":"chatter","name":"Chatter","version":"0.1.3","versions":[{"id":1,"version":"0.1.3"},{"id":2,"version":"0.1.2"}]}})).unwrap();
    let mut m = manager(0);
    let mut i = Imports::default();
    let v = d.download(Some("2")).unwrap();
    assert_eq!(
        i.from_catalog(&mut m, &v, None, "id".into()),
        Some(Effect::Download {
            url: "https://api.tuforums.com/v2/mods/chatter/0.1.2/download".into(),
            request_id: "id".into()
        })
    );
    i.downloaded("old".into());
    i.inspected(&mut m, info("KeyboardChatterBlocker", "0.1.2"), true);
    assert_eq!(i.pending.as_ref().unwrap().inspection.version, "0.1.2");
    assert!(matches!(i.confirm(&mut m),Some(Effect::Install(v)) if v["downloadToken"]=="old"));
}

#[test]
fn keeps_a_card_download_cancellable_while_another_mods_details_are_s() {
    for failed in [true, false] {
        let mut m = manager(0);
        let mut i = Imports::default();
        let mut b = catalog::Browser::default();
        i.from_catalog(&mut m, &catalog()[0], None, "unique".into());
        b.select(Some("other".into()));
        if failed {
            assert!(catalog::parse_detail(b.detail_query().unwrap().0, json!({})).is_err())
        }
        assert_eq!(
            i.cancel_download(),
            Some(Effect::CancelDownload("unique".into()))
        );
        i.failed(&mut m, "cancelled".into());
        assert!(i.pending.is_none() && i.download.is_none() && m.operations.error.is_none());
    }
}
#[test]
fn passes_captured_archive_identity_and_uses_forcepayload_for_repair() {
    assert_eq!(
        Archive::Token("owned-archive".into()).request("/captured/game", true),
        json!({"action":"installmod","gamePath":"/captured/game","downloadToken":"owned-archive"})
    );
    assert_eq!(
        Action::Repair.request("/game", None, WriteOption::Auto),
        json!({"action":"install","gamePath":"/game","forcePayload":true})
    );
}
#[test]
fn file_queue_waits_for_game_and_confirmation_and_discards_unmounted_download() {
    let mut m = Manager::default();
    let mut i = Imports::default();
    i.enqueue(["first".into(), "second".into()]);
    assert_eq!(i.next_file(&mut m), Some(Effect::NavigateInstall));
    assert_eq!(i.queued(), 2);
    m = manager(0);
    assert!(matches!(i.next_file(&mut m),Some(Effect::Inspect(v))if v["zipPath"]=="first"));
    assert!(i.next_file(&mut m).is_none());
    i.inspected(&mut m, info("A", "1"), true);
    assert!(i.next_file(&mut m).is_none());
    i.cancel(&m);
    assert!(matches!(i.next_file(&mut m),Some(Effect::Inspect(v))if v["zipPath"]=="second"));
    i.failed(&mut m, "bad".into());
    i.from_catalog(&mut m, &catalog()[0], None, "1".into());
    i.downloaded("disposable".into());
    assert_eq!(
        i.inspected(&mut m, info("A", "1"), false),
        Some(Effect::Discard("disposable".into()))
    );
    i.discarded(&mut m);
    assert!(!i.locked(&m));
}
#[test]
fn game_log_defaults_and_query_policy() {
    assert!(LogSource::Game.query(None).is_none());
    let (v, p) = LogSource::Umm.query(Some("/game")).unwrap();
    assert_eq!(v["action"], "logtail");
    assert_eq!(p.retries, 1);
    let l = GameLog::from(engine::parse(json!({"ok":true,"detected":true})).unwrap());
    assert!(!l.exists && l.text.is_empty() && l.path.is_none());
    assert!(
        amm_domain::page_active(true, false, false)
            && !amm_domain::page_active(true, false, true)
            && !amm_domain::page_active(false, true, false)
    );
}
