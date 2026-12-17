use amm_domain::{
    Platform::*,
    engine,
    engine::{AppMod, InjectionMethod},
    game::{
        failure::{Action::*, Code, Failure, FileState, format_bytes, short_version},
        installation::*,
    },
};
use serde_json::{Value, json};
fn game(status: Value) -> Installation {
    engine::parse(json!({"ok":true,"detected":true,"status":status}))
        .unwrap()
        .into()
}
fn failure(code: &str, rollback: Option<bool>) -> Failure {
    let r=engine::parse(json!({"ok":false,"detected":true,"error":"Access denied","errorCode":code,"errorPath":"/game/Managed/UnityModManager/0Harmony.dll","errorDetail":"UnauthorizedAccessException: Access denied","rolledBack":rollback,"drive":"D:\\","freeBytes":2200000,"requiredBytes":10300000})).unwrap();
    Failure::engine(&r, 10)
}
#[test]
fn reads_the_mods_inside_the_macos_app_bundle_and_what_moving_them_did() {
    let e = game(json!({"managerInstalled":true}));
    assert!(e.app_mods.is_empty() && e.app_mods_move.is_none());
    let moved:Installation=engine::parse(json!({"ok":true,"detected":true,"appMods":[{"folder":"JALib","id":"JALib","name":"JALib","version":"1.0.0.45","alreadyInstalled":true}],"appModsMove":{"moved":2,"kept":1}})).unwrap().into();
    assert_eq!(
        moved.app_mods,
        [AppMod {
            folder: "JALib".into(),
            id: "JALib".into(),
            name: "JALib".into(),
            version: "1.0.0.45".into(),
            already_installed: true
        }]
    );
    assert_eq!(moved.app_mods_move, Some(AppModsMove { moved: 2, kept: 1 }));
}
#[test]
fn treats_an_active_doorstop_deployment_as_installed() {
    let g = game(
        json!({"injectionMethod":"doorstop","hookInstalled":false,"managerInstalled":true,"managerVersion":"0.33.3.0"}),
    );
    assert!(g.installed && g.injection == InjectionMethod::Doorstop);
    assert_eq!(g.version.as_deref(), Some("0.33.3.0"));
}
#[test]
fn keeps_a_disabled_doorstop_or_a_bepinex_doorstop_uninstalled() {
    let g = game(json!({"injectionMethod":"none","hookInstalled":false,"managerInstalled":true}));
    assert!(!g.installed && g.injection == InjectionMethod::None);
}
#[test]
fn reports_both_injection_methods_and_still_requires_the_manager_files() {
    let g = game(json!({"injectionMethod":"both","hookInstalled":true,"managerInstalled":true}));
    assert!(g.installed && g.injection == InjectionMethod::Both);
    let g = game(json!({"injectionMethod":"doorstop","managerInstalled":false}));
    assert!(!g.installed && g.injection == InjectionMethod::Doorstop);
}
#[test]
fn falls_back_to_the_assembly_hook_when_an_older_engine_omits_the_injection_method() {
    let g = game(json!({"hookInstalled":true,"managerInstalled":true}));
    assert!(g.installed && g.injection == InjectionMethod::Assembly);
    assert!(!game(json!({"hookInstalled":false,"managerInstalled":true})).installed);
}
#[test]
fn offers_a_umm_update_only_for_an_installed_umm_the_engine_marks_as_outdated() {
    let get = |method: &str, available| -> Installation {
        engine::parse(json!({"ok":true,"detected":true,"ummUpdateAvailable":available,"bundledVersion":"0.33.5.0","status":{"injectionMethod":method,"managerInstalled":true,"managerVersion":"0.32.5.0"}})).unwrap().into()
    };
    let g = get("assembly", true);
    assert!(g.update_available);
    assert_eq!(g.update_description(), "0.32.5 → 0.33.5");
    assert!(!get("assembly", false).update_available && !get("none", true).update_available);
}
#[test]
fn shows_only_the_new_version_when_the_installed_one_is_unknown_or_the_same() {
    for current in [Some("unreadable"), None, Some("0.33.5.0")] {
        assert_eq!(describe_update(current, Some("0.33.5.0")), "0.33.5")
    }
}
#[test]
fn finds_nothing_of_the_persons_own_in_amms_values_alone() {
    for s in [
        None,
        Some(r#"WINEDLLOVERRIDES="winhttp=n,b" %command%"#),
        Some(r#""/home/p/.steam/steam/steamapps/common/A Dance of Fire and Ice/run.sh" %command%"#),
    ] {
        assert!(!keeps_own_options(s))
    }
}
#[test]
fn finds_options_the_person_added_around_amms_value() {
    for s in [
        r#"WINEDLLOVERRIDES="winhttp=n,b" gamemoderun %command%"#,
        r#""/games/ADOFAI/run.sh" %command% -force-glcore"#,
    ] {
        assert!(keeps_own_options(Some(s)))
    }
}
#[test]
fn keeps_the_engines_code_path_and_what_happened_to_the_changed_files() {
    let f = failure("access_denied", Some(true));
    assert_eq!(f.code, Code::AccessDenied);
    assert_eq!(
        f.path.as_deref(),
        Some("/game/Managed/UnityModManager/0Harmony.dll")
    );
    assert_eq!(
        f.detail.as_deref(),
        Some("UnauthorizedAccessException: Access denied")
    );
    assert_eq!(f.state, FileState::Restored);
    assert_eq!(
        failure("access_denied", Some(false)).state,
        FileState::Partial
    );
    assert_eq!(
        failure("game_files_invalid", None).state,
        FileState::Unchanged
    );
    assert_eq!(failure("something_new", None).code, Code::Unknown);
}
#[test]
fn reads_the_desktop_process_codes_that_arrive_before_the_engine_answers() {
    for (s, c) in [
        ("engine_timeout: timeout", Code::EngineTimeout),
        ("engine_missing: missing", Code::AppFilesMissing),
        ("engine_start_failed: denied", Code::AppFilesMissing),
        ("elevation_cancelled: cancelled", Code::ElevationCancelled),
        ("game_running", Code::GameRunning),
        ("boom", Code::Unknown),
    ] {
        let f = Failure::desktop(s, 45);
        assert_eq!(f.code, c);
        assert_eq!(f.detail.as_deref(), Some(s));
        assert_eq!(
            f.state,
            if c == Code::ElevationCancelled {
                FileState::Unchanged
            } else {
                FileState::Unknown
            }
        );
    }
}
#[test]
fn offers_the_fix_that_suits_each_platform_with_the_main_action_last() {
    let f = failure("access_denied", Some(true));
    assert_eq!(f.guide(Windows).actions, [Retry, Elevated]);
    assert_eq!(f.guide(Macos).actions, [Retry, OpenGameFolder]);
    assert_eq!(f.guide(Macos).key, "umm.failure.access_denied_macos");
    assert_eq!(f.guide(Linux).key, "umm.failure.access_denied_linux");
    assert_eq!(
        failure("app_management", None).guide(Macos).actions,
        [ManageApp]
    );
    assert_eq!(
        failure("game_files_invalid", None).guide(Windows).actions,
        [Retry, SteamVerify]
    );
}
#[test]
fn names_the_drive_and_the_space_it_needs_when_the_engine_measured_them() {
    let mut f = failure("disk_full", Some(true));
    let g = f.guide(Windows);
    assert_eq!(g.reason_key, "umm.failure.disk_full.reason");
    assert_eq!(
        g.values,
        [
            ("drive", "D:\\".into()),
            ("free", "2.1MB".into()),
            ("required", "9.8MB".into())
        ]
        .into()
    );
    f.free_bytes = None;
    assert_eq!(
        f.guide(Windows).reason_key,
        "umm.failure.disk_full.reasonPlain"
    );
    assert_eq!(format_bytes(512.), "1KB");
}
#[test]
fn has_every_guides_text_in_every_language() {
    let keys = include_str!("../data/umm-common-keys.txt")
        .lines()
        .collect::<std::collections::HashSet<_>>();
    for code in [
        "controlled_folder_access",
        "access_denied",
        "app_management",
        "file_in_use",
        "disk_full",
        "game_not_found",
        "game_files_invalid",
        "app_files_missing",
        "launch_unverified",
        "engine_timeout",
        "elevation_cancelled",
        "unknown",
        "steam_running",
        "loader_conflict",
    ] {
        for platform in [Windows, Macos, Linux] {
            let mut f = failure(code, None);
            if code == "engine_timeout" || code == "elevation_cancelled" {
                f = Failure::desktop(&format!("{code}: test"), 0)
            }
            let g = f.guide(platform);
            let mut needed = vec![
                format!("{}.title", g.key),
                format!("{}.toast", g.key),
                g.reason_key,
            ];
            needed.extend((1..=g.steps).map(|i| format!("{}.step{i}", g.key)));
            needed.extend(g.actions.iter().map(|a| a.key().into()));
            for k in needed {
                assert!(keys.contains(k.as_str()), "{k}");
            }
            assert!(!keys.contains(format!("{}.step{}", g.key, g.steps + 1).as_str()));
        }
    }
}
#[test]
fn drops_the_trailing_revision_from_four_part_versions() {
    for (input, result) in [
        ("0.32.5.0", "0.32.5"),
        ("1.0.0.0", "1.0.0"),
        ("0.33.5", "0.33.5"),
        ("unreadable", "unreadable"),
    ] {
        assert_eq!(short_version(Some(input)), result)
    }
    assert_eq!(short_version(None), "");
}
#[test]
fn shows_copies_and_reveals_the_exact_game_path_s() {
    for path in [
        "/Users/player/Library/Application Support/Steam/steamapps/common/A Dance of Fire and Ice/ADanceOfFireAndIce.app",
        r"D:\SteamLibrary\steamapps\common\A Dance of Fire and Ice",
    ] {
        assert_eq!(
            game(json!({"appPath":path})).game_path.as_deref(),
            Some(path)
        );
    }
}
