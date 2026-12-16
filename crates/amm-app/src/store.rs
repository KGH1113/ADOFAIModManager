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
use crate::{platform, shell::Shell};
use amm_domain::{Action, Effect, Env, game, logs};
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
        let snapshot = self.app.game.revision;
        for effect in amm_domain::update(&mut self.app, action, &env) {
            self.run(effect, cx);
        }
        // Pages that have not moved yet read their own copy of the game status.
        if self.app.game.revision != snapshot {
            self.sync_installation();
        }
        cx.notify();
    }

    fn env(&self) -> Env {
        Env {
            now_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            platform: self.installation.platform(),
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

            // These need the window or the old `Shell` state. They move with their features.
            Effect::Game(game::Effect::PollRunning) => self.poll_running(cx),
            Effect::Game(game::Effect::RememberGame(path)) => {
                self.prefs.game_path = Some(path);
                self.save_preferences(cx);
            }
            Effect::Game(game::Effect::RejectGame) => {
                self.notify_user("error.invalid_game", "onboarding.game.chooseHint", cx)
            }
            Effect::Logs(logs::Effect::Copy(text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text))
            }
            Effect::Logs(logs::Effect::Reveal(path)) => {
                if platform::reveal(cx, Path::new(&path)).is_err() {
                    self.notify_user("operation.failed", "operation.retry", cx)
                }
            }

            // Catalog downloads are Mods' work, and Mods has not moved: hand them to its page.
            // shared with wave C mods worker: these arms go when Mods handles the actions itself.
            Effect::Mods(amm_domain::mods::effect::Effect::DownloadFromCatalog {
                slug,
                version,
                url,
            }) => {
                if let Some(item) = self.app.catalog.release(&slug, &version, &url) {
                    crate::pages::mods::from_catalog(self, &item, cx);
                }
            }
            Effect::Mods(amm_domain::mods::effect::Effect::CancelDownload) => {
                // A preview scene has no download to stop: it only ends the "downloading" row.
                if self.preview {
                    self.busy = None;
                    cx.notify();
                } else {
                    crate::pages::mods::cancel_download(self, cx);
                }
            }
            Effect::Mods(amm_domain::mods::effect::Effect::SetCatalog(items)) => {
                self.mods.set_catalog(items)
            }

            // A preview scene supplies what the engine and the network would. Nothing else runs.
            _ if self.preview => {}

            // Everything else is the outside world: amm-effects runs it on tokio and sends
            // the resulting actions back through the inbox.
            effect => {
                let deps = self.deps.clone();
                let outbox = self.outbox.clone();
                let sink: Sink = Arc::new(move |action| {
                    let _ = outbox.send(action);
                });
                self.io
                    .spawn(async move { amm_effects::run(effect, &deps, sink).await });
            }
        }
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
