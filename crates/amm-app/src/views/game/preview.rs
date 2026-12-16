//! Debug scenes of the install page and the launch button (`AMM_PREVIEW=installation:26-accounts`,
//! `launch`): they put `app.game` in the state a real run would reach, from the snapshots of
//! `amm_domain::game::fixture`. In a preview the store hands the game's effects to `mock`, which
//! answers the way the engine and Steam would, so the flows can be clicked through.
use super::dispatch;
use crate::{pages::Page, shell::Shell};
use amm_domain::{
    Platform,
    engine::{InjectionMethod, LaunchOptionResult, LaunchState},
    game::{
        self,
        failure::Failure,
        fixture::snapshot,
        umm::{Effect, Job, Kind, Phase, Source, Step, WriteOption},
    },
};
use gpui::Context;
use serde_json::json;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) fn preview_enabled() -> bool {
    cfg!(debug_assertions)
        && std::env::var("AMM_PREVIEW")
            .is_ok_and(|p| p == "launch" || p.starts_with("installation:"))
}

fn scene() -> String {
    std::env::var("AMM_PREVIEW")
        .unwrap_or_default()
        .trim_start_matches("installation:")
        .to_owned()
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

impl Shell {
    pub(crate) fn preview_installation(&mut self, cx: &mut Context<Self>) {
        if self.app.game.loaded() {
            self.app.game.status_error = None;
            return;
        }
        let key = scene();
        let name = key.as_str();
        self.installation_status(amm_domain::engine::parse(snapshot(name)).unwrap());
        if name == "20-load-error" {
            self.app.game.status_error = Some("engine_timeout".into());
        }
        if name == "27-complete" {
            self.app.game.show_notice("operation.complete");
        }
        if name.starts_with("33-") {
            self.page = Page::Mods;
        }
        self.view.game.platform = Some(if name.ends_with("linux") || name == "23-linux-proton" {
            Platform::Linux
        } else if name.ends_with("windows") || matches!(name, "32-details" | "32-install-guide") {
            Platform::Windows
        } else {
            Platform::Macos
        });
        let m = &mut self.app.game;
        match name {
            "22-restore-note" | "23-linux-proton" | "24-steam-return" | "27-complete" => {
                m.umm.completed = Some(Kind::Install);
                m.umm.restore_inexact = matches!(name, "22-restore-note" | "23-linux-proton");
                m.umm.steam_not_back = name == "24-steam-return";
            }
            "25-more" => m.menu = true,
            "25-remove" => m.confirm = Some(Job::Remove),
            "25-restore" => m.confirm = Some(Job::Restore),
            "26-accounts" | "26-selected" | "26-quit" | "28-still-open" | "27-quit"
            | "27-install" | "27-relaunch" => {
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
                        self.busy = m.operations.label();
                        m.umm.step = Some(match name {
                            "27-quit" => Step::Quit,
                            "27-install" => Step::Install,
                            _ => Step::Relaunch,
                        });
                    }
                }
            }
            "28-skipped" => m.umm.open_manual(None),
            name if name.starts_with("29-") => {
                m.umm.open_manual(Some(&name[3..].replace('-', "_")))
            }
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
                self.busy = Some("umm.update.running");
            }
            "33-done" => m.umm.phase = Phase::Done,
            _ => {}
        }
        cx.notify();
    }
}

/// Answer an effect of the game the way the outside world would. The ones that only touch the
/// system (links, the clipboard) are the store's, and it skips them in a preview.
pub(crate) fn mock(s: &mut Shell, effect: game::Effect, cx: &mut Context<Shell>) {
    use game::{Action as A, Effect as E};
    // Leave each visible stage on screen during interactive preview runs.
    let later = |cx: &mut Context<Shell>, action: A| {
        cx.spawn(async move |this, cx| {
            gpui::Timer::after(Duration::from_millis(800)).await;
            let _ = this.update(cx, |s, cx| dispatch(s, action, cx));
        })
        .detach();
    };
    match effect {
        E::CheckSteam => {
            let steam = s.app.game.launch().map(|l| l.steam_running);
            dispatch(s, A::SteamChecked(steam), cx);
        }
        E::LoadForUmm { account, .. } => {
            let Some(mut raw) = s.app.game.status.clone() else {
                return;
            };
            if let Some(id) = account
                && let Some(launch) = raw.launch.as_mut()
            {
                launch.account_ambiguous = false;
                launch.selected_account = Some(id.clone());
                launch.reason = None;
                launch.state = if id == "2" {
                    LaunchState::Set
                } else {
                    LaunchState::Missing
                };
            }
            s.app.game.status = Some(raw.clone());
            dispatch(s, A::UmmLoaded(Ok(Box::new(raw))), cx);
        }
        E::QuitSteam(_) => later(cx, A::QuitSent),
        E::PollQuit => {
            s.app.game.set_steam_running(false);
            dispatch(s, A::QuitPolled(Some(false)), cx);
        }
        E::RunUmm(run) => {
            let Some(mut data) = s.app.game.status.clone() else {
                return;
            };
            if matches!(run.job, Job::Remove | Job::Restore) {
                if let Some(status) = data.status.as_mut() {
                    status.manager_installed = Some(false);
                }
                return dispatch(s, A::ChangeFinished(Ok(Box::new(data))), cx);
            }
            if let Some(status) = data.status.as_mut() {
                status.manager_installed = Some(true);
                status.doorstop_installed = Some(true);
                status.manager_version = Some("0.34.2.0".into());
                status.injection_method = Some(InjectionMethod::None);
            }
            data.umm_update_available = false;
            let reason = data.launch.as_ref().and_then(|l| l.reason.clone());
            let (outcome, reason) = if run.option == WriteOption::Skip {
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
            later(cx, A::UmmFinished(Ok(Box::new(data))));
        }
        E::OpenSteam(_) => {
            s.app.game.set_steam_running(true);
            later(cx, A::SteamOpened);
        }
        E::PollReturn => dispatch(s, A::ReturnPolled(Some(true)), cx),
        E::CheckBeforeLaunch { path, after } => {
            let steam = s.app.game.launch().is_none_or(|l| l.steam_running);
            let result = Ok((false, steam));
            dispatch(
                s,
                A::LaunchChecked {
                    path,
                    after,
                    result,
                },
                cx,
            );
        }
        E::StartGame { at, after, .. } => {
            cx.spawn(async move |this, cx| {
                for game in [false, true] {
                    gpui::Timer::after(Duration::from_millis(1100)).await;
                    let _ = this.update(cx, |s, cx| {
                        let current = s
                            .app
                            .game
                            .launch
                            .launching
                            .as_ref()
                            .is_some_and(|a| a.at == at);
                        if s.preview && current {
                            dispatch(s, A::RunningChecked(Ok((game, true, None))), cx);
                        }
                    });
                }
            })
            .detach();
            dispatch(
                s,
                A::LaunchSent {
                    at,
                    after,
                    ok: true,
                    watch: None,
                },
                cx,
            );
        }
        _ => {}
    }
}
