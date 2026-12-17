use super::imports::Archive;
use crate::trace::names;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Read the mod list. `seq` comes back with the answer.
    LoadList {
        game_path: String,
        seq: u32,
    },
    SetEnabled {
        game_path: String,
        mod_id: String,
        enabled: bool,
    },
    RemoveMod {
        game_path: String,
        path: String,
    },
    /// Open a ZIP (a file or a downloaded archive) and say what mod is inside.
    Inspect {
        game_path: String,
        source: Archive,
    },
    Install {
        game_path: String,
        source: Archive,
    },
    Download {
        url: String,
        request_id: String,
    },
    CancelDownload(String),
    /// Forget a downloaded archive.
    Discard(String),
    MoveAppMods {
        game_path: String,
    },
    /// Ask the catalog for its list, for the update badges. `seq` comes back with the answer.
    CheckUpdates {
        seq: u32,
    },

    // The store runs these: they need the window, the toasts or the old pages.
    /// Pick a ZIP with the file dialog. The picked file comes back as `Import`.
    ChooseArchive,
    /// Open the Install page, for a queue that waits for a game.
    NavigateInstall,
    /// Read the whole game status again.
    RefreshStatus,
    /// The game folder picker.
    ChooseGame,
    /// Show the mods folder in the file manager. A failure shows a toast.
    ShowFolder(String),
    /// Show the game folder in the file manager.
    OpenGameFolder(String),
    /// Put the move guide's report on the clipboard.
    Copy(String),
    /// Open a system page: app management, Windows security, Steam verification.
    OpenSystem {
        target: &'static str,
        game_path: Option<String>,
    },
    OpenUrl(String),
}
names!(
    "Mods",
    Effect,
    LoadList,
    SetEnabled,
    RemoveMod,
    Inspect,
    Install,
    Download,
    CancelDownload,
    Discard,
    MoveAppMods,
    CheckUpdates,
    ChooseArchive,
    NavigateInstall,
    RefreshStatus,
    ChooseGame,
    ShowFolder,
    OpenGameFolder,
    Copy,
    OpenSystem,
    OpenUrl
);
