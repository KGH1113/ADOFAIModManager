use gpui_updater::{ErrorKind, Release, UpdateError, UpdateStatus, Version};
use std::time::{Duration, Instant};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Checking,
    /// A notification-only check found a release. Nothing downloads until `download`.
    Available,
    Downloading,
    Ready,
    Installing,
    Error,
}

/// Feed these keys to the shell's already-loaded translator, interpolating
/// `version` with `available`. Never show the raw diagnostic as UI copy.
#[derive(Debug)]
pub struct UpdateView {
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
    needs_admin: bool,
    checked: bool,
}

impl UpdateView {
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

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    None,
    Check,
    Download,
    Install,
    Restart,
    Cancel,
}

type Guard = Box<dyn std::any::Any>;

pub(crate) struct State {
    pub view: UpdateView,
    last_check: Option<Instant>,
    acquire: Option<Box<dyn Fn() -> Option<Guard>>>,
    install_guard: Option<Guard>,
    /// Download what the current check finds: automatic updates or a manual check.
    fetch: bool,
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
            view: UpdateView {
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
            },
            last_check: None,
            acquire: None,
            install_guard: None,
            fetch: false,
        }
    }

    pub fn due_in(&self, now: Instant) -> Duration {
        self.last_check.map_or(Duration::ZERO, |last| {
            CHECK_INTERVAL.saturating_sub(now.duration_since(last))
        })
    }

    pub fn check(&mut self, now: Instant, manual: bool) -> Effect {
        if !self.view.can_check()
            || (!manual
                && (!(self.view.automatic || self.view.notify) || !self.due_in(now).is_zero()))
        {
            return Effect::None;
        }
        self.last_check = Some(now);
        self.fetch = manual || self.view.automatic;
        self.view.phase = Phase::Checking;
        self.view.error = None;
        self.view.available = None;
        self.view.notes = None;
        Effect::Check
    }

    pub fn startup(&mut self, now: Instant) -> Effect {
        if self.last_check.is_some() {
            return Effect::None;
        }
        let effect = self.check(now, false);
        // Only automatic updates hold the window for a startup offer; notifications never block.
        self.view.startup = effect == Effect::Check && self.view.automatic;
        effect
    }

    /// Start downloading a release found by a notification-only check.
    pub fn download(&mut self) -> Effect {
        if self.view.phase != Phase::Available {
            return Effect::None;
        }
        self.fetch = true;
        self.view.phase = Phase::Downloading;
        self.view.error = None;
        Effect::Download
    }

    pub fn defer(&mut self) {
        if self.view.phase != Phase::Installing {
            self.view.startup = false;
        }
    }

    pub fn set_install_lock<G: 'static>(&mut self, acquire: impl Fn() -> Option<G> + 'static) {
        self.acquire = Some(Box::new(move || {
            acquire().map(|guard| Box::new(guard) as Guard)
        }));
    }

    pub fn install(&mut self, from_dialog: bool) -> Effect {
        if from_dialog != self.view.confirming() || self.view.phase != Phase::Ready {
            return Effect::None;
        }
        if !self.view.can_restart() {
            self.defer();
            return Effect::None;
        }
        if let Some(acquire) = &self.acquire {
            let Some(guard) = acquire() else {
                self.defer();
                return Effect::None;
            };
            self.install_guard = Some(guard);
        }
        self.view.phase = Phase::Installing;
        self.view.error = None;
        Effect::Install
    }

    fn fail(&mut self, error: UpdateError) {
        self.install_guard = None;
        self.view.phase =
            if self.view.phase == Phase::Installing && error.kind() != ErrorKind::Verification {
                Phase::Ready
            } else {
                Phase::Error
            };
        self.view.startup = false;
        self.view.progress = None;
        // A dismissed authorization dialog leaves the verified installer
        // available for an explicit retry without replaying startup consent.
        self.view.error = match (self.view.phase, error.kind()) {
            (Phase::Ready, ErrorKind::Cancelled) => None,
            _ => Some(error),
        };
    }

    pub fn timeout(&mut self) -> Effect {
        if matches!(self.view.phase, Phase::Checking | Phase::Downloading) {
            self.fail(UpdateError::new(
                ErrorKind::Network,
                "update deadline exceeded",
            ));
            Effect::Cancel
        } else {
            Effect::None
        }
    }

    pub fn observe(&mut self, status: &UpdateStatus, release: Option<&Release>) -> Effect {
        match (self.view.phase, status) {
            (Phase::Checking, UpdateStatus::UpToDate) => {
                self.view.checked = true;
                self.view.startup = false;
                self.view.phase = Phase::Idle;
            }
            (Phase::Checking, UpdateStatus::Available(version)) => {
                self.view.available = Some(version.clone());
                self.view.notes = release.and_then(|r| r.notes.clone());
                if !self.fetch {
                    self.view.startup = false;
                    self.view.phase = Phase::Available;
                    return Effect::None;
                }
                self.view.phase = Phase::Downloading;
                return Effect::Download;
            }
            (Phase::Downloading, UpdateStatus::Downloading { downloaded, total }) => {
                self.view.progress = Some((*downloaded, *total));
            }
            // The AMM driver re-emits Found only after successful verification.
            (Phase::Downloading, UpdateStatus::Available(_)) => {
                self.view.progress = None;
                self.view.phase = Phase::Ready;
            }
            (Phase::Installing, UpdateStatus::Staged(_)) => return Effect::Restart,
            (
                Phase::Checking | Phase::Downloading | Phase::Installing,
                UpdateStatus::Errored(error),
            ) => self.fail(error.clone()),
            _ => {}
        }
        Effect::None
    }
}
