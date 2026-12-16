use crate::{engine::EngineResponse, trace::names};

/// What a status read needs from the saved settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub game_path: Option<String>,
    /// The saved Steam account as `(game path, account id)`.
    pub account: Option<(String, String)>,
}

impl Target {
    pub fn account_for(&self, path: Option<&str>) -> Option<&str> {
        crate::settings::account_for(self.account.as_ref(), path)
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    /// Read the status of the saved game again.
    RefreshStatus(Target),
    /// The user picked a game folder. Read its status, and keep the folder if it is a game.
    ChooseGame(Target),
    /// The answer to `LoadStatus`. Boxed: a status snapshot is large.
    StatusLoaded(Result<Box<EngineResponse>, String>),
    /// The 2 s timer, or the window gaining focus: check whether the game is running.
    StatusTick,
    /// The answer to the check, as `(game running, Steam running)`.
    RunningChecked(Result<(bool, bool), String>),
}
names!(
    "Game",
    Action,
    RefreshStatus,
    ChooseGame,
    StatusLoaded,
    StatusTick,
    RunningChecked
);
