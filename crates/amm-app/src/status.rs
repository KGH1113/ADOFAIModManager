//! The game status as the legacy pages see it: typed reads of `app.game`, and the parts of the
//! status flow that still need the window (the folder picker and the running-game check).
use crate::{platform, shell::Shell};
use amm_domain::{
    Action,
    engine::EngineResponse,
    game::{self, action::Target},
};
use gpui::Context;

impl Shell {
    pub fn game_path(&self) -> Option<&str> {
        self.app
            .game
            .app_path()
            .or(self.app.settings.prefs.game_path.as_deref())
    }
    pub fn installed(&self) -> bool {
        self.app.game.installed()
    }

    /// What a status read needs from the saved settings.
    fn status_target(&self, chosen: Option<String>) -> Target {
        Target {
            game_path: chosen.or_else(|| self.app.settings.prefs.game_path.clone()),
            account: self.app.settings.prefs.account.clone(),
        }
    }
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.preview {
            #[cfg(any(debug_assertions, test))]
            self.preview_installation(cx);
            cx.notify();
            return;
        }
        let target = self.status_target(None);
        self.dispatch(Action::Game(game::Action::RefreshStatus(target)), cx)
    }
    pub fn choose_game(&self, cx: &mut Context<Self>) {
        if self.preview || self.locked() {
            return;
        }
        cx.spawn(async move |this, cx| {
            if let Some(path) = platform::choose_game().await {
                let _ = this.update(cx, |s, cx| {
                    if !s.locked() {
                        let target = s.status_target(Some(path.to_string_lossy().into_owned()));
                        s.dispatch(Action::Game(game::Action::ChooseGame(target)), cx)
                    }
                });
            }
        })
        .detach();
    }

    /// A snapshot that did not come from `Game::StatusLoaded`: the result of an install, a
    /// removal or a preview scene. The pages that have not moved copy it from `app.game`.
    pub(crate) fn installation_status(&mut self, status: EngineResponse) {
        self.app.game.replace(status);
        self.sync_installation();
    }

    /// The part of `Game::StatusTick` that is not in the domain yet: ask the engine whether the
    /// game and Steam run, and, on Linux, how far the Steam launch got.
    pub(crate) fn poll_running(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        let watch = self
            .installation
            .manager
            .launch
            .launching
            .as_ref()
            .and_then(|a| self.installation.launch_log.clone().map(|log| (a.at, log)));
        self.read_async(
            cx,
            async move {
                let (game, steam) = crate::pages::installation::running().await?;
                #[cfg(target_os = "linux")]
                if !game
                    && steam
                    && let Some((at, log)) = watch
                {
                    let stage = tokio::task::spawn_blocking(move || log.stage())
                        .await
                        .ok()
                        .flatten();
                    return Ok((game, steam, stage.map(|stage| (at, stage))));
                }
                Ok((game, steam, None))
            },
            |s, result, cx| {
                let (game, steam, progress) = match result {
                    Ok(checked) => checked,
                    Err(error) => {
                        s.dispatch(Action::Game(game::Action::RunningChecked(Err(error))), cx);
                        s.check_launch_timeout(cx);
                        return;
                    }
                };
                let quit = s.app.game.game_running() && !game;
                s.dispatch(
                    Action::Game(game::Action::RunningChecked(Ok((game, steam)))),
                    cx,
                );
                s.update_launch_state(game, steam, progress, cx);
                if quit && !s.app.game.loading && !s.locked() {
                    s.refresh(cx);
                }
            },
        )
        .detach();
    }
}
