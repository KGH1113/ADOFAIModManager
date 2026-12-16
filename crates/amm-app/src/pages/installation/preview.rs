//! Debug preview effects are isolated from the engine and system link handlers.
use super::flow::now;
use crate::{pages::Page, shell::Shell};
use amm_domain::engine::{InjectionMethod, LaunchOptionResult, LaunchState};
use amm_domain::{
    Platform,
    installation::{
        Action, Failure, Installation,
        umm::{Effect, Kind, Phase, Source, Step},
    },
};
use gpui::Context;
use serde_json::{Value, json};

pub(crate) fn preview_enabled() -> bool {
    cfg!(debug_assertions)
        && std::env::var("AMM_PREVIEW")
            .is_ok_and(|p| p == "launch" || p.starts_with("installation:"))
}

fn mock_data() -> Value {
    json!({"ok":true,"detected":true,"bundledVersion":"0.34.2.0",
        "status":{"appPath":"/Preview/ADanceOfFireAndIce.app","managerInstalled":true,"managerVersion":"0.34.2.0","doorstopInstalled":true,"hasBackup":true,"injectionMethod":"none"},
        "launch":{"steamFound":true,"required":true,"state":"missing","steamRunning":true,"option":"\"/Preview/run.sh\" %command%"}})
}

// PNG rasterization of create-mock-api.ts PREVIEW_AVATAR. Never use local account data.
const AVATAR: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAAXNSR0IArs4c6QAAADhlWElmTU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAAAqACAAQAAAABAAAAQKADAAQAAAABAAAAQAAAAABlmWCKAAADZ0lEQVR4Ae2a3UsUYRTGz2a0m6KVLVsUlsamS0p7U9DHhREkokQXUTf+Cf1d3QRedGGIQeRFH1A3hsZiUpYUtWxphrYb2TbP4EAsss45e870wsxzI+rOM+f85rxfZzZVHLtTpxhrT4xz91NPACQVEHMCyRCIeQFQUgFJBcScQDIEYl4AySS4N8oK6Ow6SP2DZ6mn9xQdzuZof0eHf/ufGxv0tVKmleW3tLjwin6sr0UWViqK02Bn1wG6fHWU+s8MUSrVfNqp1//Q4ut5evJo2gPx3RyEeQX0nS7Q6I3btC+dDpUMAA14VdKXH6Dp+/fo3ZtSqOukH2r+OKSu29cVz1+k67cmQif/7+0ADNfCw1JmAPDkh6+N7VryzZJDNcADXlYyAYAxj7LfbbyHSQoe8IKnhUwAYMILO+bDJAUveFpIHYC/1HmzvbawgsBbW+oAsM5rlH5jovCEt7bUAWCTYyULb3UA2OFZycJbHUCwvbWAYOGtDsAicUtPdQA42FjJwlsdAE51VrLwVgeAI62VLLzVAeA8jyOttvxjsuetLXUAaGbgPK8teFo0StQBIHE0M37VamoM4AVPC5kAQCcHzQyNoQAPeFl1h0wA4EmhkzP78EFLEJA8PCy7QqYtsbkXz2h9bZXVEgvKHGUfRUss9k3RSAAETzW2bfEAgIs/zSZBF5PdKaYEwE5U4vS32FeA+j4gmztC+cIQHT/RS4e6s5Rpb6e2NtlttrZ+U3Vzk1a/Vejjh2VaKs1TpfxFtUDVlkEkfOnKCB3rOakaYKPZp5X39PTxjA+k8X+S31sGgHb18Mg4Fc9dkNxffM3cy+c0OzPV0lYbN5fV5nbY6UyGxm9O+O/7xZkILwTwbq8DPTV5l2rVqtCF5N8QwZP/X8kH2eI9AWJo5UWMeBVA2Vu8qAiSC/sTMSAWqUQAMOFFPeabJYhYEJNEIgCY7V2TNCY2gGzuqPlSJ4GL5Rd7EK7YAPKFQe49Ivs8NmBcsQFIxxo3MMnnJbGxAWB766oksbEBYG/vqiSxsQG4mrw0LjYAnM5clSQ2NgAcTV2VJDY2AJzLXZUkNjaApdKCq/n7DRNucGwAlfJnQlPCNSEmSbeIDQCJoyPjmqQxiQBgrKEj44oQi2T8I34RAFyIdpTFV1bgzRFiQCxS/QU4NyXcvWukSQAAAABJRU5ErkJggg==";

fn scene() -> String {
    std::env::var("AMM_PREVIEW")
        .unwrap_or_default()
        .trim_start_matches("installation:")
        .to_owned()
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
pub(super) fn mock_snapshot(name: &str) -> Value {
    if name.starts_with("20-") {
        return json!({"ok":false,"detected":false});
    }
    let mut data = mock_data();
    let windows = name.ends_with("windows")
        || name.starts_with("25-")
        || matches!(name, "32-install-guide" | "32-details");
    let uninstalled = name.starts_with("21-")
        || name.starts_with("26-")
        || matches!(
            name,
            "27-quit" | "27-install" | "28-still-open" | "32-install-guide"
        );
    let kept = matches!(name, "23-patch-kept" | "29-kept" | "33-kept");
    let outdated =
        kept || matches!(
            name,
            "23-update"
                | "23-update-windows"
                | "33-offer"
                | "33-running"
                | "33-failed"
                | "33-updating"
        ) || name.starts_with("32-") && !uninstalled;
    let ambiguous = name.ends_with("unknown")
        || matches!(
            name,
            "26-accounts" | "26-selected" | "29-steam-account-ambiguous"
        );
    let missing = uninstalled
        || kept
        || outdated
        || name.starts_with("24-")
        || name.starts_with("29-")
        || name.starts_with("30-")
        || matches!(name, "launch" | "28-skipped" | "33-option");
    if name == "long-path" {
        let library = "Library/Application Support/Steam/steamapps/common/A Dance of Fire and Ice";
        data["status"]["appPath"] = json!(format!(
            "/Preview/{library}/{library}/ADanceOfFireAndIce.app"
        ));
    }
    data["status"]["managerInstalled"] = json!(!uninstalled);
    data["status"]["doorstopInstalled"] = json!(!uninstalled && !outdated || kept);
    data["status"]["assemblyPatchKept"] = json!(kept);
    data["status"]["injectionMethod"] = json!(if name == "22-both" {
        "both"
    } else if outdated {
        "assembly"
    } else {
        "none"
    });
    if name == "22-config" {
        data["status"]["warning"] = json!("Config.xml");
    }
    if outdated && !kept {
        data["status"]["managerVersion"] = json!("0.32.5.0");
    }
    data["ummUpdateAvailable"] = json!(outdated);
    data["gameRunning"] = json!(matches!(
        name,
        "22-running" | "31-running" | "32-game-running-windows" | "33-running"
    ));
    let launch = &mut data["launch"];
    launch["required"] = json!(!windows);
    launch["state"] = json!(if windows {
        "notRequired"
    } else if ambiguous || name == "24-manual" {
        "unknown"
    } else if missing && name != "24-steam-return" {
        "missing"
    } else {
        "set"
    });
    launch["steamRunning"] = json!(!matches!(name, "24-closed" | "31-steam"));
    if name == "23-linux-proton" {
        launch["proton"] = json!(true);
    }
    if ambiguous {
        launch["accountAmbiguous"] = json!(true);
        launch["reason"] = json!("steam_account_ambiguous");
        launch["accounts"] = json!([
            {"id":"1","personaName":"Planet","accountName":"planet","avatar":AVATAR,"hasGame":true},
            {"id":"2","personaName":"Planet 2","accountName":"planet2","hasGame":false}
        ]);
    }
    if let Some(reason) = name.strip_prefix("29-") {
        launch["reason"] = json!(reason.replace('-', "_"));
        if reason == "steam-option-conflict" {
            launch["current"] = json!("loader %command%");
        }
    }
    if name == "24-manual" {
        launch["reason"] = json!("steam_config_unreadable");
    }
    data
}

impl Shell {
    pub(crate) fn preview_installation(&mut self, cx: &mut Context<Self>) {
        if self.app.game.loaded() {
            self.app.game.status_error = None;
            return;
        }
        let key = scene();
        let name = key.as_str();
        self.installation_status(amm_domain::engine::parse(mock_snapshot(name)).unwrap());
        if name == "20-load-error" {
            self.app.game.status_error = Some("engine_timeout".into());
        }
        if name == "27-complete" {
            self.umm_notice("operation.complete", cx);
        }
        if name.starts_with("33-") {
            self.page = Page::Mods;
        }
        let state = &mut self.installation;
        state.platform = Some(if name.ends_with("linux") || name == "23-linux-proton" {
            Platform::Linux
        } else if name.ends_with("windows") || matches!(name, "32-details" | "32-install-guide") {
            Platform::Windows
        } else {
            Platform::Macos
        });
        let m = &mut state.manager;
        match name {
            "22-restore-note" | "23-linux-proton" | "24-steam-return" | "27-complete" => {
                m.update.completed = Some(Kind::Install);
                m.update.restore_inexact = matches!(name, "22-restore-note" | "23-linux-proton");
                m.update.steam_not_back = name == "24-steam-return";
            }
            "25-more" => state.menu = true,
            "25-remove" => state.confirm = Some(Action::Remove),
            "25-restore" => state.confirm = Some(Action::Restore),
            "26-accounts" | "26-selected" | "26-quit" | "28-still-open" | "27-quit"
            | "27-install" | "27-relaunch" => {
                let mut next = m.start_umm(Source::Page, Kind::Install, false);
                if name == "26-selected" {
                    state.account = Some("2".into());
                }
                if matches!(next, Some(Effect::CheckSteam)) {
                    next = m.steam_checked(Some(true));
                    if matches!(next, Some(Effect::Load(_))) {
                        m.umm_loaded(m.game.clone());
                    }
                }
                if name.starts_with("27-") || name == "28-still-open" {
                    m.quit_steam();
                    m.quit_sent(0);
                    if name == "28-still-open" {
                        m.quit_poll(Some(true), 30_000);
                    } else {
                        self.busy = m.operations.label();
                        m.update.step = Some(match name {
                            "27-quit" => Step::Quit,
                            "27-install" => Step::Install,
                            _ => Step::Relaunch,
                        });
                    }
                }
            }
            "28-skipped" => m.update.open_manual(None),
            name if name.starts_with("29-") => {
                m.update.open_manual(Some(&name[3..].replace('-', "_")))
            }
            name if name.starts_with("30-popover") => self.launch.popover = true,
            name if name.starts_with("30-dialog") => self.launch.confirm = true,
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
                if m.update.starting {
                    m.steam_checked(Some(false));
                }
                m.umm_result(Err(Box::new(failure(&code))));
                state.details = name == "32-details";
            }
            "33-updating" => {
                m.update.phase = Phase::Updating;
                self.busy = Some("umm.update.running");
            }
            "33-done" => m.update.phase = Phase::Done,
            _ => {}
        }
    }

    pub(super) fn mock_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        self.umm_hold();
        // Leave each visible stage on screen during interactive preview runs.
        if matches!(
            effect,
            Effect::QuitSteam(_) | Effect::Execute { .. } | Effect::OpenSteam(_)
        ) {
            cx.spawn(async move |this, cx| {
                gpui::Timer::after(std::time::Duration::from_millis(800)).await;
                let _ = this.update(cx, |s, cx| s.apply_mock(effect, cx));
            })
            .detach();
        } else {
            self.apply_mock(effect, cx);
        }
    }
    fn apply_mock(&mut self, effect: Effect, cx: &mut Context<Self>) {
        let next = match effect {
            Effect::CheckSteam => self
                .installation
                .manager
                .steam_checked(self.app.game.launch().map(|l| l.steam_running)),
            Effect::Load(request) => {
                let mut raw = self.app.game.status.clone();
                if let Some(id) = request["accountId"].as_str()
                    && let Some(launch) = raw.as_mut().and_then(|r| r.launch.as_mut())
                {
                    launch.account_ambiguous = false;
                    launch.selected_account = Some(id.into());
                    launch.reason = None;
                    launch.state = if id == "2" {
                        LaunchState::Set
                    } else {
                        LaunchState::Missing
                    };
                }
                self.app.game.status = raw.clone();
                self.installation
                    .manager
                    .umm_loaded(raw.map(Installation::from))
            }
            Effect::QuitSteam(_) => {
                self.installation.manager.quit_sent(now());
                self.app.game.set_steam_running(false);
                self.installation.manager.quit_poll(Some(false), now())
            }
            Effect::Execute { request, .. } => {
                let Some(mut data) = self.app.game.status.clone() else {
                    return;
                };
                if let Some(status) = data.status.as_mut() {
                    status.manager_installed = Some(true);
                    status.doorstop_installed = Some(true);
                    status.manager_version = Some("0.34.2.0".into());
                    status.injection_method = Some(InjectionMethod::None);
                }
                data.umm_update_available = false;
                let reason = data.launch.as_ref().and_then(|l| l.reason.clone());
                let (outcome, reason) = if request["launchOption"] == false {
                    ("skipped", None)
                } else if reason.is_some() {
                    ("manual", reason)
                } else {
                    if let Some(launch) = data.launch.as_mut() {
                        launch.state = LaunchState::Set;
                    }
                    ("set", None)
                };
                data.launch_option_result = Some(LaunchOptionResult {
                    outcome: outcome.into(),
                    reason,
                });
                self.umm_decoded(Ok((data.clone(), data.into())), cx);
                return;
            }
            Effect::OpenSteam(_) => {
                self.installation.manager.steam_open_sent(now());
                self.installation
                    .manager
                    .update
                    .steam_returned(Some(true), now());
                self.app.game.set_steam_running(true);
                if let Some(l) = self
                    .installation
                    .manager
                    .game
                    .as_mut()
                    .and_then(|g| g.launch.as_mut())
                {
                    l.steam_running = true;
                }
                None
            }
            Effect::LaunchGame {
                path,
                steam_was_running,
            } => {
                self.mock_launch(path, steam_was_running, true, cx);
                return;
            }
        };
        self.umm_effect(next, cx);
    }
    pub(super) fn mock_launch(
        &mut self,
        path: String,
        steam: Option<bool>,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        let steam = steam.or_else(|| self.app.game.launch().map(|l| l.steam_running));
        let at = now();
        self.installation
            .manager
            .launch
            .start(Some(path), steam, at);
        cx.spawn(async move |this, cx| {
            for game in [false, true] {
                gpui::Timer::after(std::time::Duration::from_millis(1100)).await;
                let _ = this.update(cx, |s, cx| {
                    if s.preview
                        && s.installation
                            .manager
                            .launch
                            .launching
                            .as_ref()
                            .is_some_and(|a| a.at == at)
                    {
                        s.app.game.set_game_running(game);
                        s.app.game.set_steam_running(true);
                        s.update_launch_state(game, true, None, cx);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        if after {
            self.after_launch(true, cx);
        }
        cx.notify();
    }
    pub(super) fn mock_change(&mut self, cx: &mut Context<Self>) {
        let Some(mut data) = self.app.game.status.clone() else {
            return;
        };
        if let Some(status) = data.status.as_mut() {
            status.manager_installed = Some(false);
        }
        self.change_decoded(Ok((data.clone(), data.into())), cx);
    }
}
