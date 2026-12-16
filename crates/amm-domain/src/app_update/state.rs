//! What the app update state machine decides. It holds everything the screens show and every
//! rule about what to do next. `amm-effects/src/updater` only carries the decisions out.
use super::types::{ErrorKind, UpdateError, UpdateStatus, Version};
use std::time::Duration;

pub const CHECK_INTERVAL: Duration = Duration::from_secs(30 * 60);
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Busy {
    pub engine: bool,
    pub mod_download: bool,
    /// Include both queued and pending imports.
    pub import_confirmation: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    /// A notification-only check found a release. Nothing downloads until `download`.
    Available,
    Downloading,
    Ready,
    Installing,
    Error,
}

/// What the state machine wants next. `update` turns each into the effects that carry it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    None,
    Check,
    Download,
    /// Take the native engine lock before installing.
    Lock,
    Install,
    Restart,
    Cancel,
    /// The lock was granted too late to be used.
    ReleaseLock,
}

/// The native engine lock. It is held from installation through the restart.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lock {
    #[default]
    Free,
    Acquiring,
    Held,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadline {
    pub id: u64,
    pub at_ms: u64,
}

pub const TITLE_KEY: &str = "updates.title";
pub const CONFIRM_TITLE_KEY: &str = "updates.confirmTitle";
pub const CONFIRM_DESCRIPTION_KEY: &str = "updates.confirmDescription";
pub const LATER_KEY: &str = "updates.later";
pub const NOTES_KEY: &str = "updates.notes";
pub const AUTO_UPDATE_KEY: &str = "settings.autoUpdate";
pub const AUTO_UPDATE_HINT_KEY: &str = "settings.autoUpdateHint";
pub const NOTIFY_KEY: &str = "settings.updateNotify";
pub const NOTIFY_HINT_KEY: &str = "settings.updateNotifyHint";
/// Where the release downloads are, for the AppImage migration notice.
pub const DOWNLOAD_PAGE: &str = "https://github.com/KGH1113/ADOFAIModManager/releases/latest";
pub const LAST_APPIMAGE: &str = "0.2.6";

/// Feed these keys to the active locale, interpolating `version` with `available`. Never show
/// the raw diagnostic as UI copy.
#[derive(Debug, Clone)]
pub struct State {
    pub language: String,
    pub running: Version,
    pub automatic: bool,
    /// Check on the automatic schedule and stop at Available when `automatic` is off.
    pub notify: bool,
    pub enabled: bool,
    pub phase: Phase,
    pub startup: bool,
    pub available: Option<Version>,
    pub notes: Option<String>,
    pub progress: Option<(u64, Option<u64>)>,
    pub error: Option<UpdateError>,
    pub busy: Busy,
    pub needs_admin: bool,
    /// A check finished and found nothing newer.
    pub checked: bool,

    /// A Linux AppImage install, which this app can no longer update in place.
    pub appimage: bool,
    /// The package type to recommend in the AppImage migration notice.
    pub recommended: Option<&'static str>,
    pub migration_open: bool,
    /// The release notes are expanded in the startup dialog.
    pub notes_open: bool,
    /// The release whose new-version toast was closed. Closing never repeats it this run.
    pub toast_closed: Option<Version>,

    /// When the last check began (`Env::now_ms`).
    pub last_check_ms: Option<u64>,
    /// Download what the current check finds: automatic updates or a manual check.
    fetch: bool,
    pub lock: Lock,
    /// Which attempt (one `Effect::Check` and what follows it) results belong to.
    pub attempt: u64,
    pub attempt_live: bool,
    pub deadline: Option<Deadline>,
    deadline_seq: u64,
    /// The time the periodic check timer was set for.
    pub scheduled: Option<u64>,
}

impl Default for State {
    fn default() -> Self {
        Self::new(Version::new(0, 0, 0), "en".into(), None, true, false, false)
    }
}

impl State {
    pub fn new(
        running: Version,
        language: String,
        automatic: Option<bool>,
        notify: bool,
        enabled: bool,
        needs_admin: bool,
    ) -> Self {
        Self {
            language,
            running,
            automatic: automatic.unwrap_or(true),
            notify,
            enabled,
            phase: Phase::Idle,
            startup: false,
            available: None,
            notes: None,
            progress: None,
            error: None,
            busy: Busy::default(),
            needs_admin,
            checked: false,
            appimage: false,
            recommended: None,
            migration_open: false,
            notes_open: false,
            toast_closed: None,
            last_check_ms: None,
            fetch: false,
            lock: Lock::Free,
            attempt: 0,
            attempt_live: false,
            deadline: None,
            deadline_seq: 0,
            scheduled: None,
        }
    }

    /// A legacy AppImage cannot update itself, so the app explains the move to a package.
    pub fn with_appimage(mut self, recommended: Option<&'static str>) -> Self {
        self.appimage = true;
        self.recommended = recommended;
        self.migration_open = true;
        self
    }

    pub fn blocking(&self) -> bool {
        self.startup || self.phase == Phase::Installing
    }

    pub fn confirming(&self) -> bool {
        self.startup && self.phase == Phase::Ready
    }

    pub fn admin_warning_key(&self) -> Option<&'static str> {
        (self.needs_admin && self.confirming()).then_some("updates.confirmAdmin")
    }

    pub fn status_key(&self) -> &'static str {
        if self.error.is_some() {
            return "updates.error";
        }
        match self.phase {
            Phase::Idle if self.checked => "updates.current",
            Phase::Idle if self.automatic => "updates.hint",
            Phase::Idle if self.notify => "updates.hintNotify",
            Phase::Idle => "updates.hintManual",
            Phase::Checking => "updates.checking",
            Phase::Available => "updates.available",
            Phase::Downloading => "updates.downloading",
            Phase::Ready => "updates.ready",
            Phase::Installing => "updates.installing",
            Phase::Error => "updates.error",
        }
    }

    pub fn action_key(&self) -> &'static str {
        match self.phase {
            Phase::Ready => "updates.restart",
            Phase::Available => "updates.download",
            Phase::Error => "updates.retry",
            _ => "updates.check",
        }
    }

    pub fn can_download(&self) -> bool {
        self.phase == Phase::Available
    }

    pub fn can_restart(&self) -> bool {
        self.phase == Phase::Ready && self.busy == Busy::default()
    }

    pub fn can_check(&self) -> bool {
        self.enabled && matches!(self.phase, Phase::Idle | Phase::Error)
    }

    pub fn due_in(&self, now_ms: u64) -> Duration {
        self.last_check_ms.map_or(Duration::ZERO, |last| {
            CHECK_INTERVAL.saturating_sub(Duration::from_millis(now_ms.saturating_sub(last)))
        })
    }

    pub fn check(&mut self, now_ms: u64, manual: bool) -> Step {
        if !self.can_check()
            || (!manual && (!(self.automatic || self.notify) || !self.due_in(now_ms).is_zero()))
        {
            return Step::None;
        }
        self.last_check_ms = Some(now_ms);
        self.fetch = manual || self.automatic;
        self.phase = Phase::Checking;
        self.error = None;
        self.available = None;
        self.notes = None;
        self.notes_open = false;
        Step::Check
    }

    pub fn startup(&mut self, now_ms: u64) -> Step {
        if self.last_check_ms.is_some() {
            return Step::None;
        }
        let step = self.check(now_ms, false);
        // Only automatic updates hold the window for a startup offer; notifications never block.
        self.startup = step == Step::Check && self.automatic;
        step
    }

    /// Start downloading a release found by a notification-only check.
    pub fn download(&mut self) -> Step {
        if self.phase != Phase::Available {
            return Step::None;
        }
        self.fetch = true;
        self.phase = Phase::Downloading;
        self.error = None;
        Step::Download
    }

    /// Both Later and closing the startup dialog have this behavior.
    pub fn defer(&mut self) {
        if self.phase != Phase::Installing {
            self.startup = false;
        }
    }

    /// Ask to install. The native engine lock comes first: `Step::Lock` is answered by `locked`.
    pub fn install(&mut self, from_dialog: bool) -> Step {
        if from_dialog != self.confirming() || self.phase != Phase::Ready {
            return Step::None;
        }
        if !self.can_restart() {
            self.defer();
            return Step::None;
        }
        if self.lock != Lock::Free {
            return Step::None;
        }
        self.lock = Lock::Acquiring;
        Step::Lock
    }

    /// The answer to `Step::Lock`: whether the native engine lock was taken.
    pub fn locked(&mut self, acquired: bool) -> Step {
        if self.lock != Lock::Acquiring {
            return if acquired {
                Step::ReleaseLock
            } else {
                Step::None
            };
        }
        if !acquired {
            self.lock = Lock::Free;
            self.defer();
            return Step::None;
        }
        // Something started while the lock was being taken. Give it back and keep the download.
        if self.phase != Phase::Ready || !self.can_restart() {
            self.lock = Lock::Free;
            self.defer();
            return Step::ReleaseLock;
        }
        self.lock = Lock::Held;
        self.phase = Phase::Installing;
        self.error = None;
        Step::Install
    }

    fn fail(&mut self, error: UpdateError) {
        self.lock = Lock::Free;
        self.phase = if self.phase == Phase::Installing && error.kind() != ErrorKind::Verification {
            Phase::Ready
        } else {
            Phase::Error
        };
        self.startup = false;
        self.progress = None;
        // A dismissed authorization dialog leaves the verified installer
        // available for an explicit retry without replaying startup consent.
        self.error = match (self.phase, error.kind()) {
            (Phase::Ready, ErrorKind::Cancelled) => None,
            _ => Some(error),
        };
    }

    pub fn timeout(&mut self) -> Step {
        if matches!(self.phase, Phase::Checking | Phase::Downloading) {
            self.fail(UpdateError::new(
                ErrorKind::Network,
                "update deadline exceeded",
            ));
            Step::Cancel
        } else {
            Step::None
        }
    }

    /// The driver's status changed. `notes` are the release notes of the release a check found.
    pub fn observe(&mut self, status: &UpdateStatus, notes: Option<String>) -> Step {
        match (self.phase, status) {
            (Phase::Checking, UpdateStatus::UpToDate) => {
                self.checked = true;
                self.startup = false;
                self.phase = Phase::Idle;
            }
            (Phase::Checking, UpdateStatus::Available(version)) => {
                self.available = Some(version.clone());
                self.notes = notes;
                if !self.fetch {
                    self.startup = false;
                    self.phase = Phase::Available;
                    return Step::None;
                }
                self.phase = Phase::Downloading;
                return Step::Download;
            }
            (Phase::Downloading, UpdateStatus::Downloading { downloaded, total }) => {
                self.progress = Some((*downloaded, *total));
            }
            // The AMM driver re-emits Found only after successful verification.
            (Phase::Downloading, UpdateStatus::Available(_)) => {
                self.progress = None;
                self.phase = Phase::Ready;
            }
            (Phase::Installing, UpdateStatus::Staged(_)) => return Step::Restart,
            (
                Phase::Checking | Phase::Downloading | Phase::Installing,
                UpdateStatus::Errored(error),
            ) => self.fail(error.clone()),
            _ => {}
        }
        Step::None
    }

    pub(super) fn next_deadline(&mut self, now_ms: u64, after: Duration) -> Deadline {
        self.deadline_seq += 1;
        let deadline = Deadline {
            id: self.deadline_seq,
            at_ms: now_ms + after.as_millis() as u64,
        };
        self.deadline = Some(deadline);
        deadline
    }
}
