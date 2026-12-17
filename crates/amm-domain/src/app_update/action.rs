use super::{
    state::Busy,
    types::{UpdateStatus, Version},
};
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Action {
    /// The app started with its settings loaded: make the first check.
    Startup,
    /// The window came back to the front or the network changed.
    Wake,
    /// The periodic check timer ran out.
    CheckTick,
    /// Do what the status card's one button says: restart when ready, download when found,
    /// otherwise check.
    Primary,
    /// "Update and restart" in the startup dialog.
    Confirm,
    /// Later, or closing the startup dialog.
    Defer,
    /// The release notes in the startup dialog were opened or closed.
    ToggleNotes,
    /// The user closed the new-version toast of this release.
    CloseToast(Version),
    /// The AppImage migration notice was dismissed.
    DismissMigration,
    /// The migration notice's button: open the download page.
    OpenDownloadPage,
    /// `flow`: the saved language, automatic and notification options changed.
    SetLanguage(String),
    SetAutomatic(bool),
    SetNotify(bool),
    /// What blocks installing right now: engine work, mod downloads, imports waiting.
    SetBusy(Busy),

    /// The updater's status changed. `notes` come with the release a check found.
    Observed {
        attempt: u64,
        status: UpdateStatus,
        notes: Option<String>,
    },
    /// The deadline of a check or download ran out.
    Timeout {
        id: u64,
    },
    /// The answer to `Effect::AcquireLock`.
    LockResult(bool),
}
names!(
    "AppUpdate",
    Action,
    Startup,
    Wake,
    CheckTick,
    Primary,
    Confirm,
    Defer,
    ToggleNotes,
    CloseToast,
    DismissMigration,
    OpenDownloadPage,
    SetLanguage,
    SetAutomatic,
    SetNotify,
    SetBusy,
    Observed,
    Timeout,
    LockResult
);
