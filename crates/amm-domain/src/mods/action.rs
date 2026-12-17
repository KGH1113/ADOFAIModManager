use super::state::{Game, Gate};
use crate::{
    catalog::CatalogMod,
    engine::{AppMod, AppModsMove, EngineResponse, Inspection, InstalledMod},
    game::failure::{Action as Fix, Failure},
    trace::names,
};

/// The mods an engine command reports. Mod commands do not report launch state, so the
/// game status takes only this part.
#[derive(Debug, Clone, PartialEq)]
pub struct ModList {
    /// The game the list belongs to, when the engine says.
    pub app_path: Option<String>,
    pub mods: Vec<InstalledMod>,
    pub app_mods: Vec<AppMod>,
}

impl From<EngineResponse> for ModList {
    fn from(r: EngineResponse) -> Self {
        Self {
            app_path: r.status.and_then(|s| s.app_path),
            mods: r.mods,
            app_mods: r.app_mods,
        }
    }
}

/// The answer to moving the mods out of the app bundle.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub list: ModList,
    pub result: Option<AppModsMove>,
}

#[derive(Debug, Clone)]
pub enum Action {
    /// The Mods page was opened.
    Open,
    /// The user left the Mods page.
    Close,
    /// `flow`: the game changed. The page keeps a copy.
    GameChanged(Box<Game>),
    /// What the rest of the window holds changed. `flow` sends it, on any action.
    Gate(Gate),
    /// The window is active (the 2 s tick or the window gaining focus): a finished move's
    /// toast starts timing. `flow` sends it.
    WindowActive,
    ToggleMenu,
    CloseMenu,
    /// "Refresh" in the menu: read the whole status again.
    Refresh,
    /// "Show folder" in the menu.
    ShowFolder,
    /// The checkbox of a mod.
    Toggle(Box<InstalledMod>),
    /// The trash can of a mod: ask first.
    AskRemove(Box<InstalledMod>),
    /// The remove dialog's confirm button.
    Remove(Box<InstalledMod>),
    /// Escape, the backdrop or a close button: close what is open.
    Escape,
    /// The "add mod" button: pick a ZIP.
    Add,
    /// ZIP files from a drop, the file dialog or the OS: add them to the queue.
    Import(Vec<String>),
    ConfirmImport,
    /// The catalog page asks: download this release of a catalog mod and offer to install it.
    /// `url` is the release's own download URL, so a historical version stays that version.
    /// (`version` is the release the user saw; the URL already says it.)
    DownloadFromCatalog {
        slug: String,
        version: String,
        url: String,
    },
    /// The update badge of an installed mod: download the release that must replace it.
    Update {
        release: Box<CatalogMod>,
        installed: Box<InstalledMod>,
    },
    CancelDownload,
    /// "Check for updates": ask the catalog.
    CheckUpdates,
    /// The catalog page has a validated catalog: use it for the badges.
    SetCatalog(Vec<CatalogMod>),
    /// "Move" on the toast or the list: ask first.
    AskMove,
    /// The move dialog's confirm button.
    Move,
    /// "Later" on the move toast.
    MoveLater,
    /// The close button of a failed move's toast.
    DismissMove,
    /// "Solution" on a failed move's toast.
    OpenGuide,
    ToggleDetails,
    /// A button of the move guide.
    Fix(Fix),
    /// The guide's report text, for the clipboard.
    CopyReport(String),

    Listed {
        seq: u32,
        game_path: String,
        result: Result<Box<ModList>, String>,
    },
    /// The answer to toggling or removing a mod.
    Changed(Result<Box<ModList>, String>),
    Downloaded(Result<String, String>),
    Inspected(Result<Inspection, String>),
    Installed(Result<Box<ModList>, String>),
    Discarded(Result<(), String>),
    Moved(Result<Box<Moved>, Box<Failure>>),
    UpdatesChecked {
        seq: u32,
        result: Result<Vec<CatalogMod>, String>,
    },
    /// The success notice times out. Carries the notice it belongs to.
    NoticeTick(u32),
    /// The finished-move toast times out. Carries the toast it belongs to.
    MoveDoneTick(u32),
}
names!(
    "Mods",
    Action,
    Open,
    Close,
    GameChanged,
    Gate,
    WindowActive,
    ToggleMenu,
    CloseMenu,
    Refresh,
    ShowFolder,
    Toggle,
    AskRemove,
    Remove,
    Escape,
    Add,
    Import,
    ConfirmImport,
    DownloadFromCatalog,
    Update,
    CancelDownload,
    CheckUpdates,
    SetCatalog,
    AskMove,
    Move,
    MoveLater,
    DismissMove,
    OpenGuide,
    ToggleDetails,
    Fix,
    CopyReport,
    Listed,
    Changed,
    Downloaded,
    Inspected,
    Installed,
    Discarded,
    Moved,
    UpdatesChecked,
    NoticeTick,
    MoveDoneTick
);
