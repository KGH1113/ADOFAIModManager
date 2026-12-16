use super::flow::{now, running};
use crate::{platform, shell::Shell};
use amm_domain::installation::launch::{Effect, Status, SteamStage};
use gpui::Context;
use serde_json::json;

impl Shell {
    pub(crate) fn launch_status(&self) -> &'static str {
        if self.installation.launch_check.is_some() {
            return "starting";
        }
        match self
            .installation
            .manager
            .launch_button(self.locked())
            .status
        {
            Status::Ready | Status::NoOption => "ready",
            Status::Steam => "steam",
            Status::Starting => "starting",
            Status::Running => "running",
            Status::Busy => "busy",
            Status::Locked => "locked",
        }
    }
    pub(crate) fn option_warning(&self) -> bool {
        self.installation
            .manager
            .launch_button(self.locked())
            .status
            == Status::NoOption
    }
    pub(crate) fn unknown(&self) -> bool {
        self.installation
            .manager
            .launch_button(self.locked())
            .unverified
    }

    pub(crate) fn start_launch(&mut self, cx: &mut Context<Self>) {
        let button = self.installation.manager.launch_button(self.locked());
        if !button.visible || self.launch_status() != "ready" || self.launch_pending() {
            return;
        }
        let Some(path) = self.game_path().map(str::to_string) else {
            return;
        };
        self.launch.dismiss();
        self.dispatch_launch(path, None, false, cx);
    }

    pub(super) fn dispatch_launch(
        &mut self,
        path: String,
        steam: Option<bool>,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        if self.preview {
            #[cfg(any(debug_assertions, test))]
            self.mock_launch(path, steam, after, cx);
            return;
        }
        if let Some(steam) = steam {
            self.send_launch(path, Some(steam), after, cx);
        } else {
            // Mark pending before the read, so a second click cannot dispatch a second URI.
            self.installation.launch_check =
                Some(self.read_async(cx, running(), move |s, result, cx| {
                    s.installation.launch_check = None;
                    if matches!(result, Ok((true, _))) {
                        s.status["gameRunning"] = json!(true);
                        s.installation.manager.set_running(true);
                    }
                    s.send_launch(path, result.ok().map(|(_, steam)| steam), after, cx);
                }));
            cx.notify();
        }
    }

    fn send_launch(
        &mut self,
        path: String,
        steam: Option<bool>,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        let same = self.game_path() == Some(&path);
        let running = self.status["gameRunning"] == true;
        let success = if running {
            self.installation.manager.launch.started();
            true
        } else if !same || (!after && self.locked()) || self.launch_pending() || self.preview {
            false
        } else {
            let model = &mut self.installation.manager.launch;
            model.start(Some(path.clone()), steam, now());
            #[cfg(target_os = "linux")]
            {
                self.installation.launch_log = super::steam::LaunchLog::begin(&path);
            }
            let ok = platform::open_system(cx, "steam_run", Some(&path)).is_ok();
            if !ok {
                model.failed();
            }
            ok
        };
        if after {
            self.after_launch(success, cx);
        }
        cx.notify()
    }

    pub(crate) fn check_launch_timeout(&mut self, _cx: &mut Context<Self>) {
        let launch = &mut self.installation.manager.launch;
        if let Some(at) = launch.launching.as_ref().map(|a| a.at)
            && let Some(effect @ (Effect::FinalCheck | Effect::CheckBeforeResend)) =
                launch.timer(now())
        {
            launch.checked(at, effect, None);
        }
    }
    /// A poll is a fresh running check. Never resend after an indeterminate result.
    pub(crate) fn update_launch_state(
        &mut self,
        game: bool,
        steam: bool,
        progress: Option<(u64, SteamStage)>,
        cx: &mut Context<Self>,
    ) {
        let m = &mut self.installation.manager;
        m.set_running(game);
        if let Some(l) = m.game.as_mut().and_then(|g| g.launch.as_mut()) {
            l.steam_running = steam;
        }
        if game {
            self.launch.dismiss();
            m.launch.started();
            return;
        }
        let Some(at) = m.launch.launching.as_ref().map(|a| a.at) else {
            return;
        };
        let now = now();
        if steam {
            m.launch.steam_seen(now);
        }
        let stage = progress
            .filter(|(started, _)| *started == at)
            .map(|(_, stage)| stage);
        m.launch.steam_stage(stage, now);
        if let Some(effect @ (Effect::FinalCheck | Effect::CheckBeforeResend)) = m.launch.timer(now)
            && let Some(Effect::Run(path)) = m.launch.checked(at, effect, Some(false))
            && !self.preview
        {
            let _ = platform::open_system(cx, "steam_run", path.as_deref());
        }
    }
}
