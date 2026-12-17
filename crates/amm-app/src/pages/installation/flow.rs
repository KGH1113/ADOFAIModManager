use crate::{platform, shell::Shell};
use amm_domain::{
    Platform,
    engine::{EngineResponse, ResponseError, parse_for},
    installation::{
        Action, Code, Command, Failure, Installation, Operation,
        umm::{Dialog, Effect, Kind, STEAM_CHECK_MS, STEAM_POLL_MS, Source},
    },
};
use amm_effects::{
    Runtime,
    engine::{self, EngineRequest},
};
use gpui::Context;
use serde_json::Value;
use std::{
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

pub(super) fn now() -> u64 {
    static CLOCK: LazyLock<Instant> = LazyLock::new(Instant::now);
    CLOCK.elapsed().as_millis() as u64
}
fn timestamp() -> u64 {
    chrono::Local::now().timestamp_millis() as u64
}

async fn request(backend: Arc<Runtime>, value: Value, elevated: bool) -> Result<Value, String> {
    let req: EngineRequest = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if elevated {
        // Only an explicit administrator retry of an install may enter the UAC bridge.
        if !matches!(req.action, engine::Action::Install) || req.download_token.is_some() {
            return Err("elevation_unsupported: install".into());
        }
        #[cfg(windows)]
        return amm_effects::engine_request_elevated(&backend, req).await;
        #[cfg(not(windows))]
        return Err("elevation_unsupported: platform".into());
    }
    amm_effects::engine_request(&backend, req).await
}

pub(super) fn decode(
    action: &str,
    result: Result<Value, String>,
) -> Result<(EngineResponse, Installation), Box<Failure>> {
    let raw = result.map_err(|e| Box::new(Failure::desktop(&e, timestamp())))?;
    let dto = parse_for(action, raw, timestamp()).map_err(|err| match err {
        ResponseError::Failed(f) => f,
        ResponseError::Schema(e) => Box::new(Failure::desktop(
            &format!("engine_invalid_response: {e}"),
            timestamp(),
        )),
        ResponseError::MissingPayload => Box::new(Failure::desktop(
            "engine_invalid_response: missing payload",
            timestamp(),
        )),
    })?;
    Ok((dto.clone(), dto.into()))
}

pub(crate) async fn running() -> Result<(bool, bool), String> {
    tokio::time::timeout(Duration::from_millis(STEAM_CHECK_MS), engine::running())
        .await
        .map_err(|_| "engine_timeout: gamerunning".to_string())?
}

impl Shell {
    pub fn start_umm(
        &mut self,
        source: Source,
        kind: Kind,
        launch_after: bool,
        cx: &mut Context<Self>,
    ) {
        if self.installation_locked() || self.modal_open() {
            return;
        }
        let state = &mut self.installation;
        let manager = &mut state.manager;
        let Some(game) = manager
            .game
            .as_ref()
            .filter(|g| g.detected && !g.game_running)
        else {
            return;
        };
        state.menu = false;
        state.previous_patch = game.patched();
        state.return_check = None;
        state.done_timer = None;
        state.notice = None;
        if kind == Kind::Option
            && !launch_after
            && let Some(l) = &game.launch
            && !l.writable()
        {
            manager.update.open_manual(l.reason.as_deref());
            cx.notify();
            return;
        }
        let effect = manager.start_umm(source, kind, launch_after);
        self.umm_effect(effect, cx);
    }

    pub(super) fn umm_answer(&mut self, answer: Answer, cx: &mut Context<Self>) {
        if self.installation_locked() {
            return;
        }
        let state = &mut self.installation;
        let platform = state.platform();
        let m = &mut state.manager;
        if !m.can_change(self.app.mods.import_pending()) {
            return;
        }
        state.details = false;
        state.dialog_top.set(gpui::px(0.));
        state.copied = false;
        let mut remember = None;
        let effect = match answer {
            Answer::Quit if m.update.dialog == Some(Dialog::Quit) => m.quit_steam(),
            Answer::Paste
                if matches!(m.update.dialog, Some(Dialog::Account | Dialog::StillOpen)) =>
            {
                m.paste_instead()
            }
            Answer::Account(id) if m.update.dialog == Some(Dialog::Account) => {
                if !m
                    .game
                    .as_ref()
                    .and_then(|g| g.launch.as_ref())
                    .is_some_and(|l| l.accounts.iter().any(|a| a.id == id))
                {
                    return;
                }
                let effect = m.pick_account(id);
                remember = m
                    .update
                    .account
                    .as_ref()
                    .map(|a| (a.path.clone(), a.id.clone()));
                effect
            }
            Answer::Retry => m.retry_umm(),
            Answer::Elevated if can_elevate(platform, m.update.kind, m.update.failure.as_ref()) => {
                m.retry_elevated()
            }
            _ => return,
        };
        if let Some((path, id)) = remember {
            self.dispatch(
                amm_domain::Action::Settings(amm_domain::settings::Action::RememberAccount {
                    path,
                    id,
                }),
                cx,
            );
        }
        self.umm_effect(effect, cx);
    }

    // Reserve the shell during preflight and the whole quit sequence. The handoff to
    // operate below happens synchronously on the UI thread, with no unlocked frame.
    pub(super) fn umm_hold(&mut self) {
        self.installation.preflight = true;
        self.busy = Some(
            self.installation
                .manager
                .operations
                .label()
                .unwrap_or("operation.busy"),
        );
    }
    fn umm_release(&mut self) {
        if std::mem::take(&mut self.installation.preflight) {
            self.busy = None;
        }
    }

    pub(super) fn umm_effect(&mut self, effect: Option<Effect>, cx: &mut Context<Self>) {
        cx.notify();
        let Some(effect) = effect else {
            self.umm_release();
            let m = &mut self.installation.manager;
            if m.game.as_ref().is_some_and(|g| g.game_running) {
                self.app.game.set_game_running(true);
            }
            if let Some(key) = m.operations.notice.take() {
                self.umm_notice(key, cx);
            }
            return;
        };
        if self.preview {
            #[cfg(any(debug_assertions, test))]
            self.mock_effect(effect, cx);
            return;
        }
        self.umm_hold();
        match effect {
            Effect::CheckSteam => {
                self.read_async(cx, running(), |s, result, cx| {
                    let next = s
                        .installation
                        .manager
                        .steam_checked(result.ok().map(|(_, steam)| steam));
                    s.umm_effect(next, cx);
                })
                .detach();
            }
            Effect::Load(value) => {
                self.read_async(
                    cx,
                    request(self.backend.clone(), value, false),
                    |s, result, cx| {
                        let loaded = decode("status", result)
                            .ok()
                            .filter(|(_, g)| g.detected && g.game_path.as_deref() == s.game_path())
                            .map(|(raw, g)| {
                                s.app.game.replace(raw);
                                g
                            });
                        let next = s.installation.manager.umm_loaded(loaded);
                        s.umm_effect(next, cx);
                    },
                )
                .detach();
            }
            Effect::QuitSteam(path) => {
                let _ = platform::open_system(cx, "steam_exit", Some(&path));
                self.installation.manager.quit_sent(now());
                self.steam_quit_poll(cx);
            }
            Effect::Execute {
                request: value,
                elevated,
            } => {
                let label = self
                    .installation
                    .manager
                    .operations
                    .label()
                    .unwrap_or("operation.busy");
                self.umm_release();
                if self.app.game.game_running() {
                    self.umm_finished(Err("game_running".into()), cx);
                } else if !self.operate(
                    label,
                    cx,
                    request(self.backend.clone(), value, elevated),
                    Self::umm_finished,
                ) {
                    self.umm_finished(Err("operation.busy".into()), cx);
                }
            }
            Effect::OpenSteam(path) => {
                let _ = platform::open_system(cx, "steam_open", Some(&path));
                self.installation.manager.steam_open_sent(now());
                self.watch_return(cx);
                self.umm_effect(None, cx);
            }
            Effect::LaunchGame {
                path,
                steam_was_running,
            } => {
                self.dispatch_launch(path, steam_was_running, true, cx);
            }
        }
    }

    pub(super) fn after_launch(&mut self, success: bool, cx: &mut Context<Self>) {
        let next = self.installation.manager.launch_sent(success);
        self.umm_effect(next, cx)
    }

    pub(super) fn umm_finished(&mut self, result: Result<Value, String>, cx: &mut Context<Self>) {
        let action = if self.installation.manager.update.kind == Kind::Option {
            "setlaunchoption"
        } else {
            "install"
        };
        self.umm_decoded(decode(action, result), cx);
    }

    pub(super) fn umm_decoded(
        &mut self,
        decoded: Result<(EngineResponse, Installation), Box<Failure>>,
        cx: &mut Context<Self>,
    ) {
        let game = decoded.map(|(raw, g)| {
            self.app.game.replace(raw);
            g
        });
        let next = self.installation.manager.umm_result(game);
        self.umm_effect(next, cx);
    }

    fn steam_quit_poll(&mut self, cx: &mut Context<Self>) {
        self.read_async(
            cx,
            async {
                tokio::time::sleep(Duration::from_millis(STEAM_POLL_MS)).await;
                running().await
            },
            |s, result, cx| {
                let m = &mut s.installation.manager;
                let next = m.quit_poll(result.ok().map(|(_, steam)| steam), now());
                if next.is_none() && m.waiting_for_quit() {
                    s.steam_quit_poll(cx);
                } else {
                    s.umm_effect(next, cx);
                }
            },
        )
        .detach()
    }

    pub fn reopen_steam(&mut self, cx: &mut Context<Self>) {
        if self.installation_locked() || !self.installation.manager.update.steam_not_back {
            return;
        }
        let effect = self.installation.manager.reopen_steam();
        self.umm_effect(Some(effect), cx);
    }

    fn watch_return(&mut self, cx: &mut Context<Self>) {
        self.installation.return_check = Some(self.read_async(
            cx,
            async {
                tokio::time::sleep(Duration::from_millis(STEAM_POLL_MS)).await;
                running().await
            },
            |s, result, cx| {
                if !s
                    .installation
                    .manager
                    .update
                    .steam_returned(result.ok().map(|(_, steam)| steam), now())
                {
                    s.watch_return(cx)
                }
            },
        ));
    }

    pub(super) fn confirm_change(&mut self, cx: &mut Context<Self>) {
        if self.installation_locked() {
            return;
        }
        let Some(action @ (Action::Remove | Action::Restore)) = self.installation.confirm else {
            return;
        };
        let m = &mut self.installation.manager;
        let Some(game) = m.game.as_ref() else {
            return;
        };
        if game.game_running
            || !game.detected
            || (action == Action::Remove && !game.installed)
            || (action == Action::Restore && !game.has_backup)
        {
            return;
        }
        let Some(Command::Engine(value)) = m.begin(Operation::Execute(action)) else {
            return;
        };
        if self.preview {
            #[cfg(any(debug_assertions, test))]
            self.mock_change(cx);
        } else if !self.operate(
            action.label(),
            cx,
            request(self.backend.clone(), value, false),
            Self::change_finished,
        ) {
            self.installation.manager.operations.finish(None);
        }
    }

    pub(super) fn change_finished(
        &mut self,
        result: Result<Value, String>,
        cx: &mut Context<Self>,
    ) {
        let action = if self.installation.confirm.take() == Some(Action::Restore) {
            "restore"
        } else {
            "remove"
        };
        self.change_decoded(decode(action, result), cx);
    }

    pub(super) fn change_decoded(
        &mut self,
        decoded: Result<(EngineResponse, Installation), Box<Failure>>,
        cx: &mut Context<Self>,
    ) {
        let m = &mut self.installation.manager;
        match decoded {
            Ok((mut raw, game)) => {
                if game.launch.is_none() && self.app.game.launch().is_some() {
                    raw.launch = self.app.game.launch().cloned();
                }
                m.mutation_result(game, true);
                m.update.completed = None;
                m.update.restore_inexact = false;
                self.app.game.replace(raw);
                self.umm_effect(None, cx);
            }
            Err(f) => {
                m.operations.finish(Some(f.message));
                if f.code == Code::GameRunning {
                    m.set_running(true);
                    self.app.game.set_game_running(true);
                }
                let key = m.operations.error_key().unwrap_or("operation.failed");
                self.notify_user(key, "operation.retry", cx);
            }
        }
    }
}
pub(super) enum Answer {
    Quit,
    Paste,
    Account(String),
    Retry,
    Elevated,
}
pub(super) fn can_elevate(platform: Platform, kind: Kind, failure: Option<&Failure>) -> bool {
    platform == Platform::Windows
        && matches!(kind, Kind::Install | Kind::Repair | Kind::Update)
        && failure.is_some_and(|f| matches!(f.code, Code::AccessDenied | Code::ElevationCancelled))
}
