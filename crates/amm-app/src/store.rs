//! The store: the one GPUI entity that holds the app's state and runs the flow.
//!
//! ```text
//! dispatch(action) ─▶ amm_domain::update(&mut app, action, &env) ─▶ effects
//!      ▲                                                               │
//!      └── sink(Action) ◀── amm_effects::run (tokio) ◀─────────────────┘
//! ```
//!
//! `dispatch` is the only way `app` changes. An effect that needs the window (clipboard, file
//! pickers, links, timers) runs here; the rest goes to amm-effects on tokio and comes back as an
//! action through the inbox. Views only read `app` and `view`, and only call `dispatch`.
//!
//! Cancellation is not here yet, because no feature needs it: a result that nobody waits for any
//! more (a log read of a game that is no longer selected, a status read that an install
//! replaced) is dropped by `update`. The first feature that must stop work adds a task table
//! keyed by string next to `deps`, and an `Effect::<Feature>(Cancel { key })` arm to `run` that
//! aborts the entry. A preview scene never reaches `amm_effects::run`.
use crate::{
    platform::{self, Instance, window::Constraints},
    views,
};
use amm_domain::{
    Action, AppState, Effect, Env, Page, Platform, catalog,
    game::{self, action::Target},
    i18n::Locale,
    logs, mods, onboarding, settings,
    settings::Settings,
    ui,
};
use amm_effects::{
    Deps, Runtime, Sink, os::system_locale, storage::settings_file, updater::AppUpdates,
};
use gpui::{ClipboardItem, Context, Entity, FocusHandle, Timer, Window};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{runtime::Handle, sync::mpsc as inbox_channel};

/// The actions that effects send back from tokio threads, waiting for the main thread.
pub(crate) type Inbox = inbox_channel::UnboundedReceiver<Action>;

/// `AMM_TRACE_ACTIONS=1` prints one line per action and per effect. Debug builds only.
static TRACE: LazyLock<bool> = LazyLock::new(|| {
    cfg!(debug_assertions) && std::env::var("AMM_TRACE_ACTIONS").is_ok_and(|v| v == "1")
});

/// The app's state and what it needs to run the flow. Views get `&Store` to read and
/// `Context<Store>` to dispatch.
pub struct Store {
    pub backend: Arc<Runtime>,
    pub io: Handle,
    /// State of the features that moved to the one-way flow. Change it with `dispatch`.
    pub app: AppState,
    pub(crate) deps: Deps,
    pub(crate) outbox: tokio::sync::mpsc::UnboundedSender<amm_domain::Action>,
    pub preview: bool,
    /// What only the window needs for the screens that moved to `views`.
    pub view: views::ViewState,
    /// The app updater, which the store runs the `app_update` effects on.
    pub(crate) updater: Entity<AppUpdates>,
    pub(crate) focus: FocusHandle,
    bounds: Constraints,
}

impl Store {
    pub fn new(
        settings_file: PathBuf,
        prefs: Settings,
        locale: Locale,
        io: Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let preview = views::preview_enabled();
        let backend: Arc<Runtime> = Arc::default();
        let deps = Deps {
            runtime: Arc::clone(&backend),
            settings: settings_file::Saver::new(settings_file),
        };
        let (outbox, inbox) = tokio::sync::mpsc::unbounded_channel();
        let sink: amm_effects::Sink = {
            let outbox = outbox.clone();
            Arc::new(move |action| {
                let _ = outbox.send(action);
            })
        };
        let updater = views::app_update::controller(Arc::clone(&backend), sink, cx);
        let app = AppState {
            settings: settings::State {
                prefs: prefs.clone(),
                locale: Arc::new(locale),
                system_locale: system_locale(),
                saves: 0,
            },
            ..AppState::default()
        };
        let mut app = app;
        app.app_update = views::app_update::state(&updater, &prefs, &app.settings.locale, cx);
        let mut store = Self {
            updater,
            io,
            backend,
            app,
            deps,
            outbox,
            preview,
            focus,
            bounds: Constraints::default(),
            view: Default::default(),
        };
        store.receive_actions(inbox, cx);
        store.resize(window, cx);
        cx.observe_window_bounds(window, Self::resize).detach();
        cx.observe_window_activation(window, |this, w, cx| {
            if w.is_window_active() {
                this.dispatch(Action::Game(game::Action::StatusTick), cx);
            }
        })
        .detach();
        #[cfg(debug_assertions)]
        views::mods::preview::prepare(&mut store, cx);
        if !store.preview || !store.app.game.loaded() {
            store.refresh(cx);
        }
        #[cfg(debug_assertions)]
        views::catalog::preview::init(&mut store, cx);
        views::onboarding::initialize(&mut store, window, cx);
        views::app_update::start(&mut store, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                Timer::after(Duration::from_secs(2)).await;
                if this
                    .update_in(cx, |s, w, cx| {
                        if w.is_window_active() || s.launch_pending() {
                            s.dispatch(Action::Game(game::Action::StatusTick), cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        store
    }

    fn resize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bounds.apply(window, cx);
        let compact = window.viewport_size().height <= window.rem_size() * (700. / 16.);
        if compact != self.app.ui.compact {
            self.dispatch(Action::Ui(ui::Action::SetCompact(compact)), cx);
        }
        cx.notify();
    }

    pub fn t(&self, key: &str) -> String {
        self.app.settings.t(key)
    }

    pub fn locked(&self) -> bool {
        self.app.locked()
    }
    /// One gate for page shortcuts and background ZIP queue dispatch.
    pub(crate) fn modal_open(&self) -> bool {
        self.app.modal()
    }
    pub fn enqueue(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let files = paths.iter().map(|p| p.to_string_lossy().into_owned());
        self.dispatch(Action::Mods(mods::Action::Import(files.collect())), cx);
        if self.modal_open() {
            cx.notify();
        } else {
            self.dispatch(Action::Ui(ui::Action::Navigate(Page::Mods)), cx);
        }
    }
    pub fn pick_archive(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if let Some(path) = platform::choose_archive().await {
                let _ = this.update(cx, |s, cx| s.enqueue(platform::archives([path]), cx));
            }
        })
        .detach();
    }
    pub(crate) fn receive_open_events(
        &self,
        instance: Instance,
        rx: mpsc::Receiver<Vec<PathBuf>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let mut instance = instance;
            loop {
                Timer::after(Duration::from_millis(400)).await;
                let (owner, drained) = cx
                    .background_executor()
                    .spawn(async move {
                        let batch = instance.drain();
                        (instance, batch)
                    })
                    .await;
                instance = owner;
                let mut event = drained.unwrap_or_else(|e| {
                    eprintln!("File import: {e}");
                    None
                });
                for paths in rx.try_iter() {
                    event.get_or_insert_with(Vec::new).extend(paths);
                }
                if let Some(paths) = event
                    && this
                        .update_in(cx, |s, w, cx| {
                            s.enqueue(platform::archives(paths), cx);
                            w.activate_window();
                            cx.activate(true);
                        })
                        .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// The only way a migrated feature's state changes.
    pub fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        if *TRACE {
            eprintln!("action {}", action.name());
        }
        let navigated = matches!(action, Action::Ui(ui::Action::Navigate(_)));
        let env = self.env();
        let effects = amm_domain::update(&mut self.app, action, &env);
        if *TRACE && navigated {
            for applied in &self.app.ui.applied {
                eprintln!("  flow {applied}");
            }
        }
        for effect in effects {
            self.run(effect, cx);
        }
        cx.notify();
    }

    /// Show the dismissible toast.
    fn notify(&mut self, title: &'static str, message: &'static str, cx: &mut Context<Self>) {
        self.dispatch(Action::Ui(ui::Action::Notify { title, message }), cx);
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
                    self.notify("operation.failed", "operation.retry", cx)
                }
            }

            Effect::Mods(mods::Effect::ChooseArchive) => self.pick_archive(cx),
            Effect::Mods(mods::Effect::NavigateInstall) => {
                self.dispatch(Action::Ui(ui::Action::Navigate(Page::Install)), cx)
            }
            Effect::Mods(mods::Effect::RefreshStatus) => self.refresh(cx),
            Effect::Mods(mods::Effect::ChooseGame) => self.choose_game(cx),
            Effect::Mods(mods::Effect::ShowFolder(path)) => {
                if platform::reveal(cx, Path::new(&path)).is_err() {
                    self.notify("operation.failed", "operation.retry", cx)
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
            Effect::Catalog(catalog::effect::Effect::DecodeArtwork { url, bytes }) => {
                crate::views::catalog::decode_artwork(self, url, bytes, cx)
            }
            Effect::Settings(settings::Effect::SaveFailed) => {
                self.notify("operation.failed", "operation.retry", cx)
            }

            // The welcome guide's effects that need the window.
            Effect::Onboarding(onboarding::effect::Effect::Copy(text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text))
            }
            Effect::Onboarding(onboarding::effect::Effect::OpenUrl(url)) => {
                if platform::open_external(cx, &url).is_err() {
                    self.notify("operation.failed", "operation.retry", cx)
                }
            }
            Effect::Onboarding(onboarding::effect::Effect::Navigate { installed }) => {
                let page = if installed { Page::Mods } else { Page::Install };
                self.dispatch(Action::Ui(ui::Action::Navigate(page)), cx)
            }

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
            E::RejectGame => self.notify("error.invalid_game", "onboarding.game.chooseHint", cx),
            E::Notify { title, message } => self.notify(title, message, cx),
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

    pub fn game_path(&self) -> Option<&str> {
        self.app
            .game
            .app_path()
            .or(self.app.settings.prefs.game_path.as_deref())
    }
    pub fn installed(&self) -> bool {
        self.app.game.installed()
    }

    /// What a status read needs from the saved settings.
    pub(crate) fn status_target(&self, chosen: Option<String>) -> Target {
        Target {
            game_path: chosen.or_else(|| self.app.settings.prefs.game_path.clone()),
            account: self.app.settings.prefs.account.clone(),
        }
    }
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.preview {
            #[cfg(any(debug_assertions, test))]
            self.preview_installation(cx);
            cx.notify();
            return;
        }
        let target = self.status_target(None);
        self.dispatch(Action::Game(game::Action::RefreshStatus(target)), cx)
    }
}
