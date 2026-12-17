use super::{action::Target, launch::LogWatch, umm::Run};
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Ask the engine for the status. It retries and picks the saved Steam account itself.
    LoadStatus(Target),
    /// Check for the game and Steam processes. With a watch, also read how far Steam's launch got.
    PollRunning(Option<(u64, LogWatch)>),
    /// Ask whether Steam runs, before a job or a launch goes on.
    CheckSteam,
    /// Read the status once more for a job, with the Steam account it picked.
    LoadForUmm {
        path: String,
        account: Option<String>,
    },
    /// Run an install, update, repair, removal, restore or launch-option job in the engine.
    RunUmm(Run),
    /// Wait a second, then ask whether Steam is gone.
    PollQuit,
    /// Wait a second, then ask whether Steam is back.
    PollReturn,
    /// Ask whether the game and Steam run, before the launch goes on.
    CheckBeforeLaunch {
        path: String,
        after: bool,
    },

    // ── The store runs these: they need the window, the settings or the toasts ──
    /// Keep this folder as the saved game. The store writes the settings until they move.
    RememberGame(String),
    /// The picked folder is not a game. The store shows the toast until toasts move.
    RejectGame,
    /// Keep this Steam account for this game. The store writes the settings until they move.
    SaveAccount {
        path: String,
        id: String,
    },
    /// Read the status again, unless another feature holds the window or a read is on its way.
    RefreshWhenIdle,
    /// Open the folder picker. The answer is `ChooseGame`.
    ChooseFolder,
    /// Show a toast with these two lines.
    Notify {
        title: &'static str,
        message: &'static str,
    },
    /// Steam is asked to quit. The answer is `QuitSent`.
    QuitSteam(String),
    /// Steam is asked to open. The answer is `SteamOpened`.
    OpenSteam(String),
    /// Steam is asked to start the game. The answer is `LaunchSent`.
    StartGame {
        path: String,
        at: u64,
        after: bool,
    },
    /// Ask Steam for the game once more.
    ResendGame(Option<String>),
    /// Open one of the system links.
    OpenSystem {
        target: String,
        game_path: Option<String>,
    },
    OpenLink(String),
    Reveal(String),
    Copy(String),
}
names!(
    "Game",
    Effect,
    LoadStatus,
    PollRunning,
    CheckSteam,
    LoadForUmm,
    RunUmm,
    PollQuit,
    PollReturn,
    CheckBeforeLaunch,
    RememberGame,
    RejectGame,
    SaveAccount,
    RefreshWhenIdle,
    ChooseFolder,
    Notify,
    QuitSteam,
    OpenSteam,
    StartGame,
    ResendGame,
    OpenSystem,
    OpenLink,
    Reveal,
    Copy
);
