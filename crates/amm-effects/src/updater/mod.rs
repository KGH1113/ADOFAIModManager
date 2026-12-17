//! The app's self-update, as the executor of `amm_domain::app_update::Effect`.
//!
//! The split: every *decision* lives in `amm-domain/src/app_update`: the phase, what the
//! screens show, when to check, whether a result is stale, what to do next. This module only
//! does the *mechanics* that need GPUI or the outside world. It owns the gpui-updater entity of
//! the current attempt, the deadline and periodic-check timers (monotonic `Timer::at`, which
//! macOS does not coalesce), and the native engine lock guard. It reports back as
//! `app_update::Action`s through the `Sink`: `Observed` for every status change (tagged with
//! the attempt it belongs to), `Timeout`, `CheckTick` and `LockResult`.
//! The store calls `AppUpdates::run` for each effect on the main thread. See docs/gpui-rewrite/distribution.md.
mod cache;
pub mod convert;
mod driver;
#[cfg(any(target_os = "linux", test))]
mod linux;
mod network;
#[cfg(any(windows, test))]
mod windows;

pub use driver::{MANIFEST_URL, PUBLIC_KEY};
pub use gpui_updater::Version;
pub use network::network_route;

use crate::Sink;
use amm_domain::{
    Action,
    app_update::{self, Effect, UpdateStatus},
};
use driver::{Channel, Driver};
use gpui::{AppContext, Context, Entity, Subscription, Task};
use gpui_updater::Updater;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinuxPackage {
    Deb,
    Rpm,
    AppImage,
}

type Guard = Box<dyn std::any::Any>;

pub struct AppUpdates {
    running: Version,
    channel: Option<Channel>,
    sink: Sink,
    /// The attempt the current updater entity belongs to.
    attempt: u64,
    updater: Option<Entity<Updater>>,
    observation: Option<Subscription>,
    #[cfg(windows)]
    _quit: Subscription,
    deadline: Option<Task<()>>,
    periodic: Option<Task<()>>,
    acquire: Option<Box<dyn Fn() -> Option<Guard>>>,
    guard: Option<Guard>,
}

impl AppUpdates {
    /// `running` is the app's version. Pass the *installed* package type on Linux.
    /// Unsupported targets and ordinary debug builds make no requests: `enabled` is false.
    pub fn new(
        running: Version,
        linux: Option<LinuxPackage>,
        sink: Sink,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(windows)]
        cx.background_executor()
            .spawn(windows::cleanup(running.clone()))
            .detach();
        #[cfg(not(windows))]
        let _ = cx;
        let channel = Channel::for_build(linux);
        #[cfg(feature = "test-updates")]
        if std::env::var_os("AMM_PACKAGE_DIAGNOSTICS").is_some() {
            eprintln!(
                "AMM pid={} version={running} executable={:?} package={linux:?} updates={}",
                std::process::id(),
                std::env::current_exe(),
                channel.is_some()
            );
        }
        Self {
            running,
            channel,
            sink,
            attempt: 0,
            updater: None,
            observation: None,
            #[cfg(windows)]
            _quit: cx.on_app_quit(|this, cx| {
                if let Some(updater) = &this.updater
                    && matches!(
                        updater.read(cx).status(),
                        gpui_updater::UpdateStatus::Downloading { .. }
                    )
                {
                    updater.update(cx, |updater, cx| updater.cancel(cx));
                }
                std::future::ready(())
            }),
            deadline: None,
            periodic: None,
            acquire: None,
            guard: None,
        }
    }

    /// Attach the native engine lock, e.g. `.with_install_lock(move || runtime.try_update())`.
    /// A failed acquisition keeps the download for later. A successful guard
    /// is held through restart and released on installation failure.
    pub fn with_install_lock<G: 'static>(
        mut self,
        acquire: impl Fn() -> Option<G> + 'static,
    ) -> Self {
        self.acquire = Some(Box::new(move || {
            acquire().map(|guard| Box::new(guard) as Guard)
        }));
        self
    }

    /// Whether this build and platform can update at all.
    pub fn enabled(&self) -> bool {
        self.channel.is_some()
    }

    /// Whether installing needs an administrator password (deb and rpm).
    pub fn needs_admin(&self) -> bool {
        self.channel.as_ref().is_some_and(Channel::needs_admin)
    }

    fn send(&self, action: app_update::Action) {
        (self.sink)(Action::AppUpdate(action));
    }

    /// Carry out one effect the state machine asked for.
    pub fn run(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::Check { attempt } => {
                if let Err(error) = self.start_attempt(attempt, cx) {
                    self.send(app_update::Action::Observed {
                        attempt,
                        status: UpdateStatus::Errored(convert::error(
                            &gpui_updater::UpdateError::from(error),
                        )),
                        notes: None,
                    });
                }
            }
            Effect::Download => {
                let missing = self.updater.as_ref().is_some_and(|updater| {
                    updater.update(cx, |updater, _| {
                        let Some(release) = updater.available().cloned() else {
                            return true;
                        };
                        updater
                            .driver_mut::<Driver>()
                            .expect("AMM driver")
                            .download(release);
                        false
                    })
                });
                if missing {
                    // The updater lost the release it found. Report it as a failure.
                    self.send(app_update::Action::Observed {
                        attempt: self.attempt,
                        status: UpdateStatus::Errored(app_update::UpdateError::new(
                            app_update::ErrorKind::Other,
                            "the release to download is missing",
                        )),
                        notes: None,
                    });
                }
            }
            Effect::Install { language } => {
                if let Some(updater) = &self.updater {
                    updater.update(cx, |updater, cx| {
                        // The user can change language after deferring a download.
                        #[cfg(target_os = "linux")]
                        updater
                            .driver_mut::<Driver>()
                            .expect("AMM driver")
                            .language
                            .clone_from(&language);
                        #[cfg(not(target_os = "linux"))]
                        let _ = &language;
                        updater.download_and_install(cx);
                    });
                }
            }
            Effect::Restart => {
                if let Some(updater) = &self.updater {
                    updater.update(cx, |updater, cx| updater.restart(cx));
                }
            }
            Effect::Cancel => {
                if let Some(updater) = &self.updater {
                    updater.update(cx, |updater, cx| updater.cancel(cx));
                }
            }
            Effect::ResetAttempt => {
                self.observation = None;
                self.updater = None;
            }
            Effect::AcquireLock => {
                let guard = self.acquire.as_ref().and_then(|acquire| acquire());
                let acquired = self.acquire.is_none() || guard.is_some();
                if guard.is_some() {
                    self.guard = guard;
                }
                self.send(app_update::Action::LockResult(acquired));
            }
            Effect::ReleaseLock => self.guard = None,
            Effect::SetDeadline { id, ms } => {
                // A relative dispatch_after timer can be coalesced by macOS.
                let at = Instant::now() + Duration::from_millis(ms);
                self.deadline = Some(self.timer(at, app_update::Action::Timeout { id }, cx));
            }
            Effect::ClearDeadline => self.deadline = None,
            Effect::Schedule { in_ms } => {
                let at = Instant::now() + Duration::from_millis(in_ms);
                self.periodic = Some(self.timer(at, app_update::Action::CheckTick, cx));
            }
            Effect::Unschedule => self.periodic = None,
        }
    }

    fn timer(&self, at: Instant, action: app_update::Action, cx: &mut Context<Self>) -> Task<()> {
        let sink = self.sink.clone();
        cx.spawn(async move |_, _| {
            gpui::Timer::at(at).await;
            sink(Action::AppUpdate(action));
        })
    }

    fn start_attempt(&mut self, attempt: u64, cx: &mut Context<Self>) -> gpui_updater::Result<()> {
        let Some(channel) = self.channel.clone() else {
            return Ok(());
        };
        let driver = Driver::new(channel, self.running.clone(), cx)?;
        let updater = cx.new(|cx| Updater::with_driver(driver, cx));
        self.attempt = attempt;
        self.observation = Some(cx.observe(&updater, move |this, updater, cx| {
            let updater = updater.read(cx);
            let status = convert::status(updater.status());
            // Only the release a check found has notes the state machine reads.
            let notes = match status {
                UpdateStatus::Available(_) => updater.available().and_then(|r| r.notes.clone()),
                _ => None,
            };
            this.send(app_update::Action::Observed {
                attempt,
                status,
                notes,
            });
        }));
        updater.update(cx, |updater, cx| updater.check(cx));
        self.updater = Some(updater);
        Ok(())
    }
}
