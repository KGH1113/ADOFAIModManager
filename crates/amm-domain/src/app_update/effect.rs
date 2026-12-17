use crate::trace::names;

/// What `amm-effects/src/updater` does for the state machine. The store runs every one of
/// these on the updater entity, because it lives in GPUI and sends its answers back as
/// `Action::Observed`, `Timeout`, `Wake` and `LockResult`.
#[derive(Debug, Clone)]
pub enum Effect {
    /// Start a new attempt: build the updater and ask for the latest release.
    Check {
        attempt: u64,
    },
    /// Download the release the check found.
    Download,
    /// Install the downloaded release. Linux reads the language for the password dialog.
    Install {
        language: String,
    },
    /// Start the installed release.
    Restart,
    /// Stop what the updater is doing.
    Cancel,
    /// Throw the attempt away so the next check starts clean.
    ResetAttempt,
    /// Try to take the native engine lock; `Action::LockResult` says if it worked.
    AcquireLock,
    ReleaseLock,
    /// After `ms`, send `Action::Timeout { id }`. Replaces the earlier deadline.
    SetDeadline {
        id: u64,
        ms: u64,
    },
    ClearDeadline,
    /// After `in_ms`, send `Action::Wake`. Replaces the earlier timer.
    Schedule {
        in_ms: u64,
    },
    Unschedule,
}
names!(
    "AppUpdate",
    Effect,
    Check,
    Download,
    Install,
    Restart,
    Cancel,
    ResetAttempt,
    AcquireLock,
    ReleaseLock,
    SetDeadline,
    ClearDeadline,
    Schedule,
    Unschedule
);
