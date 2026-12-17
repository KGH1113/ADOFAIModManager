use amm_domain::engine::*;
use serde_json::json;
#[test]
fn validates_untrusted_engine_responses_and_treats_missing_games_as_a_setup_state() {
    let response = parse(json!({"ok":false,"detected":false,"error":"not found"})).unwrap();
    assert!(response.accepted("status") && !response.detected && !response.accepted("install"));
    assert!(parse(json!({"ok":"yes","detected":true})).is_err());
}
#[test]
fn asks_the_native_side_only_whether_the_game_is_running() {
    assert!(parse_running(json!(true)).unwrap());
    assert!(parse_running(json!({"gameRunning":true})).is_err());
}
#[test]
fn does_not_report_success_when_inspection_metadata_is_missing() {
    assert!(
        !parse(json!({"ok":true,"detected":true}))
            .unwrap()
            .has_payload("inspectmod")
    );
}
#[test]
fn defaults_apply_only_to_absent_fields_and_launch_state_catches_invalid_inputs() {
    let mut v = json!({"ok":true,"detected":true,"ignored":null,"error":null,"launch":{"required":true,"state":{},"accounts":[{"id":"1","avatar":null}]}});
    let e = parse(v.clone()).unwrap();
    assert!(
        e.app_mods.is_empty()
            && e.mods.is_empty()
            && e.log.is_empty()
            && !e.game_running
            && !e.umm_update_available
    );
    let l = e.launch.unwrap();
    assert_eq!(l.state, LaunchState::Unknown);
    assert_eq!(l.accounts[0].name(), "1");
    assert!(!l.steam_running && !l.accounts[0].most_recent);
    for key in [
        "gameRunning",
        "log",
        "mods",
        "ummShortcut",
        "status",
        "launch",
        "preset",
        "keyBindings",
        "logText",
    ] {
        let mut bad = v.clone();
        bad[key] = json!(null);
        assert!(parse(bad).is_err(), "{key}");
    }
    v["launch"]["accounts"][0]["avatar"] = json!("https://example.com");
    assert!(parse(v).is_err());
}
#[test]
fn rejects_wrong_shapes_and_out_of_range_integers() {
    for field in [
        json!({"status":[]}),
        json!({"status":{"hookInstalled":null}}),
        json!({"status":{"injectionMethod":"future"}}),
        json!({"ummShortcut":{"keyCode":"","modifiers":1}}),
        json!({"ummShortcut":{"keyCode":"K","modifiers":8}}),
        json!({"preset":[true,true]}),
        json!({"appModsMove":{"moved":0.5,"kept":1}}),
        json!({"appModsMove":{"moved":0,"kept":9007199254740992_u64}}),
    ] {
        let mut v = json!({"ok":true,"detected":true});
        v.as_object_mut()
            .unwrap()
            .extend(field.as_object().unwrap().clone());
        assert!(parse(v).is_err(), "{field}");
    }
    assert!(parse(json!([true, true])).is_err());
}

#[test]
fn rejects_serde_tagged_object_in_place_of_a_string_and_non_nullable_array_fields() {
    for status in [
        json!({"injectionMethod":{"none":null}}),
        json!({"alphaInstalled":null}),
    ] {
        assert!(parse(json!({"ok":true,"detected":true,"status":status})).is_err())
    }
    let mut m = json!({"id":"a","name":"","version":"","path":"","installed":true,"enabled":false,"status":"","managerVersion":null});
    let response = |m: &serde_json::Value| parse(json!({"ok":true,"detected":true,"mods":[m]}));
    assert!(response(&m).unwrap().mods[0].requirements.is_empty());
    m["requirements"] = json!(null);
    assert!(response(&m).is_err());
}

#[test]
fn gateway_distinguishes_schema_payload_and_engine_failure() {
    let response = json!({"ok":false,"detected":false,"errorCode":"access_denied"});
    assert!(parse_for("status", response.clone(), 0).is_ok());
    assert!(
        matches!(parse_for("install",response,2),Err(ResponseError::Failed(f)) if f.at_ms==2&&f.code==amm_domain::game::failure::Code::AccessDenied)
    );
    assert!(matches!(
        parse_for("status", json!({}), 0),
        Err(ResponseError::Schema(_))
    ));
    for action in [
        "ummshortcut",
        "saveummshortcut",
        "inspectmod",
        "jrpkeys",
        "savejrpkeys",
        "preset",
        "savepreset",
    ] {
        assert!(matches!(
            parse_for(action, json!({"ok":true,"detected":true}), 0),
            Err(ResponseError::MissingPayload)
        ));
    }
}
