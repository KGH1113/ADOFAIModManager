//! The game status as the pages see it: typed reads of `app.game`, and what the saved settings
//! say about the game. Reading and polling it is `amm_domain::game`'s.
use crate::shell::Shell;
use amm_domain::{
    Action,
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
    pub(crate) fn status_target(&self, chosen: Option<String>) -> Target {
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
}
