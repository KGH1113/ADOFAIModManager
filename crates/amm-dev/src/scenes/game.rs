//! Scenes of the install page and the launch button (`AMM_PREVIEW=installation:26-accounts`,
//! `launch`): they put `app.game` in the state a real run would reach, from the snapshots of
//! `amm_domain::game::fixture`. Every other scene starts from the snapshot of its own name too,
//! when it has not loaded the game itself.
use super::Scene;
use amm_domain::{
    Page, Platform,
    game::{
        failure::Failure,
        fixture::snapshot,
        umm::{Job, Kind, Phase, Source, Step},
    },
};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

/// `AMM_PREVIEW` names an install or launch scene.
pub fn enabled(preview: &str) -> bool {
    preview == "launch" || preview.starts_with("installation:")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn failure(code: &str) -> Failure {
    let at = chrono::Local::now().timestamp_millis() as u64;
    if matches!(code, "engine_timeout" | "elevation_cancelled") {
        return Failure::desktop(&format!("{code}: Preview failure"), at);
    }
    let managed = "/Preview/ADanceOfFireAndIce.app/Contents/Resources/Data/Managed";
    let file = if code == "game_files_invalid" {
        "UnityEngine.CoreModule.dll"
    } else {
        "UnityModManager/0Harmony.dll"
    };
    let raw = json!({"ok":false,"detected":true,"errorCode":code,"error":"Preview failure",
        "errorPath":format!("{managed}/{file}"), "rolledBack":true,
        "errorDetail":format!("UnauthorizedAccessException: Access to the path '{managed}/{file}' is denied."),
        "drive":"/","freeBytes":2200000,"requiredBytes":10300000});
    Failure::engine(&amm_domain::engine::parse(raw).unwrap(), at)
}

/// The install snapshot `AMM_PREVIEW` names, for a scene that has not loaded the game.
pub fn install(scene: &mut Scene, preview: &str) {
    let app = &mut scene.app;
    let name = preview.trim_start_matches("installation:");
    app.game
        .replace(amm_domain::engine::parse(snapshot(name)).unwrap());
    if name == "20-load-error" {
        app.game.status_error = Some("engine_timeout".into());
    }
    if name == "27-complete" {
        app.game.show_notice("operation.complete");
    }
    if name.starts_with("33-") {
        app.ui.page = Page::Mods;
    }
    scene.seed.game_platform = Some(if name.ends_with("linux") || name == "23-linux-proton" {
        Platform::Linux
    } else if name.ends_with("windows") || matches!(name, "32-details" | "32-install-guide") {
        Platform::Windows
    } else {
        Platform::Macos
    });
    let m = &mut app.game;
    match name {
        "22-restore-note" | "23-linux-proton" | "24-steam-return" | "27-complete" => {
            m.umm.completed = Some(Kind::Install);
            m.umm.restore_inexact = matches!(name, "22-restore-note" | "23-linux-proton");
            m.umm.steam_not_back = name == "24-steam-return";
        }
        "25-more" => m.menu = true,
        "25-remove" => m.confirm = Some(Job::Remove),
        "25-restore" => m.confirm = Some(Job::Restore),
        "26-accounts" | "26-selected" | "26-quit" | "28-still-open" | "27-quit" | "27-install"
        | "27-relaunch" => {
            use amm_domain::game::umm::Effect;
            let mut next = m.start_umm(Source::Page, Kind::Install, false);
            if name == "26-selected" {
                m.account = Some("2".into());
            }
            if matches!(next, Some(Effect::CheckSteam)) {
                next = m.steam_checked(Some(true));
                if matches!(next, Some(Effect::Load { .. })) {
                    m.umm_loaded(m.status.clone());
                }
            }
            if name.starts_with("27-") || name == "28-still-open" {
                m.quit_steam();
                m.quit_sent(0);
                if name == "28-still-open" {
                    m.quit_poll(Some(true), 30_000);
                } else {
                    m.umm.step = Some(match name {
                        "27-quit" => Step::Quit,
                        "27-install" => Step::Install,
                        _ => Step::Relaunch,
                    });
                }
            }
        }
        "28-skipped" => m.umm.open_manual(None),
        name if name.starts_with("29-") => m.umm.open_manual(Some(&name[3..].replace('-', "_"))),
        name if name.starts_with("30-popover") => m.prompt.popover = true,
        name if name.starts_with("30-dialog") => m.prompt.confirm = true,
        "31-starting" | "31-steam" => {
            m.launch.start(
                m.path().map(str::to_owned),
                Some(name == "31-starting"),
                now(),
            );
        }
        "31-failed" => m.launch.failed(),
        "32-game-running-windows" => {}
        name if name.starts_with("32-") || name == "33-failed" => {
            let code = match name {
                "32-details" => "controlled_folder_access",
                "32-install-guide" | "33-failed" => "access_denied",
                _ => name[3..].rsplit_once('-').unwrap_or(("unknown", "")).0,
            }
            .replace('-', "_");
            let source = if name == "33-failed" {
                Source::Toast
            } else {
                Source::Page
            };
            m.start_umm(
                source,
                if name == "32-install-guide" {
                    Kind::Install
                } else {
                    Kind::Update
                },
                false,
            );
            if m.umm.starting {
                m.steam_checked(Some(false));
            }
            m.umm_result(Err(Box::new(failure(&code))));
            m.details = name == "32-details";
        }
        "33-updating" => {
            m.umm.phase = Phase::Updating;
            app.ui.busy = Some("umm.update.running");
        }
        "33-done" => m.umm.phase = Phase::Done,
        _ => {}
    }
}
