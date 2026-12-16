use super::action::Target;
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Ask the engine for the status. It retries and picks the saved Steam account itself.
    LoadStatus(Target),
    /// Check for the game and Steam processes. The store runs this one until installation moves.
    PollRunning,
    /// Keep this folder as the saved game. The store writes the settings until they move.
    RememberGame(String),
    /// The picked folder is not a game. The store shows the toast until toasts move.
    RejectGame,
}
names!(
    "Game",
    Effect,
    LoadStatus,
    PollRunning,
    RememberGame,
    RejectGame
);
