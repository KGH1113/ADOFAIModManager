//! The store: `dispatch` an `Action`, run the `Effect`s it returns.
//!
//! `Shell` is the store for now. Wave D renames it to `Store`, so everything about the flow
//! lives here as `impl Shell` and pages only call `dispatch`.
//!
//! ```text
//! dispatch(action) ─▶ amm_domain::update(&mut app, action, &env) ─▶ effects
//!      ▲                                                               │
//!      └── sink(Action) ◀── amm_effects::run (tokio) ◀─────────────────┘
//! ```
//!
//! Cancellation is not here yet, because no migrated feature needs it: a result that nobody
//! waits for any more (a log read of a game that is no longer selected, a status read that an
//! install replaced) is dropped by `update`. The first feature that must stop work (downloads)
//! adds a task table keyed by string next to `deps`, and an `Effect::<Feature>(Cancel { key })`
//! arm to `run` that aborts the entry. A preview scene never reaches `amm_effects::run`.
use crate::{pages::Page, platform, shell::Shell};
use amm_domain::{Action, Effect, Env, Platform, game, logs, mods, onboarding, settings};
use amm_effects::Sink;
use gpui::{ClipboardItem, Context, Timer};
use std::{
    path::Path,
    sync::{Arc, LazyLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc;

/// The actions that effects send back from tokio threads, waiting for the main thread.
pub(crate) type Inbox = mpsc::UnboundedReceiver<Action>;

/// `AMM_TRACE_ACTIONS=1` prints one line per action and per effect. Debug builds only.
static TRACE: LazyLock<bool> = LazyLock::new(|| {
    cfg!(debug_assertions) && std::env::var("AMM_TRACE_ACTIONS").is_ok_and(|v| v == "1")
});

impl Shell {
    /// The only way a migrated feature's state changes.
    pub fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        if *TRACE {
            eprintln!("action {}", action.name());
        }
        let env = self.env();
        let held = self.app.game.hold();
        let guide = self.app.onboarding.hold();
        for effect in amm_domain::update(&mut self.app, action, &env) {
            self.run(effect, cx);
        }
        // Pages that have not moved yet read the locale through `Shell::locale`.
        if !Arc::ptr_eq(&self.locale, &self.app.settings.locale) {
            self.locale = Arc::clone(&self.app.settings.locale);
        }
        self.mirror_game_hold(held);
        self.mirror_guide_hold(guide);
        cx.notify();
    }

    /// The pages that have not moved check `Shell::busy`. While a job of the game holds the window
    /// it shows there too, and only then: another feature's own hold is left alone.
    fn mirror_game_hold(&mut self, before: Option<&'static str>) {
        let held = self.app.game.hold();
        if held.is_some() {
            self.busy = held;
        } else if before.is_some() && self.busy == before {
            self.busy = None;
        }
    }

    /// The same for what the welcome guide holds while it saves keys or installs mods.
    fn mirror_guide_hold(&mut self, before: Option<&'static str>) {
        let held = self.app.onboarding.hold();
        if held.is_some() {
            self.busy = held;
        } else if before.is_some() && self.busy == before {
            self.busy = None;
        }
    }

    /// The platform the app runs on. A preview scene may pretend to run on another one.
    pub(crate) fn platform(&self) -> Platform {
        self.view.game.platform.unwrap_or(if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Macos
        } else {
            Platform::Linux
        })
    }

    fn env(&self) -> Env {
        Env {
            now_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            platform: self.platform(),
            preview: self.preview,
        }
    }

    fn run(&mut self, effect: Effect, cx: &mut Context<Self>) {
        if *TRACE {
            eprintln!("effect {}", effect.name());
        }
        match effect {
            Effect::After { delay_ms, then } => {
                cx.spawn(async move |this, cx| {
                    Timer::after(Duration::from_millis(delay_ms)).await;
                    let _ = this.update(cx, |s, cx| s.dispatch(*then, cx));
                })
                .detach();
            }
            Effect::OpenUrl(url) => {
                let _ = platform::open_external(cx, &url);
            }
            Effect::Quit => cx.quit(),

            // The game's effects: some need the window or the settings, a preview answers the
            // rest itself, and amm-effects runs what is left.
            Effect::Game(effect) => {
                if let Some(effect) = self.run_game(effect, cx) {
                    self.send(Effect::Game(effect));
                }
            }
            Effect::Logs(logs::Effect::Copy(text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text))
            }
            Effect::Logs(logs::Effect::Reveal(path)) => {
                if platform::reveal(cx, Path::new(&path)).is_err() {
                    self.notify_user("operation.failed", "operation.retry", cx)
                }
            }

            Effect::Mods(mods::Effect::ChooseArchive) => self.pick_archive(cx),
            Effect::Mods(mods::Effect::NavigateInstall) => self.navigate(Page::Installation, cx),
            Effect::Mods(mods::Effect::RefreshStatus) => self.refresh(cx),
            Effect::Mods(mods::Effect::ChooseGame) => self.choose_game(cx),
            Effect::Mods(mods::Effect::ShowFolder(path)) => {
                if platform::reveal(cx, Path::new(&path)).is_err() {
                    self.notify_user("operation.failed", "operation.retry", cx)
                }
            }
            Effect::Mods(mods::Effect::OpenGameFolder(path)) => {
                let _ = platform::reveal(cx, Path::new(&path));
            }
            Effect::Mods(mods::Effect::Copy(text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text))
            }
            Effect::Mods(mods::Effect::OpenSystem { target, game_path }) => {
                let path = game_path.or_else(|| self.game_path().map(str::to_owned));
                let _ = platform::open_system(cx, target, path.as_deref());
            }
            Effect::Mods(mods::Effect::OpenUrl(url)) => {
                let _ = platform::open_external(cx, &url);
            }
            Effect::Settings(settings::Effect::SaveFailed) => {
                self.notify_user("operation.failed", "operation.retry", cx)
            }

            // The welcome guide's effects that need the window.
            Effect::Onboarding(onboarding::effect::Effect::Copy(text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text))
            }
            Effect::Onboarding(onboarding::effect::Effect::OpenUrl(url)) => {
                if platform::open_external(cx, &url).is_err() {
                    self.notify_user("operation.failed", "operation.retry", cx)
                }
            }
            Effect::Onboarding(onboarding::effect::Effect::Navigate { installed }) => self
                .navigate(
                    if installed {
                        Page::Mods
                    } else {
                        Page::Installation
                    },
                    cx,
                ),

            // A preview scene supplies what the engine and the network would. Nothing else runs.
            _ if self.preview => {}

            // The updater entity lives in GPUI: it runs these and answers through the inbox.
            Effect::AppUpdate(effect) => {
                let updater = self.updater.clone();
                updater.update(cx, |updater, cx| updater.run(effect, cx));
            }

            // Everything else is the outside world: amm-effects runs it on tokio and sends
            // the resulting actions back through the inbox.
            effect => self.send(effect),
        }
    }

    /// Hand an effect to amm-effects, which runs it on tokio.
    fn send(&self, effect: Effect) {
        let deps = self.deps.clone();
        let outbox = self.outbox.clone();
        let sink: Sink = Arc::new(move |action| {
            let _ = outbox.send(action);
        });
        self.io
            .spawn(async move { amm_effects::run(effect, &deps, sink).await });
    }

    /// The part of the game's effects that needs the window, the settings or the toasts. Returns
    /// the effect when amm-effects has to run it.
    fn run_game(&mut self, effect: game::Effect, cx: &mut Context<Self>) -> Option<game::Effect> {
        use game::{Action as A, Effect as E};
        let preview = self.preview;
        match effect {
            E::RememberGame(path) => {
                self.dispatch(Action::Settings(settings::Action::RememberGame(path)), cx)
            }
            E::RejectGame => {
                self.notify_user("error.invalid_game", "onboarding.game.chooseHint", cx)
            }
            E::Notify { title, message } => self.notify_user(title, message, cx),
            E::SaveAccount { path, id } => self.dispatch(
                Action::Settings(settings::Action::RememberAccount { path, id }),
                cx,
            ),
            E::RefreshWhenIdle => {
                if !self.app.game.loading && !self.locked() {
                    self.refresh(cx);
                }
            }
            E::ChooseFolder => {
                if preview || self.locked() {
                    return None;
                }
                cx.spawn(async move |this, cx| {
                    if let Some(path) = platform::choose_game().await {
                        let _ = this.update(cx, |s, cx| {
                            if !s.locked() {
                                let target =
                                    s.status_target(Some(path.to_string_lossy().into_owned()));
                                s.dispatch(Action::Game(A::ChooseGame(target)), cx)
                            }
                        });
                    }
                })
                .detach();
            }
            E::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            E::QuitSteam(path) if !preview => {
                let _ = platform::open_system(cx, "steam_exit", Some(&path));
                self.dispatch(Action::Game(A::QuitSent), cx);
            }
            E::OpenSteam(path) if !preview => {
                let _ = platform::open_system(cx, "steam_open", Some(&path));
                self.dispatch(Action::Game(A::SteamOpened), cx);
            }
            E::StartGame { path, at, after } if !preview => {
                // Steam's log is bookmarked before the request, so older launches do not count.
                #[cfg(target_os = "linux")]
                let watch = amm_effects::os::steam::watch_launch(&path);
                #[cfg(not(target_os = "linux"))]
                let watch = None;
                let ok = platform::open_system(cx, "steam_run", Some(&path)).is_ok();
                self.dispatch(
                    Action::Game(A::LaunchSent {
                        at,
                        after,
                        ok,
                        watch,
                    }),
                    cx,
                );
            }
            E::ResendGame(path) if !preview => {
                let _ = platform::open_system(cx, "steam_run", path.as_deref());
            }
            E::OpenSystem { target, game_path } if !preview => {
                let _ = platform::open_system(cx, &target, game_path.as_deref());
            }
            E::OpenLink(url) if !preview => {
                let _ = platform::open_external(cx, &url);
            }
            E::Reveal(path) if !preview => {
                let _ = platform::reveal(cx, Path::new(&path));
            }
            E::RunUmm(run) if !preview && self.app.app_update.blocking() => {
                // The app is updating itself: the engine must not run now.
                self.dispatch(Action::Game(A::RunRefused(run.job)), cx);
            }
            #[cfg(any(debug_assertions, test))]
            effect if preview => crate::views::game::preview::mock(self, effect, cx),
            #[cfg(not(any(debug_assertions, test)))]
            effect if preview => drop(effect),
            effect => return Some(effect),
        }
        None
    }

    /// Dispatch every action that effects send, as they arrive.
    pub(crate) fn receive_actions(&self, mut inbox: Inbox, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(action) = inbox.recv().await {
                if this.update(cx, |s, cx| s.dispatch(action, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
