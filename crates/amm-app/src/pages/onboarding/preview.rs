//! AMM_PREVIEW=launch AMM_ONBOARDING=12-jrp-16k. Scenario names mirror the
//! reference matrix. All changes, including retries, live only in memory.
use super::*;
use amm_domain::{
    engine::InstalledMod,
    installation::umm::{Kind, Source},
};
use model::{
    intro::{Control, Mode, Navigation},
    keys::{KeyBindings, KeyEditor, KeyViewerStyle as Style},
    recommendations::Active,
};
use serde_json::{Value, json};

fn installed(data: &mut Value, k: Mod, enabled: bool) {
    let info = k.info();
    let items = data["mods"].as_array_mut().unwrap();
    if !items.iter().any(|m| m["id"] == info.installed_id) {
        items.push(json!({"id":info.installed_id,"name":info.name,"version":"1.0","path":format!("/Preview/Mods/{}",info.installed_id),"status":"installed","installed":true,"enabled":enabled}));
    }
}
/// The mod appears in the shown snapshot, as if the batch had installed it.
fn add_installed(s: &mut Shell, k: Mod, enabled: bool) {
    let info = k.info();
    let Some(status) = s.app.game.status.as_mut() else {
        return;
    };
    if !status.mods.iter().any(|m| m.id == info.installed_id) {
        status.mods.push(InstalledMod {
            id: info.installed_id.into(),
            name: info.name.into(),
            version: "1.0".into(),
            path: format!("/Preview/Mods/{}", info.installed_id),
            status: "installed".into(),
            installed: true,
            enabled,
            manager_version: None,
            home_page: None,
            requirements: vec![],
        });
    }
}
pub(super) fn install(s: &mut Shell, mods: &[Mod], cx: &mut Context<Shell>) {
    for &k in mods {
        add_installed(s, k, true)
    }
    s.onboarding.batch.flow.failed = None;
    s.sync_installation();
    if mods == [Mod::Element] {
        send(s, Event::Next, cx)
    }
    cx.notify()
}
pub(super) fn open_keys(ed: &mut keys::Editor, step: Step) {
    match step {
        Step::ElementKeys => {
            ed.note = Some(KeyEditor::open(
                model::element::SavedKeys::default().merged(),
                ed.note.as_ref(),
            ))
        }
        Step::KeyBindings => {
            ed.jrp = Some(KeyEditor::open(
                KeyBindings {
                    style: Style::Key10,
                    layouts: Default::default(),
                },
                ed.jrp.as_ref(),
            ))
        }
        _ => {
            ed.shortcut.get_or_insert_default();
        }
    }
}
pub(super) fn show(s: &mut Shell, name: &str, cx: &mut Context<Shell>) {
    if !s.preview {
        return;
    }
    let (n, scene) = name.split_once('-').unwrap_or(("01", "welcome"));
    let step = match n {
        "03" => Step::Experience,
        "04" => Step::Alpha,
        "05" => Step::Installation,
        "06" => Step::Ready,
        "07" => Step::ModSettings,
        "08" => Step::Route,
        "09" => Step::Element,
        "10" => Step::ElementKeys,
        "11" => Step::Jrp,
        "12" => Step::KeyBindings,
        "13" => Step::Chatter,
        "14" => Step::Effects,
        "15" => Step::TufIntro,
        "16" => Step::Tuf,
        "17" => Step::More,
        _ => Step::Welcome,
    };
    let item = scene
        .chars()
        .next()
        .and_then(|v| v.to_digit(10))
        .unwrap_or(1)
        .saturating_sub(1) as usize;
    s.onboarding_open = true;
    s.installation.on_manual_continue =
        (step == Step::Installation).then_some(continue_installation);
    let mut data = json!({"ok":true,"detected":true,"bundledVersion":"0.34.2.0","mods":[],
        "status":{"appPath":"/Preview/ADanceOfFireAndIce.app","managerInstalled":true,"managerVersion":"0.34.2.0","doorstopInstalled":true,"injectionMethod":"none"},
        "launch":{"steamFound":true,"required":true,"state":"set","steamRunning":true,"option":"\"/Preview/run.sh\" %command%"}});
    let ob = &mut s.onboarding;
    ob.preview_platform = Some(if scene.contains("linux") || scene == "proton" {
        Platform::Linux
    } else if scene.starts_with("windows") {
        Platform::Windows
    } else {
        Platform::Macos
    });
    ob.flow.step = step;
    ob.flow.ready_back = if scene == "ready-returning" {
        Step::Experience
    } else {
        Step::Installation
    };
    ob.flow.route = match step {
        Step::Jrp | Step::KeyBindings | Step::Chatter | Step::Effects => Some(Route::Jrp),
        Step::TufIntro | Step::Tuf | Step::More => Some(match scene {
            "more-jrp" => Route::Jrp,
            "more-element" | "more-installed" => Route::Element,
            _ => Route::Skip,
        }),
        _ => None,
    };
    ob.language = n == "02";
    if matches!(
        scene,
        "ready-returning" | "install" | "windows" | "accounts" | "quit"
    ) || matches!(n, "01" | "02" | "03" | "04")
    {
        data["status"]["managerInstalled"] = json!(false);
        data["status"]["doorstopInstalled"] = json!(false);
        data["launch"]["state"] = json!("missing");
    }
    if scene == "running" {
        data["gameRunning"] = json!(true)
    }
    if matches!(
        scene,
        "option" | "kept" | "update" | "manual" | "manual-seen" | "ready-option" | "ready-update"
    ) {
        data["launch"]["state"] = json!("missing")
    }
    if scene == "kept" {
        data["status"]["assemblyPatchKept"] = json!(true)
    }
    if scene.starts_with("windows") {
        data["launch"]["required"] = json!(false)
    }
    if scene == "proton" {
        data["launch"]["proton"] = json!(true)
    }
    if matches!(scene, "update" | "ready-update") {
        data["ummUpdateAvailable"] = json!(true);
        data["status"]["managerVersion"] = json!("0.32.5.0");
        data["status"]["injectionMethod"] = json!("assembly");
        data["status"]["doorstopInstalled"] = json!(false);
    }
    if scene == "missing" {
        data = json!({"ok":false,"detected":false,"mods":[]})
    }
    if scene == "accounts" {
        data["launch"]["accounts"] = json!([{"id":"111","accountName":"planet","personaName":"Planet","hasGame":true,"mostRecent":true},{"id":"222","accountName":"planet2","personaName":"Planet 2"}]);
        data["launch"]["accountAmbiguous"] = json!(true);
        data["launch"]["reason"] = json!("steam_account_ambiguous");
    }
    if scene.starts_with("manual") {
        data["launch"]["reason"] = json!("steam_option_conflict");
        ob.manual_seen = true;
    }
    if step == Step::Alpha {
        ob.alpha.active = item.min(4);
        if scene == "ready" {
            data["status"]["alphaInstalled"] = json!(true)
        }
    }
    if matches!(
        step,
        Step::ModSettings | Step::KeyBindings | Step::ElementKeys
    ) {
        let ed = &mut ob.keys;
        if step == Step::KeyBindings {
            installed(&mut data, Mod::Jrp, true)
        }
        if !matches!(scene, "loading" | "error") {
            open_keys(ed, step)
        }
        ed.failed = scene == "error";
        if step == Step::ModSettings {
            ed.recording = scene == "recording";
            if scene == "saved" {
                ed.shortcut = Some(model::keys::UmmShortcut {
                    key_code: "K".into(),
                    modifiers: 3,
                });
                ed.notice = Some("onboarding.shortcut.saved")
            }
        } else {
            let style = match scene.rsplit('-').next().unwrap_or_default() {
                "4k" => Style::Key4,
                "8k" => Style::Key8,
                "10k" => Style::Key10,
                "12k" => Style::Key12,
                _ => Style::Key16,
            };
            if let Some(n) = &mut ed.note {
                n.style(style)
            }
            if let Some(j) = &mut ed.jrp {
                j.style(style);
                if scene == "hover" {
                    j.hovered = Some(0)
                }
            }
            if matches!(scene, "listening" | "unsupported" | "bound" | "save-failed") {
                ed.select(step, 0)
            }
            if matches!(scene, "bound" | "save-failed") {
                ed.bind(step, "KeyA", Platform::Macos)
            }
            if scene == "unsupported" {
                ed.bind(step, "F19", Platform::Macos)
            }
            if scene == "save-failed"
                && let Some(j) = &mut ed.jrp
            {
                j.save_failed = true
            }
        }
    }
    if step == Step::TufIntro {
        for _ in 0..item.min(4) {
            ob.tuf.intro.navigate(Navigation::Next, false, false);
        }
        let mode = if scene.ends_with("quantum") {
            Mode::Quantum
        } else if scene.ends_with("other") {
            Mode::Other
        } else {
            Mode::Main
        };
        ob.tuf.intro.difficulty.change(Control::Mode(mode), false);
    }
    if step == Step::Element {
        ob.tour.active = item.min(4)
    }
    if step == Step::Effects {
        ob.tour.split = match scene {
            "before" => 100,
            "after" => 0,
            _ => 50,
        }
    }
    ob.details = scene == "settings";
    let k = match step {
        Step::Jrp => Mod::Jrp,
        Step::Chatter => Mod::Chatter,
        Step::Effects => Mod::Effects,
        Step::Tuf => Mod::Tuf,
        _ => Mod::Element,
    };
    if matches!(
        step,
        Step::Element | Step::Jrp | Step::Chatter | Step::Effects | Step::Tuf | Step::More
    ) {
        match scene {
            "installed" | "disabled" => installed(&mut data, k, scene != "disabled"),
            "more-installed" | "more-element" => installed(&mut data, Mod::Element, true),
            "all" => {
                let mods = if step == Step::More {
                    Route::Skip.more(false)
                } else {
                    &Mod::TUF
                };
                for &key in mods {
                    installed(&mut data, key, true)
                }
            }
            "retry" | "failed" => {
                ob.batch.flow.failed = Some(if step == Step::Tuf {
                    installed(&mut data, Mod::Tuf, true);
                    Mod::TufLite
                } else {
                    k
                });
                if scene == "failed" {
                    ob.batch.error = Some(("operation.failed", "Preview failure".into()));
                    ob.batch.details = true
                }
            }
            "progress" => {
                ob.batch.flow.batch = step == Step::Tuf;
                ob.batch.flow.active = Some(Active {
                    key: k,
                    name: if k == Mod::Jrp {
                        "JALib"
                    } else {
                        k.info().name
                    },
                });
                s.busy = Some("onboarding.recommend.installing");
            }
            _ => {}
        }
    }
    s.installation_status(amm_domain::engine::parse(data).unwrap());
    match scene {
        "accounts" | "quit" => s.start_umm(Source::Page, Kind::Install, false, cx),
        "manual" => s
            .installation
            .manager
            .update
            .open_manual(Some("steam_option_conflict")),
        "steam-return" => s.installation.manager.update.steam_not_back = true,
        _ => {}
    }
    cx.notify();
}
