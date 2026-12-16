//! App self-updates. Construct once, after loading preferences, and observe
//! the entity from the shell. The shell owns preference persistence, busy
//! flags and network reachability. See docs/gpui-rewrite/distribution.md.
mod cache;
mod driver;
#[cfg(any(target_os = "linux", test))]
mod linux;
mod state;
#[cfg(any(windows, test))]
mod windows;

pub use driver::{MANIFEST_URL, PUBLIC_KEY};
pub use gpui_updater::{ErrorKind, Version};
pub use state::*;

use driver::{Channel, Driver};
use gpui::{AppContext, Context, Entity, Subscription, Task, Window};
use gpui_updater::{UpdateStatus, Updater};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinuxPackage {
    Deb,
    Rpm,
    AppImage,
}

pub struct AppUpdates {
    state: State,
    channel: Option<Channel>,
    updater: Option<Entity<Updater>>,
    observation: Option<Subscription>,
    #[cfg(windows)]
    _quit: Subscription,
    deadline: Option<(Instant, Task<()>)>,
    periodic: Option<Task<()>>,
}

impl AppUpdates {
    /// Use the app's version, saved language, saved automatic preference
    /// (absent means enabled) and saved notification preference. Pass the
    /// *installed* package type on Linux.
    /// Unsupported targets and ordinary debug builds make no requests.
    pub fn new(
        running: Version,
        language: impl Into<String>,
        automatic: Option<bool>,
        notify: bool,
        linux: Option<LinuxPackage>,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(windows)]
        cx.background_executor()
            .spawn(windows::cleanup(running.clone()))
            .detach();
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
        let state = State::new(
            running,
            language.into(),
            automatic,
            notify,
            channel.is_some(),
            channel.as_ref().is_some_and(Channel::needs_admin),
        );
        let mut this = Self {
            state,
            channel,
            updater: None,
            observation: None,
            #[cfg(windows)]
            _quit: cx.on_app_quit(|this, cx| {
                if this.view().phase == Phase::Downloading
                    && let Some(updater) = &this.updater
                {
                    updater.update(cx, |updater, cx| updater.cancel(cx));
                }
                std::future::ready(())
            }),
            deadline: None,
            periodic: None,
        };
        let effect = this.state.startup(Instant::now());
        this.apply(effect, cx);
        this
    }

    /// Attach the native engine lock, e.g. `.with_install_lock(move || runtime.try_update())`.
    /// A failed acquisition keeps the download for later. A successful guard
    /// is held through restart and released on installation failure.
    pub fn with_install_lock<G: 'static>(
        mut self,
        acquire: impl Fn() -> Option<G> + 'static,
    ) -> Self {
        self.state.set_install_lock(acquire);
        self
    }

    pub fn view(&self) -> &UpdateView {
        &self.state.view
    }

    pub fn set_language(&mut self, language: impl Into<String>, cx: &mut Context<Self>) {
        self.state.view.language = language.into();
        cx.notify();
    }

    /// Set these synchronously with changes to mod operations. Before
    /// starting a mod operation, reject it while phase == Installing.
    pub fn set_busy(&mut self, busy: Busy, cx: &mut Context<Self>) {
        if self.view().busy != busy {
            self.state.view.busy = busy;
            cx.notify();
        }
    }

    pub fn set_automatic(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.view().automatic == enabled {
            return;
        }
        self.state.view.automatic = enabled;
        if enabled && self.view().can_download() {
            // Turning automatic updates on fetches a release a notification already found.
            let effect = self.state.download();
            self.apply(effect, cx);
        } else if enabled {
            self.wake(cx);
        } else if !self.view().notify {
            self.periodic = None;
        }
        cx.notify();
    }

    pub fn set_notify(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.view().notify == enabled {
            return;
        }
        self.state.view.notify = enabled;
        if enabled {
            self.wake(cx);
        } else if !self.view().automatic {
            self.periodic = None;
        }
        cx.notify();
    }

    /// Download a release that a notification-only check found.
    pub fn download(&mut self, cx: &mut Context<Self>) {
        let effect = self.state.download();
        self.apply(effect, cx);
    }

    /// Register once for each window that should trigger a wake check.
    pub fn bind_window(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.wake(cx);
            }
        })
        .detach();
    }

    /// Call on network recovery, or on focus if not using bind_window.
    pub fn wake(&mut self, cx: &mut Context<Self>) {
        let effect = self.state.check(Instant::now(), false);
        self.apply(effect, cx);
    }

    /// Manual settings check and retry. Does not depend on automatic updates.
    pub fn check(&mut self, cx: &mut Context<Self>) {
        let effect = self.state.check(Instant::now(), true);
        self.apply(effect, cx);
    }

    /// Both Later and closing the startup dialog have this behavior.
    pub fn defer(&mut self, cx: &mut Context<Self>) {
        self.state.defer();
        cx.notify();
    }

    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        let effect = self.state.install(true);
        self.apply(effect, cx);
    }

    pub fn restart(&mut self, cx: &mut Context<Self>) {
        let effect = self.state.install(false);
        self.apply(effect, cx);
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.periodic = None;
        if (self.view().automatic || self.view().notify) && self.view().can_check() {
            let now = Instant::now();
            let due = now + self.state.due_in(now);
            self.periodic = Some(cx.spawn(async move |this, cx| {
                gpui::Timer::at(due).await;
                let _ = this.update(cx, |this, cx| this.wake(cx));
            }));
        }
    }

    fn set_deadline(&mut self, duration: Duration, cx: &mut Context<Self>) {
        // A relative dispatch_after timer can be coalesced by macOS.
        // Also reject results queued after this deadline on a busy UI thread.
        let at = Instant::now() + duration;
        let task = cx.spawn(async move |this, cx| {
            gpui::Timer::at(at).await;
            let _ = this.update(cx, |this, cx| {
                let effect = this.state.timeout();
                this.apply(effect, cx);
            });
        });
        self.deadline = Some((at, task));
    }

    fn start_attempt(&mut self, cx: &mut Context<Self>) -> gpui_updater::Result<()> {
        let Some(channel) = self.channel.clone() else {
            return Ok(());
        };
        let driver = Driver::new(channel, self.view().running.clone(), cx)?;
        let updater = cx.new(|cx| Updater::with_driver(driver, cx));
        self.observation = Some(cx.observe(&updater, |this, updater, cx| {
            let updater = updater.read(cx);
            let effect = if this
                .deadline
                .as_ref()
                .is_some_and(|(at, _)| Instant::now() >= *at)
            {
                this.state.timeout()
            } else {
                this.state.observe(updater.status(), updater.available())
            };
            this.apply(effect, cx);
        }));
        updater.update(cx, |updater, cx| updater.check(cx));
        self.updater = Some(updater);
        Ok(())
    }

    fn apply(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::Check => {
                self.periodic = None;
                self.set_deadline(CHECK_TIMEOUT, cx);
                if let Err(error) = self.start_attempt(cx) {
                    self.state
                        .observe(&UpdateStatus::Errored(error.into()), None);
                }
            }
            Effect::Download => {
                self.set_deadline(DOWNLOAD_TIMEOUT, cx);
                if let Some(updater) = &self.updater {
                    updater.update(cx, |updater, _| {
                        let release = updater.available().expect("Found has a release").clone();
                        updater
                            .driver_mut::<Driver>()
                            .expect("AMM driver")
                            .download(release);
                    });
                }
            }
            Effect::Install | Effect::Restart | Effect::Cancel => {
                if let Some(updater) = &self.updater {
                    updater.update(cx, |updater, cx| match effect {
                        Effect::Install => {
                            // The user can change language after deferring a download.
                            #[cfg(target_os = "linux")]
                            updater
                                .driver_mut::<Driver>()
                                .expect("AMM driver")
                                .language
                                .clone_from(&self.state.view.language);
                            updater.download_and_install(cx);
                        }
                        Effect::Restart => updater.restart(cx),
                        _ => updater.cancel(cx),
                    });
                }
            }
            Effect::None => {}
        }
        if !matches!(self.view().phase, Phase::Checking | Phase::Downloading) {
            self.deadline = None;
        }
        if self.view().can_check() {
            self.observation = None;
            self.updater = None;
            self.schedule(cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
