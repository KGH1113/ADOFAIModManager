//! Debug-only AMM_PREVIEW names match reference screenshot stems (40–43 and 60).
use super::*;
use amm_domain::{
    catalog,
    engine::{AppModsMove, Inspection},
    mods::{
        app_mods::Phase,
        imports::{Archive, Download, Pending},
        state::Game,
    },
};
use serde_json::{Value, json};

const GAME: &str = "/Preview/ADanceOfFireAndIce.app";

/// The catalog's historical-release preview uses the same confirmation host.
pub(super) fn catalog_confirmation(s: &mut Shell, item: &CatalogMod) {
    use amm_domain::onboarding::Recommendation;
    let id = Recommendation::ALL
        .into_iter()
        .map(|r| r.info())
        .find(|r| r.slug == item.id)
        .map_or(item.id.as_str(), |r| r.installed_id);
    let already_installed = s.app.game.mods().iter().any(|m| m.id == id && m.installed);
    s.app.mods.imports.pending = Some(Pending {
        source: Archive::Path("/Preview/mod.zip".into()),
        game_path: s.game_path().unwrap_or(GAME).to_owned(),
        inspection: Inspection {
            id: id.into(),
            name: item.name.clone(),
            version: item.version.clone(),
            already_installed,
        },
    });
}

fn item(id: &str, version: &str) -> Value {
    json!({"id":id,"name":id,"path":format!("/Preview/Mods/{id}"),"version":version,
        "status":"installed","installed":true,"enabled":true})
}
fn bundled(id: &str, version: &str, conflict: bool) -> Value {
    json!({"id":id,"folder":id,"name":id,"version":version,"alreadyInstalled":conflict})
}

pub(crate) fn scene() -> Option<String> {
    let name = std::env::var("AMM_PREVIEW").ok()?;
    let name = name.strip_prefix("mods:").unwrap_or(&name);
    let (group, _) = name.split_once('-')?;
    matches!(group, "40" | "41" | "42" | "43" | "60").then(|| name.to_owned())
}

pub(crate) fn prepare(s: &mut Shell, cx: &mut Context<Shell>) {
    let Some(name) = scene() else {
        return;
    };
    let name = name.as_str();
    let Some((group, state)) = name.split_once('-') else {
        return;
    };
    s.preview = true;
    s.app.onboarding.open = false;
    s.app.ui.page = Page::Mods;
    let mut mods = vec![];
    let mut bundle = vec![];
    let jalib = item("JALib", "1.0.0.46");
    let jrp = item("JipperResourcePack", "1.5.2.0");
    let viewer = item("KeyViewer", "3.6.1");
    let blocker = "KeyboardChatterBlocker";
    match group {
        "40" if matches!(state, "replace" | "success") => mods.push(jrp),
        "41" | "42" => {
            let mut disabled = viewer;
            disabled["enabled"] = json!(false);
            mods = if state == "unknown" {
                vec![item(blocker, "betaX"), jalib]
            } else {
                vec![
                    jalib,
                    jrp,
                    item(blocker, "0.1.1"),
                    disabled,
                    item("Element", "1.6.0"),
                ]
            };
            if state == "requirements" {
                mods[1]["requirements"] = json!([{"id":"JALib","state":"outdated"}]);
            }
        }
        "43" => {
            let empty = matches!(state, "empty" | "running-confirm");
            let editor = bundled("EditorHelper", "2.1.0", false);
            let overlayer = bundled("Overlayer", "3.27.0", false);
            if empty {
                bundle = vec![
                    bundled("AdofaiTweaks", "2.6.4", false),
                    editor,
                    bundled("JALib", "1.0.0.46", false),
                    bundled("KeyViewer", "3.6.1", false),
                    overlayer,
                ];
            } else {
                mods = vec![jalib, jrp, viewer];
                bundle = vec![editor, bundled("JALib", "1.0.0.45", true), overlayer];
            }
            if !matches!(state, "empty" | "mixed" | "running-confirm" | "done") {
                s.app.ui.page = Page::Install;
            }
            if matches!(state, "failed" | "guide" | "details") {
                bundle.remove(0);
            }
            if state == "only-kept" {
                bundle.clear();
            } else if state == "done" {
                mods.extend([item("EditorHelper", "2.1.0"), item("Overlayer", "3.27.0")]);
                bundle.clear();
            }
        }
        "60" => {
            s.app.ui.page = Page::Logs;
        }
        _ => {}
    }
    let data = if state == "missing" {
        json!({"ok":false,"detected":false})
    } else {
        json!({"ok":true,"detected":true,"gameRunning":state.starts_with("running"),
          "status":{"appPath":GAME,"modsPath":"/Preview/Mods","gameRoot":"/Preview","managerInstalled":true,
          "managerVersion":"0.34.2.0","doorstopInstalled":true,"injectionMethod":"doorstop"},
          "launch":{"steamFound":true,"required":true,"state":"set","steamRunning":true},"mods":mods,"appMods":bundle})
    };
    s.installation_status(amm_domain::engine::parse(data).unwrap());
    s.app.mods.game = Game::of(&s.app.game);
    s.app.mods.rebuild_badges();
    if group == "42" {
        if state == "failure" {
            s.app.mods.catalog_failed = true;
        } else {
            let items = catalog::parse_list(json!([
                {"id":1,"slug":"jalib","name":"JALib","version":"1.0.0.45 beta45"},
                {"id":2,"slug":"jrp","name":"JipperResourcePack","version":"1.5.2.0"},
                {"id":3,"slug":"keyboardchatterblocker","name":blocker,"version":"0.1.3"},
                {"id":4,"slug":"element","name":"Element","version":"1.6.0"}
            ]))
            .unwrap();
            if state == "download" {
                s.app.mods.imports.download = Some(Download {
                    id: "keyboardchatterblocker".into(),
                    request_id: "preview".into(),
                });
                s.app.ui.busy = Some("onboarding.mods.loading");
            }
            s.app.mods.set_catalog(items);
        }
    }
    match name {
        "40-error" => s.app.mods.error = Some("invalid_game".into()),
        "42-mismatch" => s.app.mods.error = Some("mods.update.archiveMismatch".into()),
        "40-import" | "40-replace" | "42-confirm" => {
            let update = group == "42";
            s.app.mods.imports.pending = Some(Pending {
                source: Archive::Path("/Preview/mod.zip".into()),
                game_path: GAME.into(),
                inspection: Inspection {
                    id: if update {
                        blocker
                    } else {
                        "JipperResourcePack"
                    }
                    .into(),
                    name: if update {
                        "Keyboard Chatter Blocker"
                    } else {
                        "JipperResourcePack"
                    }
                    .into(),
                    version: if update { "0.1.3" } else { "1.5.2.0" }.into(),
                    already_installed: state == "replace",
                },
            });
        }
        "40-success" => s.app.mods.notice = Some(0),
        "41-more" => s.app.mods.menu = true,
        "41-remove" => s.app.mods.removing = s.app.mods.installed().first().cloned(),
        "43-confirm" | "43-running-confirm" => s.app.mods.moves.confirm_open = true,
        "43-moving" => {
            s.app.mods.moves.phase = Phase::Moving;
            s.app.ui.busy = Some("appMods.moving");
        }
        "43-done" | "43-only-kept" => {
            s.app.mods.moves.phase = Phase::Done;
            s.app.mods.moves.result = Some(AppModsMove {
                moved: if state == "done" { 2 } else { 0 },
                kept: 1,
            });
        }
        "43-failed" | "43-guide" | "43-details" => {
            s.app.mods.moves.phase = Phase::Failed;
            let response = json!({
                "ok":false,"detected":true,"error":"Preview failure",
                "errorCode":"app_management","rolledBack":false,
                "errorPath":"/Preview/ADanceOfFireAndIce.app/Mods"
            });
            s.app.mods.moves.failure =
                amm_effects::engine::mods::checked("moveappmods", Ok(response))
                    .err()
                    .map(|failure| *failure);
            s.app.mods.moves.details_open = state != "failed";
            s.app.mods.details = state == "details";
        }
        _ if group == "60" => crate::views::logs::preview::scene(s, state),
        _ => {}
    }
    cx.notify();
}
