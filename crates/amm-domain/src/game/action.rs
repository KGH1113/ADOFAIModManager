use super::{
    launch::{LogWatch, SteamStage},
    umm::{Answer, Job, Kind, Source},
};
use crate::{engine::EngineResponse, game::failure::Failure, trace::names};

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

/// Whether the game and Steam run, and how far a Steam launch got (when Steam's log says).
pub type Running = (bool, bool, Option<(u64, SteamStage)>);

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
    /// The answer to the check.
    RunningChecked(Result<Running, String>),

    // ── What the person did on the install page, the toasts and the sidebar ──
    /// The folder button: open the picker.
    ChooseFolder,
    /// Install, update, repair or add the launch option.
    Start {
        source: Source,
        kind: Kind,
        launch_after: bool,
    },
    /// An answer to one of the job's dialogs.
    Answer(Answer),
    /// The account row picked in the account dialog.
    SelectAccount(String),
    /// Open Steam again after a job that quit it.
    ReopenSteam,
    /// Stop waiting for Steam to quit.
    CancelSteamQuit,
    /// Show how to paste the launch option by hand.
    ShowManual,
    /// The "more" menu: remove or restore asks to be confirmed.
    AskChange(Job),
    /// The confirmed removal or restore.
    ConfirmChange,
    ToggleMenu,
    /// A click outside the menu.
    CloseMenu,
    ToggleDetails,
    /// The failure toast's "solution" button.
    ShowSolution,
    /// The toasts' "later" and close buttons.
    DismissJob,
    /// The launch failure toast's close button.
    DismissLaunchFailure,
    /// Close the open dialog, the guide and the sidebar's prompt.
    Close,
    /// Close the failure guide and forget the failure (before choosing another folder).
    CancelFailure,
    /// Escape closed the menu or the dialog, if there was one. `busy`: a job holds the window.
    Escape {
        busy: bool,
    },
    /// A page was opened: the menu closes.
    Navigated,
    /// Copy this text and show the check mark.
    Copy(String),
    /// "Verify the game files" in Steam. The note about inexact files is done.
    Verify,
    /// One of the system links of `amm_effects::os::links` (Steam, Windows security, ...).
    OpenSystem(String),
    /// A web page.
    OpenLink(String),
    /// Show a file or folder in the file manager.
    Reveal(String),
    /// The sidebar's launch button. `locked`: another feature holds the window.
    PressLaunch {
        locked: bool,
    },
    /// Launch without the launch option, from the sidebar's dialog.
    LaunchWithout {
        locked: bool,
    },
    /// The note about the missing option opens or closes.
    TogglePopover,
    DismissPrompt,

    // ── What the outside answered ──
    /// Is Steam running? `None`: the check failed or took too long.
    SteamChecked(Option<bool>),
    /// The status read that a job asked for.
    UmmLoaded(Result<Box<EngineResponse>, String>),
    /// The engine finished an install, update, repair or launch-option job.
    UmmFinished(Result<Box<EngineResponse>, Box<Failure>>),
    /// The engine finished a removal or a restore.
    ChangeFinished(Result<Box<EngineResponse>, Box<Failure>>),
    /// The window would not let the engine run: an app update holds it.
    RunRefused(Job),
    /// Steam was asked to quit.
    QuitSent,
    /// Is Steam gone yet?
    QuitPolled(Option<bool>),
    /// Steam was asked to open again.
    SteamOpened,
    /// Is Steam back yet?
    ReturnPolled(Option<bool>),
    /// The running check before a launch.
    LaunchChecked {
        path: String,
        after: bool,
        result: Result<(bool, bool), String>,
    },
    /// Steam was asked to start the game. `at` names the attempt.
    LaunchSent {
        at: u64,
        after: bool,
        ok: bool,
        watch: Option<LogWatch>,
    },
    /// The timer of a notice. Its number says which notice.
    NoticeTick(u32),
    /// The timer of the "done" toast.
    DoneTick(u32),
}
names!(
    "Game",
    Action,
    RefreshStatus,
    ChooseGame,
    StatusLoaded,
    StatusTick,
    RunningChecked,
    ChooseFolder,
    Start,
    Answer,
    SelectAccount,
    ReopenSteam,
    CancelSteamQuit,
    ShowManual,
    AskChange,
    ConfirmChange,
    ToggleMenu,
    CloseMenu,
    ToggleDetails,
    ShowSolution,
    DismissJob,
    DismissLaunchFailure,
    Close,
    CancelFailure,
    Escape,
    Navigated,
    Copy,
    Verify,
    OpenSystem,
    OpenLink,
    Reveal,
    PressLaunch,
    LaunchWithout,
    TogglePopover,
    DismissPrompt,
    SteamChecked,
    UmmLoaded,
    UmmFinished,
    ChangeFinished,
    RunRefused,
    QuitSent,
    QuitPolled,
    SteamOpened,
    ReturnPolled,
    LaunchChecked,
    LaunchSent,
    NoticeTick,
    DoneTick
);
