use super::{
    State,
    actions::{checked, message},
};
use amm_domain::{
    catalog,
    engine::Inspection,
    installation::{Code, failure::FileState},
    mods::imports::Effect,
};
use amm_effects::engine::{Action, EngineRequest};
use serde_json::{Value, json};

#[test]
fn bundle_mods_path_has_one_separator_after_the_app() {
    for suffix in ["", "/", "//"] {
        let app = format!("/Games/A Dance of Fire and Ice/ADanceOfFireAndIce.app{suffix}");
        assert_eq!(
            super::dialogs::bundle_mods_path(&app),
            "/Games/A Dance of Fire and Ice/ADanceOfFireAndIce.app/Mods"
        );
    }
}

fn game(path: &str) -> Value {
    json!({
        "ok": true, "detected": true, "status":{"appPath":path},
        "mods":[
            {"id":"JipperResourcePack","name":"JRP","version":"1.0","path":"mods/JRP",
              "installed":true,"enabled":false,"status":"installed"},
            {"id":"Removed","name":"Removed","version":"1.0","path":"backup/Removed",
              "installed":false,"enabled":false,"status":"uninstalled"}
        ],
        "appMods":[{"folder":"JRP","id":"JipperResourcePack","name":"JRP","version":"0.9","alreadyInstalled":true}]
    })
}

fn typed(value: Value) -> Option<amm_domain::engine::EngineResponse> {
    amm_domain::engine::parse(value).ok()
}

fn checked_update(state: &mut State) -> amm_domain::installation::Manager {
    state.sync_game(&typed(game("/fixture")));
    state.set_catalog(
        catalog::parse_list(json!([
            {"id":1,"slug":"jrp","name":"JipperResourcePack","version":"2.0"}
        ]))
        .unwrap(),
    );
    let mut manager = state.manager();
    let current = state.installed()[0].clone();
    let effect = state.imports.from_catalog(
        &mut manager,
        &state.catalog.as_ref().unwrap()[0],
        Some(&current),
        "request".into(),
    );
    assert!(matches!(effect, Some(Effect::Download { .. })));
    let Some(Effect::Inspect(args)) = state.imports.downloaded("unique-token".into()) else {
        panic!("expected inspection")
    };
    let request: EngineRequest = serde_json::from_value(args).unwrap();
    assert!(matches!(request.action, Action::Inspectmod));
    assert_eq!(request.download_token.as_deref(), Some("unique-token"));
    assert!(request.zip_path.is_none());
    manager
}

fn inspection(id: &str, version: &str) -> Inspection {
    checked(
        "inspectmod",
        Ok(json!({"ok":true,"detected":true,"modInspection":{
            "id":id,"name":id,"version":version,"alreadyInstalled":true
        }})),
    )
    .unwrap()
    .mod_inspection
    .unwrap()
}

#[test]
fn game_changes_clear_unrelated_move_and_remove_prompts_but_retain_inspected_target() {
    let mut state = State::default();
    let mut manager = checked_update(&mut state);
    assert_eq!(state.installed().len(), 1);
    assert!(!state.installed()[0].enabled);
    state
        .imports
        .inspected(&mut manager, inspection("JipperResourcePack", "2.0"), true);
    assert!(state.modal());
    state.removing = Some(state.installed()[0].clone());
    state.moves.confirm_open = true;
    state.sync_game(&typed(game("/selected-later")));
    assert!(state.removing.is_none() && !state.moves.confirm_open);
    let Some(Effect::Install(args)) = state.imports.confirm(&mut state.manager()) else {
        panic!("expected installation")
    };
    let request: EngineRequest = serde_json::from_value(args).unwrap();
    assert!(matches!(request.action, Action::Installmod));
    assert_eq!(request.game_path.as_deref(), Some("/fixture"));
    assert_eq!(request.download_token.as_deref(), Some("unique-token"));
}

#[test]
fn invalid_updates_are_discarded_before_reporting_the_mismatch() {
    for (id, version) in [
        ("Different", "2.0"),
        ("JipperResourcePack", "1.0"),
        ("JipperResourcePack", "nightly"),
    ] {
        let mut state = State::default();
        let mut manager = checked_update(&mut state);
        let effect = state
            .imports
            .inspected(&mut manager, inspection(id, version), true);
        assert_eq!(effect, Some(Effect::Discard("unique-token".into())));
        assert!(manager.operations.busy());
        state.imports.discarded(&mut manager);
        assert!(!state.modal());
        assert_eq!(
            manager.operations.error_key(),
            Some("mods.update.archiveMismatch")
        );
    }
}

#[test]
fn missing_inspection_and_transport_failures_never_pass_as_success() {
    let invalid = checked("inspectmod", Ok(json!({"ok":true,"detected":true}))).unwrap_err();
    assert_eq!(message(&invalid), "operation.failed");
    let timeout = checked("installmod", Err("engine_timeout: example".into())).unwrap_err();
    assert_eq!(message(&timeout), "umm.failure.engine_timeout.reason");
    let failed = checked(
        "moveappmods",
        Ok(json!({
            "ok":false,"detected":true,"errorCode":"app_management","errorDetail":"blocked",
            "errorPath":"/fixture/Mods","rolledBack":false
        })),
    )
    .unwrap_err();
    assert_eq!(failed.code, Code::AppManagement);
    assert_eq!(failed.state, FileState::Partial);
    assert_eq!(failed.path.as_deref(), Some("/fixture/Mods"));
    assert_eq!(failed.detail.as_deref(), Some("blocked"));
}
