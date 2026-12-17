//! Scenarios for the Mods feature: the import and move state machines, then the whole page
//! through `amm_domain::update` like the app does.
use amm_domain::{
    Action, AppState, Effect, Env, Page, Platform, catalog, engine,
    engine::{AppMod, AppModsMove, InstalledMod},
    game,
    game::{
        failure::{Action as Fix, Failure},
        installation::Installation,
        launch::GameLaunch,
        umm::UmmUpdate,
    },
    logs,
    mods::{
        self,
        app_mods::{Aftermath, AppMods, Phase, short_path},
        imports::*,
        state::{Game, State, Timer},
        *,
    },
    operations::Operations,
    ui, update,
};
use serde_json::json;

const ENV: Env = Env {
    now_ms: 0,
    platform: Platform::Macos,
    preview: false,
};

fn installation(n: usize) -> Installation {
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
    g
}
/// What the move offer reads from the game: the snapshot, the UMM update's toast and a launch.
#[derive(Default)]
struct Scene {
    game: Option<Installation>,
    update: UmmUpdate,
    launch: GameLaunch,
}
fn manager(n: usize) -> Scene {
    Scene {
        game: Some(installation(n)),
        ..Default::default()
    }
}
fn toast(a: &AppMods, m: &Scene, page: Page) -> bool {
    a.toast(m.game.as_ref(), &m.update, m.launch.failed, page, false)
}
/// The game as the Mods page keeps it.
fn game_of(n: usize) -> Game {
    let g = installation(n);
    Game {
        path: g.game_path,
        mods_path: g.mods_path,
        detected: true,
        app_mods: g.app_mods,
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
fn finish(a: &mut AppMods, moved: i64, kept: i64) {
    a.moved(Some(AppModsMove { moved, kept }));
    assert_eq!(a.phase, Phase::Done);
    assert!(a.list_key(&installation(0)).is_none());
    assert_eq!(a.result, Some(AppModsMove { moved, kept }));
}
fn install(path: &str, source: Archive) -> Option<mods::Effect> {
    Some(mods::Effect::Install {
        game_path: path.into(),
        source,
    })
}
#[test]
fn checks_installed_mods_against_tuf_and_downloads_updates_through_the_import_confirmation() {
    let mut ops = Operations::default();
    let game = game_of(0);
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
        i.from_catalog(&mut ops, &game, &v.id, &v.url, Some(&mods[0]), "id".into()),
        Some(mods::Effect::Download { .. })
    ));
    assert!(matches!(
        i.downloaded("token".into()),
        Some(mods::Effect::Inspect { .. })
    ));
    i.inspected(&mut ops, info("JipperResourcePack", "2.0"), true);
    assert!(i.pending.is_some() && i.locked(&ops) && !ops.busy());
    assert_eq!(
        i.confirm(&mut ops),
        install("/game", Archive::Token("token".into()))
    );
    assert_eq!(
        i.installed(&mut ops, "event".into()),
        Some(mods::Effect::Discard("token".into()))
    );
    i.discarded(&mut ops);
    assert_eq!(i.completed.clone().unwrap().mod_id, "JipperResourcePack");
    assert!(i.take_done());
}

#[test]
fn offers_to_move_the_mods_inside_the_app_from_a_toast_and_moves_them() {
    let m = manager(5);
    let mut ops = Operations::default();
    let mut a = AppMods::default();
    assert!(toast(&a, &m, Page::Catalog));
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
    assert!(!ops.busy());
    assert_eq!(a.begin(&game_of(5), &mut ops), Some("/game".into()));
    assert!(!a.confirm_open);
    finish(&mut a, 5, 0);
    assert_eq!(a.done_keys(), Some(("appMods.done", "appMods.doneHint")));
}
#[test]
fn asks_on_the_mods_page_instead_of_a_toast_in_the_empty_list_or_beside_the_count() {
    let mut m = manager(3);
    let mut ops = Operations::default();
    let mut a = AppMods::default();
    assert!(!toast(&a, &m, Page::Mods));
    let g = m.game.as_mut().unwrap();
    g.mods.push(local());
    g.app_mods[0].already_installed = true;
    assert_eq!(a.list_key(g), Some("appMods.subtitle"));
    assert_eq!(g.app_mods.iter().filter(|m| m.already_installed).count(), 1);
    a.begin(&game_of(3), &mut ops);
    finish(&mut a, 2, 1);
    assert_eq!(a.done_keys().unwrap().1, "appMods.doneKept");
}
#[test]
fn offers_the_move_from_the_empty_mods_list() {
    let m = manager(5);
    let a = AppMods::default();
    let g = m.game.as_ref().unwrap();
    assert_eq!(g.app_mods.len(), 5);
    assert_eq!(a.list_key(g), Some("appMods.empty.title"));
    assert!(!toast(&a, &m, Page::Mods));
}
#[test]
fn waits_for_the_umm_update_toast_before_offering_to_move_the_mods() {
    let mut m = manager(5);
    m.game.as_mut().unwrap().update_available = true;
    let a = AppMods::default();
    assert!(!toast(&a, &m, Page::Catalog));
    m.update.dismiss();
    assert!(toast(&a, &m, Page::Catalog));
}
#[test]
fn explains_a_move_macos_blocked_and_says_how_many_mods_are_still_inside_the_app() {
    let mut ops = Operations::default();
    let mut a = AppMods::default();
    a.begin(&game_of(5), &mut ops);
    let f = Failure::engine(
        &engine::parse(json!({"ok":false,"detected":true,"errorCode":"app_management"})).unwrap(),
        0,
    );
    assert_eq!(a.failed(f), Aftermath::Reload);
    assert_eq!(game_of(4).app_mods.len(), 4);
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
        let mut ops = Operations::default();
        let mut i = Imports::default();
        let item = &catalog()[0];
        i.from_catalog(
            &mut ops,
            &game_of(0),
            &item.id,
            &item.url,
            Some(&local()),
            "id".into(),
        );
        i.downloaded("token".into());
        assert_eq!(
            i.inspected(&mut ops, info(id, v), true),
            Some(mods::Effect::Discard("token".into()))
        );
        i.discarded(&mut ops);
        assert_eq!(ops.error_key(), Some("mods.update.archiveMismatch"));
        assert!(i.pending.is_none() && i.confirm(&mut ops).is_none());
    }
}
#[test]
fn cancels_a_zip_import_without_installing_and_retains_the_inspected_game_when_selection_changes() {
    let mut ops = Operations::default();
    let mut game = game_of(0);
    let mut i = Imports::default();
    for cancel in [true, false] {
        assert_eq!(i.choose(&mut ops, &game), Some(mods::Effect::ChooseArchive));
        i.chosen(&mut ops, Some("/Preview/mod.zip".into()));
        i.inspected(&mut ops, info("Mod", "1"), true);
        if cancel {
            i.cancel(&ops);
            assert!(i.pending.is_none() && i.completed.is_none());
        } else {
            game.path = Some("/other/game".into());
            assert_eq!(
                i.confirm(&mut ops),
                install("/game", Archive::Path("/Preview/mod.zip".into()))
            );
        }
    }
}
#[test]
fn downloads_and_confirms_the_selected_historical_version_instead_of_the_latest_release() {
    let d=catalog::parse_detail("chatter",json!({"mod":{"id":1,"slug":"chatter","name":"Chatter","version":"0.1.3","versions":[{"id":1,"version":"0.1.3"},{"id":2,"version":"0.1.2"}]}})).unwrap();
    let mut ops = Operations::default();
    let mut i = Imports::default();
    let v = d.download(Some("2")).unwrap();
    assert_eq!(
        i.from_catalog(&mut ops, &game_of(0), &v.id, &v.url, None, "id".into()),
        Some(mods::Effect::Download {
            url: "https://api.tuforums.com/v2/mods/chatter/0.1.2/download".into(),
            request_id: "id".into()
        })
    );
    i.downloaded("old".into());
    i.inspected(&mut ops, info("KeyboardChatterBlocker", "0.1.2"), true);
    assert_eq!(i.pending.as_ref().unwrap().inspection.version, "0.1.2");
    assert_eq!(
        i.confirm(&mut ops),
        install("/game", Archive::Token("old".into()))
    );
}

#[test]
fn keeps_a_card_download_cancellable_while_another_mods_details_are_s() {
    for failed in [true, false] {
        let mut ops = Operations::default();
        let mut i = Imports::default();
        let mut b = catalog::Browser::default();
        let item = &catalog()[0];
        i.from_catalog(
            &mut ops,
            &game_of(0),
            &item.id,
            &item.url,
            None,
            "unique".into(),
        );
        b.select(Some("other".into()));
        if failed {
            assert!(catalog::parse_detail(b.detail_query().unwrap().0, json!({})).is_err())
        }
        assert_eq!(
            i.cancel_download(),
            Some(mods::Effect::CancelDownload("unique".into()))
        );
        i.failed(&mut ops, "cancelled".into());
        assert!(i.pending.is_none() && i.download.is_none() && ops.error.is_none());
    }
}
#[test]
fn file_queue_waits_for_game_and_confirmation_and_discards_unmounted_download() {
    let mut ops = Operations::default();
    let mut i = Imports::default();
    i.enqueue(["first".into(), "second".into()]);
    assert_eq!(
        i.next_file(&mut ops, &Game::default()),
        Some(mods::Effect::NavigateInstall)
    );
    assert_eq!(i.queued(), 2);
    let game = game_of(0);
    assert!(
        matches!(i.next_file(&mut ops, &game), Some(mods::Effect::Inspect { source: Archive::Path(f), .. }) if f == "first")
    );
    assert!(i.next_file(&mut ops, &game).is_none());
    i.inspected(&mut ops, info("A", "1"), true);
    assert!(i.next_file(&mut ops, &game).is_none());
    i.cancel(&ops);
    assert!(
        matches!(i.next_file(&mut ops, &game), Some(mods::Effect::Inspect { source: Archive::Path(f), .. }) if f == "second")
    );
    i.failed(&mut ops, "bad".into());
    let item = &catalog()[0];
    i.from_catalog(&mut ops, &game, &item.id, &item.url, None, "1".into());
    i.downloaded("disposable".into());
    assert_eq!(
        i.inspected(&mut ops, info("A", "1"), false),
        Some(mods::Effect::Discard("disposable".into()))
    );
    i.discarded(&mut ops);
    assert!(!i.locked(&ops));
}
#[test]
fn hidden_pages_stop_polling_but_previews_do_not_need_focus() {
    assert!(
        amm_domain::page_active(true, false, false)
            && !amm_domain::page_active(true, false, true)
            && !amm_domain::page_active(false, true, false)
    );
}

// The page through `update`.

fn game_json(path: &str, mods: serde_json::Value) -> serde_json::Value {
    json!({
        "ok": true, "detected": true, "status":{"appPath":path,"modsPath":"/fixture/Mods"},
        "mods": mods,
        "appMods":[{"folder":"JRP","id":"JipperResourcePack","name":"JRP","version":"0.9","alreadyInstalled":true}]
    })
}
fn fixture(path: &str) -> serde_json::Value {
    game_json(
        path,
        json!([
            {"id":"JipperResourcePack","name":"JRP","version":"1.0","path":"mods/JRP",
              "installed":true,"enabled":false,"status":"installed"},
            {"id":"Removed","name":"Removed","version":"1.0","path":"backup/Removed",
              "installed":false,"enabled":false,"status":"uninstalled"}
        ]),
    )
}
fn typed(value: serde_json::Value) -> engine::EngineResponse {
    engine::parse(value).unwrap()
}
fn game_at(path: &str) -> Game {
    Game::of(&{
        let mut g = game::State::default();
        g.replace(typed(fixture(path)));
        g
    })
}
fn page(state: &mut State, action: mods::Action) -> Vec<mods::Effect> {
    mods::update(state, action, &ENV)
}
/// A page that sees the fixture game, with the catalog loaded.
fn ready(path: &str) -> State {
    let mut state = State::default();
    page(
        &mut state,
        mods::Action::GameChanged(Box::new(game_at(path))),
    );
    state.set_catalog(
        catalog::parse_list(json!([
            {"id":1,"slug":"jrp","name":"JipperResourcePack","version":"2.0"}
        ]))
        .unwrap(),
    );
    state
}
/// An update of the one installed mod starts: the download comes back with this token.
fn start_update(state: &mut State) {
    let current = state.installed()[0].clone();
    let item = state.catalog.as_ref().unwrap()[0].clone();
    let effects = page(
        state,
        mods::Action::Update {
            release: Box::new(item),
            installed: Box::new(current),
        },
    );
    assert!(matches!(effects[..], [mods::Effect::Download { .. }]));
    let effects = page(state, mods::Action::Downloaded(Ok("unique-token".into())));
    assert_eq!(
        effects,
        [mods::Effect::Inspect {
            game_path: "/fixture".into(),
            source: Archive::Token("unique-token".into())
        }]
    );
}
fn inspection(id: &str, version: &str) -> Inspection {
    Inspection {
        id: id.into(),
        name: id.into(),
        version: version.into(),
        already_installed: true,
    }
}

#[test]
fn game_changes_clear_unrelated_move_and_remove_prompts_but_retain_inspected_target() {
    let mut state = ready("/fixture");
    assert_eq!(state.installed().len(), 1);
    assert!(!state.installed()[0].enabled);
    start_update(&mut state);
    page(
        &mut state,
        mods::Action::Inspected(Ok(inspection("JipperResourcePack", "2.0"))),
    );
    assert!(state.modal());
    state.removing = Some(state.installed()[0].clone());
    state.moves.confirm_open = true;
    page(
        &mut state,
        mods::Action::GameChanged(Box::new(game_at("/selected-later"))),
    );
    assert!(state.removing.is_none() && !state.moves.confirm_open);
    let effects = page(&mut state, mods::Action::ConfirmImport);
    assert_eq!(
        effects,
        [mods::Effect::Install {
            game_path: "/fixture".into(),
            source: Archive::Token("unique-token".into())
        }]
    );
}

#[test]
fn invalid_updates_are_discarded_before_reporting_the_mismatch() {
    for (id, version) in [
        ("Different", "2.0"),
        ("JipperResourcePack", "1.0"),
        ("JipperResourcePack", "nightly"),
    ] {
        let mut state = ready("/fixture");
        start_update(&mut state);
        let effects = page(
            &mut state,
            mods::Action::Inspected(Ok(inspection(id, version))),
        );
        assert_eq!(effects, [mods::Effect::Discard("unique-token".into())]);
        assert!(state.busy());
        page(&mut state, mods::Action::Discarded(Ok(())));
        assert!(!state.import_pending());
        assert_eq!(state.error.as_deref(), Some("mods.update.archiveMismatch"));
    }
}

#[test]
fn badges_invalidate_on_catalog_failure_and_recalculate_after_an_install() {
    let mut state = State::default();
    let mut json = json!({"ok":true,"detected":true,"status":{"appPath":"fixture"},
        "mods":[{"id":"JipperResourcePack","name":"JRP","version":"1.0","installed":true,
            "enabled":false,"status":"installed","path":"mods/JRP"}]});
    let mut status = game::State::default();
    status.replace(typed(json.clone()));
    page(
        &mut state,
        mods::Action::GameChanged(Box::new(Game::of(&status))),
    );
    assert!(state.badges.available.is_none());
    let entries =
        catalog::parse_list(json!([{"id":1,"slug":"jrp","name":"JRP","version":"2.0"}])).unwrap();
    page(&mut state, mods::Action::SetCatalog(entries.clone()));
    assert_eq!(state.badges.available, Some(1));
    assert_eq!(
        state.badges.by_path["mods/JRP"]
            .release
            .as_ref()
            .unwrap()
            .version,
        "2.0"
    );
    state.catalog_failed = true;
    state.rebuild_badges();
    assert!(state.badges.available.is_none());
    assert!(state.badges.by_path.is_empty());
    page(&mut state, mods::Action::SetCatalog(entries));
    json["mods"][0]["version"] = json!("2.0");
    status.replace(typed(json));
    page(
        &mut state,
        mods::Action::GameChanged(Box::new(Game::of(&status))),
    );
    assert_eq!(state.badges.available, Some(0));
    assert_eq!(state.badges.by_path["mods/JRP"].key, "mods.update.current");
}

fn app_with_game(path: &str) -> AppState {
    let mut app = AppState::default();
    app.game.replace(typed(fixture(path)));
    // Any action brings the page up to date.
    update(&mut app, Action::Mods(mods::Action::ToggleMenu), &ENV);
    update(&mut app, Action::Mods(mods::Action::CloseMenu), &ENV);
    app
}
/// The shell calls `update` after the game changed, and the page gets its new copy.
fn sync(app: &mut AppState) {
    update(app, Action::Mods(mods::Action::CloseMenu), &ENV);
}
fn mods_effects(effects: &[Effect]) -> Vec<&mods::Effect> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Mods(e) => Some(e),
            _ => None,
        })
        .collect()
}

#[test]
fn the_page_copies_the_game_after_every_action() {
    let mut app = app_with_game("/fixture");
    assert_eq!(app.mods.game.path.as_deref(), Some("/fixture"));
    assert_eq!(app.mods.installed().len(), 1);
    assert!(app.mods.game.matches(&app.game));
    app.game.set_game_running(true);
    update(&mut app, Action::Game(game::Action::StatusTick), &ENV);
    assert!(app.mods.game.running && !app.mods.can_change());
}

#[test]
fn opening_the_page_reads_the_list_once_and_waits_for_a_busy_game() {
    let mut app = app_with_game("/fixture");
    app.game.loading = true;
    sync(&mut app);
    let effects = update(&mut app, Action::Mods(mods::Action::Open), &ENV);
    assert!(mods_effects(&effects).is_empty(), "the status is loading");
    app.game.loading = false;
    let effects = update(&mut app, Action::Mods(mods::Action::CloseMenu), &ENV);
    let [mods::Effect::LoadList { game_path, seq }] = mods_effects(&effects)[..] else {
        panic!("expected one list read, got {effects:?}")
    };
    assert_eq!(game_path, "/fixture");
    // The page does not read it again until it is opened again.
    let effects = update(&mut app, Action::Mods(mods::Action::CloseMenu), &ENV);
    assert!(mods_effects(&effects).is_empty());
    update(&mut app, Action::Mods(mods::Action::Close), &ENV);
    let effects = update(&mut app, Action::Mods(mods::Action::Open), &ENV);
    assert!(matches!(
        mods_effects(&effects)[..],
        [mods::Effect::LoadList { seq: next, .. }] if *next != *seq
    ));
}

#[test]
fn a_list_answer_for_an_older_read_or_another_game_is_dropped() {
    let mut app = app_with_game("/fixture");
    update(&mut app, Action::Mods(mods::Action::Open), &ENV);
    let seq = app.mods.list.unwrap();
    let list = |mods: serde_json::Value| {
        Box::new(mods::action::ModList::from(typed(game_json(
            "/fixture", mods,
        ))))
    };
    // A command started: the read in flight is stale.
    let item = app.mods.installed()[0].clone();
    update(
        &mut app,
        Action::Mods(mods::Action::Toggle(Box::new(item))),
        &ENV,
    );
    let stale = mods::Action::Listed {
        seq,
        game_path: "/fixture".into(),
        result: Ok(list(json!([]))),
    };
    update(&mut app, Action::Mods(stale), &ENV);
    assert_eq!(app.game.mods().len(), 2, "the stale list changed nothing");
    // The answer of the command: the game status takes it, and the logs go stale.
    let toggled = mods::Action::Changed(Ok(list(json!([]))));
    let effects = update(&mut app, Action::Mods(toggled), &ENV);
    assert!(app.game.mods().is_empty());
    assert!(app.mods.installed().is_empty());
    assert!(matches!(
        mods_effects(&effects)[..],
        [mods::Effect::RefreshStatus]
    ));
}

#[test]
fn toggling_and_removing_need_an_idle_game_and_hold_the_lock_until_the_answer() {
    let mut app = app_with_game("/fixture");
    let item = app.mods.installed()[0].clone();
    let toggle = || Action::Mods(mods::Action::Toggle(Box::new(item.clone())));
    // The game runs: nothing happens.
    app.game.set_game_running(true);
    sync(&mut app);
    assert!(mods_effects(&update(&mut app, toggle(), &ENV)).is_empty());
    app.game.set_game_running(false);
    sync(&mut app);
    // Another feature holds the engine.
    app.ui.busy = Some("other");
    update(&mut app, Action::Ui(ui::Action::SetCompact(false)), &ENV);
    assert!(app.mods.gate.busy);
    assert!(mods_effects(&update(&mut app, toggle(), &ENV)).is_empty());
    app.ui.busy = None;
    update(&mut app, Action::Ui(ui::Action::SetCompact(false)), &ENV);
    assert!(!app.mods.gate.busy);
    let effects = update(&mut app, toggle(), &ENV);
    assert_eq!(
        mods_effects(&effects),
        [&mods::Effect::SetEnabled {
            game_path: "/fixture".into(),
            mod_id: "JipperResourcePack".into(),
            enabled: true
        }]
    );
    assert!(app.mods.busy() && app.mods.locked());
    // A second command waits for the first.
    assert!(mods_effects(&update(&mut app, toggle(), &ENV)).is_empty());
    let remove = Action::Mods(mods::Action::Remove(Box::new(item.clone())));
    assert!(mods_effects(&update(&mut app, remove, &ENV)).is_empty());
    update(
        &mut app,
        Action::Mods(mods::Action::Changed(Err("operation.failed".into()))),
        &ENV,
    );
    assert!(!app.mods.busy());
    assert_eq!(app.mods.error.as_deref(), Some("operation.failed"));
    let remove = Action::Mods(mods::Action::Remove(Box::new(item)));
    update(&mut app, Action::Mods(mods::Action::Escape), &ENV);
    let effects = update(&mut app, remove, &ENV);
    assert_eq!(
        mods_effects(&effects),
        [&mods::Effect::RemoveMod {
            game_path: "/fixture".into(),
            path: "mods/JRP".into()
        }]
    );
}

#[test]
fn a_command_that_finds_the_game_running_tells_the_game_status() {
    let mut app = app_with_game("/fixture");
    let revision = app.game.revision;
    let item = app.mods.installed()[0].clone();
    update(
        &mut app,
        Action::Mods(mods::Action::Toggle(Box::new(item))),
        &ENV,
    );
    update(
        &mut app,
        Action::Mods(mods::Action::Changed(Err("game_running".into()))),
        &ENV,
    );
    assert!(app.game.game_running());
    assert!(
        app.game.revision != revision,
        "copies of the status are told"
    );
    assert!(app.mods.game.running);
    assert_eq!(app.mods.error.as_deref(), Some("game_running"));
}

#[test]
fn files_wait_for_a_game_and_a_free_page_then_go_one_at_a_time() {
    let mut app = AppState::default();
    // No game: the Install page opens once, and the files stay.
    let drop = Action::Mods(mods::Action::Import(vec!["a.zip".into(), "b.zip".into()]));
    let effects = update(&mut app, drop, &ENV);
    assert_eq!(mods_effects(&effects), [&mods::Effect::NavigateInstall]);
    let more = Action::Mods(mods::Action::Import(vec!["a.zip".into(), "c.zip".into()]));
    assert!(mods_effects(&update(&mut app, more, &ENV)).is_empty());
    assert_eq!(
        app.mods.queued(),
        3,
        "a file that already waits is not added twice"
    );
    // The game arrives while a dialog of another page is open: wait.
    app.game.replace(typed(fixture("/fixture")));
    let effects = update(&mut app, Action::Ui(ui::Action::OpenSettings), &ENV);
    assert!(app.mods.gate.modal);
    assert!(mods_effects(&effects).is_empty());
    let effects = update(&mut app, Action::Ui(ui::Action::CloseSettings), &ENV);
    assert!(matches!(
        mods_effects(&effects)[..],
        [mods::Effect::Inspect { source: Archive::Path(f), .. }] if f == "a.zip"
    ));
    // The file is inspected: a confirmation waits, and the next file waits behind it.
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::Inspected(Ok(inspection("A", "1")))),
        &ENV,
    );
    assert!(mods_effects(&effects).is_empty());
    assert!(app.mods.import_pending() && app.mods.queued() == 2);
    // Cancelling the confirmation lets the next one in.
    let effects = update(&mut app, Action::Mods(mods::Action::Escape), &ENV);
    assert!(matches!(
        mods_effects(&effects)[..],
        [mods::Effect::Inspect { source: Archive::Path(f), .. }] if f == "b.zip"
    ));
}

#[test]
fn an_installed_import_shows_a_notice_for_a_while_and_reads_everything_again() {
    let mut app = app_with_game("/fixture");
    update(
        &mut app,
        Action::Mods(mods::Action::Import(vec!["a.zip".into()])),
        &ENV,
    );
    update(
        &mut app,
        Action::Mods(mods::Action::Inspected(Ok(inspection("A", "1")))),
        &ENV,
    );
    let effects = update(&mut app, Action::Mods(mods::Action::ConfirmImport), &ENV);
    assert!(matches!(
        mods_effects(&effects)[..],
        [mods::Effect::Install {
            source: Archive::Path(_),
            ..
        }]
    ));
    let list = Box::new(mods::action::ModList::from(typed(fixture("/fixture"))));
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::Installed(Ok(list))),
        &ENV,
    );
    assert_eq!(mods_effects(&effects), [&mods::Effect::RefreshStatus]);
    let notice = app.mods.notice.expect("the notice shows");
    let ticks: Vec<_> = effects
        .iter()
        .filter_map(|e| match e {
            Effect::After { delay_ms, then } => Some((*delay_ms, then)),
            _ => None,
        })
        .collect();
    assert!(
        matches!(&ticks[..], [(4500, then)] if matches!(then.as_ref(), Action::Mods(mods::Action::NoticeTick(n)) if *n == notice))
    );
    assert!(
        effects
            .iter()
            .all(|e| !matches!(e, Effect::Logs(logs::Effect::Reveal(_))))
    );
    // An older notice's timer does not clear a newer notice.
    update(
        &mut app,
        Action::Mods(mods::Action::NoticeTick(notice + 1)),
        &ENV,
    );
    assert!(app.mods.notice.is_some());
    update(
        &mut app,
        Action::Mods(mods::Action::NoticeTick(notice)),
        &ENV,
    );
    assert!(app.mods.notice.is_none());
}

#[test]
fn a_finished_move_shows_its_toast_for_4_5_seconds_after_the_window_is_active() {
    let mut app = app_with_game("/fixture");
    let effects = update(&mut app, Action::Mods(mods::Action::Move), &ENV);
    assert_eq!(
        mods_effects(&effects),
        [&mods::Effect::MoveAppMods {
            game_path: "/fixture".into()
        }]
    );
    assert_eq!(app.mods.moves.phase, Phase::Moving);
    let moved = mods::action::Moved {
        list: mods::action::ModList::from(typed(game_json("/fixture", json!([])))),
        result: Some(AppModsMove { moved: 1, kept: 0 }),
    };
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::Moved(Ok(Box::new(moved)))),
        &ENV,
    );
    assert_eq!(app.mods.moves.phase, Phase::Done);
    assert!(mods_effects(&effects).contains(&&mods::Effect::RefreshStatus));
    assert!(
        app.mods.outbox.timers.is_empty(),
        "no timer until the window is active"
    );
    // The 2 s tick says the window is active.
    let effects = update(&mut app, Action::Game(game::Action::StatusTick), &ENV);
    let tick = effects.iter().find_map(|e| match e {
        Effect::After {
            delay_ms: 4500,
            then,
        } => match **then {
            Action::Mods(mods::Action::MoveDoneTick(seq)) => Some(seq),
            _ => None,
        },
        _ => None,
    });
    let seq = tick.expect("the toast's timer starts");
    // The same toast does not start a second timer.
    let effects = update(&mut app, Action::Game(game::Action::StatusTick), &ENV);
    assert!(effects.iter().all(|e| !matches!(e, Effect::After { .. })));
    update(
        &mut app,
        Action::Mods(mods::Action::MoveDoneTick(seq)),
        &ENV,
    );
    assert_eq!(app.mods.moves.phase, Phase::Idle);
    let _ = Timer::Notice(0);
}

#[test]
fn a_blocked_move_keeps_what_moved_and_reads_the_status_again() {
    let mut app = app_with_game("/fixture");
    update(&mut app, Action::Mods(mods::Action::Move), &ENV);
    let failure = Failure::engine(
        &engine::parse(json!({"ok":false,"detected":true,"errorCode":"app_management"})).unwrap(),
        0,
    );
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::Moved(Err(Box::new(failure)))),
        &ENV,
    );
    assert_eq!(app.mods.moves.phase, Phase::Failed);
    assert_eq!(mods_effects(&effects), [&mods::Effect::RefreshStatus]);
    assert!(!app.mods.busy());
    // The guide's actions need an idle page.
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::Fix(Fix::ManageApp)),
        &ENV,
    );
    assert_eq!(
        mods_effects(&effects),
        [&mods::Effect::OpenSystem {
            target: "app_management",
            game_path: Some("/fixture".into())
        }]
    );
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::Fix(Fix::Refresh)),
        &ENV,
    );
    assert_eq!(mods_effects(&effects), [&mods::Effect::RefreshStatus]);
    assert_eq!(
        app.mods.moves.phase,
        Phase::Idle,
        "the failure is dismissed"
    );
}

#[test]
fn a_preview_runs_no_effects_and_changes_no_mods() {
    let preview = Env {
        preview: true,
        ..ENV
    };
    let mut app = app_with_game("/fixture");
    let item = app.mods.installed()[0].clone();
    for action in [
        mods::Action::Open,
        mods::Action::Toggle(Box::new(item.clone())),
        mods::Action::Remove(Box::new(item)),
        mods::Action::Add,
        mods::Action::Move,
        mods::Action::Refresh,
        mods::Action::CheckUpdates,
        mods::Action::Import(vec!["a.zip".into()]),
    ] {
        let effects = update(&mut app, Action::Mods(action), &preview);
        assert!(mods_effects(&effects).is_empty());
    }
    assert!(!app.mods.busy());
}

#[test]
fn checking_for_updates_asks_the_catalog_once_and_drops_an_answer_the_catalog_page_replaced() {
    let mut app = app_with_game("/fixture");
    let effects = update(&mut app, Action::Mods(mods::Action::CheckUpdates), &ENV);
    let [mods::Effect::CheckUpdates { seq }] = mods_effects(&effects)[..] else {
        panic!("expected one check")
    };
    let seq = *seq;
    assert!(
        mods_effects(&update(
            &mut app,
            Action::Mods(mods::Action::CheckUpdates),
            &ENV
        ))
        .is_empty()
    );
    // The catalog page loaded its own list first.
    update(
        &mut app,
        Action::Mods(mods::Action::SetCatalog(catalog())),
        &ENV,
    );
    assert!(app.mods.checking.is_none());
    let late = mods::Action::UpdatesChecked {
        seq,
        result: Err("offline".into()),
    };
    update(&mut app, Action::Mods(late), &ENV);
    assert!(!app.mods.catalog_failed);
    let effects = update(&mut app, Action::Mods(mods::Action::CheckUpdates), &ENV);
    let [mods::Effect::CheckUpdates { seq }] = mods_effects(&effects)[..] else {
        panic!()
    };
    let failed = mods::Action::UpdatesChecked {
        seq: *seq,
        result: Err("offline".into()),
    };
    update(&mut app, Action::Mods(failed), &ENV);
    assert!(app.mods.catalog_failed && app.mods.badges.available.is_none());
}

#[test]
fn the_download_can_be_cancelled_and_cancelling_is_not_an_error() {
    let mut app = app_with_game("/fixture");
    let item = Box::new(catalog().remove(0));
    let effects = update(
        &mut app,
        Action::Mods(mods::Action::DownloadFromCatalog {
            slug: item.id.clone(),
            version: item.version.clone(),
            url: item.url.clone(),
        }),
        &ENV,
    );
    let [mods::Effect::Download { request_id, .. }] = mods_effects(&effects)[..] else {
        panic!("expected a download")
    };
    let request_id = request_id.clone();
    assert_eq!(app.mods.download().map(|d| d.id.as_str()), Some("jrp"));
    let effects = update(&mut app, Action::Mods(mods::Action::CancelDownload), &ENV);
    assert_eq!(
        mods_effects(&effects),
        [&mods::Effect::CancelDownload(request_id)]
    );
    assert!(app.mods.cancelling);
    // The download ends with "cancelled": no dialog, the lock is free.
    update(
        &mut app,
        Action::Mods(mods::Action::Downloaded(Err("cancelled".into()))),
        &ENV,
    );
    assert!(app.mods.error.is_none() && !app.mods.busy() && app.mods.download().is_none());
    assert!(!app.mods.cancelling);
}
