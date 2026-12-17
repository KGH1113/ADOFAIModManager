use crate::ui::{column, row};
use crate::{
    pages::{self, Page},
    platform::{self, Instance, window::Constraints},
    ui::{self, theme::*},
    views,
};
use amm_domain::{
    Action, AppState, app_update, catalog, game, logs, mods, settings, ui as ui_state,
};
use amm_domain::{i18n::Locale, settings::Settings};
use amm_effects::{Deps, Runtime, os::system_locale, storage::settings_file, updater::AppUpdates};
use gpui::{prelude::*, *};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};
use tokio::runtime::Handle;
use tokio_util::task::AbortOnDropHandle;

/// All pages share this entity. Page-specific fields live in their own module's State.
pub struct Shell {
    /// Read-only alias of `app.settings.locale` for the pages that have not moved yet. `dispatch`
    /// keeps it current. Wave D removes it.
    pub locale: Arc<Locale>,
    pub backend: Arc<Runtime>,
    pub io: Handle,
    /// State of the features that moved to the one-way flow. Change it with `dispatch`.
    pub app: AppState,
    pub(crate) deps: Deps,
    pub(crate) outbox: tokio::sync::mpsc::UnboundedSender<amm_domain::Action>,
    pub busy: Option<&'static str>,
    pub onboarding_open: bool,
    pub page: Page,
    pub compact: bool,
    pub preview: bool,
    /// What only the window needs for the screens that moved to `views`.
    pub view: views::ViewState,
    /// The app updater, which the store runs the `app_update` effects on.
    pub(crate) updater: Entity<AppUpdates>,
    pub onboarding: pages::onboarding::State,
    focus: FocusHandle,
    bounds: Constraints,
    notice: Option<(String, String)>,
    notice_task: Option<Task<()>>,
}

impl Shell {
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
        let preview = pages::preview_enabled();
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
        let mut shell = Self {
            updater,
            locale: Arc::clone(&app.settings.locale),
            io,
            backend,
            app,
            deps,
            outbox,
            busy: None,
            page: Page::default(),
            compact: false,
            preview,
            onboarding_open: false,
            focus,
            bounds: Constraints::default(),
            notice: None,
            notice_task: None,
            view: Default::default(),
            onboarding: Default::default(),
        };
        shell.receive_actions(inbox, cx);
        shell.resize(window, cx);
        cx.observe_window_bounds(window, Self::resize).detach();
        cx.observe_window_activation(window, |this, w, cx| {
            if w.is_window_active() {
                this.dispatch(Action::Game(game::Action::StatusTick), cx);
            }
        })
        .detach();
        #[cfg(debug_assertions)]
        views::mods::preview::prepare(&mut shell, cx);
        if !shell.preview || !shell.app.game.loaded() {
            shell.refresh(cx);
        }
        #[cfg(debug_assertions)]
        views::catalog::preview::init(&mut shell, cx);
        pages::onboarding::initialize(&mut shell, window, cx);
        views::app_update::start(&mut shell, window, cx);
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
        shell
    }

    fn resize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bounds.apply(window, cx);
        self.compact = window.viewport_size().height <= window.rem_size() * (700. / 16.);
        cx.notify();
    }

    pub fn t(&self, key: &str) -> String {
        self.app.settings.t(key)
    }

    pub fn locked(&self) -> bool {
        self.busy.is_some() || self.app.mods.locked()
    }
    /// One gate for page shortcuts and background ZIP queue dispatch.
    pub(crate) fn modal_open(&self) -> bool {
        self.app.app_update.migration_open
            || self.app.mods.modal()
            || self.app.ui.settings_open
            || self.app.game.modal()
    }
    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.dispatch(Action::Game(game::Action::Navigated), cx);
        let before = self.page;
        self.page = page;
        if before == Page::Logs && page != before {
            self.dispatch(Action::Logs(logs::Action::Close), cx);
        }
        if before == Page::Mods && page != before {
            self.dispatch(Action::Mods(mods::Action::Close), cx);
        }
        if page == Page::Logs && page != before {
            self.dispatch(Action::Logs(logs::Action::Open), cx);
        }
        if before == Page::Catalog && page != before {
            self.dispatch(Action::Catalog(catalog::action::Action::Close), cx);
        }
        if page == Page::Mods && page != before {
            self.dispatch(Action::Mods(mods::Action::Open), cx);
        }
        if page == Page::Catalog {
            self.dispatch(Action::Catalog(catalog::action::Action::Open), cx);
        }
        self.dispatch(Action::Game(game::Action::DismissPrompt), cx);
        cx.notify();
    }
    pub fn notify_user(&mut self, title: &str, message: &str, cx: &mut Context<Self>) {
        self.notice = Some((title.into(), message.into()));
        self.notice_task = Some(cx.spawn(async move |this, cx| {
            Timer::after(Duration::from_secs(6)).await;
            let _ = this.update(cx, |s, cx| {
                s.notice = None;
                cx.notify()
            });
        }));
        cx.notify();
    }

    /// A cancellable read. Keep its Task in page state, or explicitly detach it.
    pub fn read_async<T: Send + 'static>(
        &self,
        cx: &mut Context<Self>,
        future: impl Future<Output = Result<T, String>> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
    ) -> Task<()> {
        let handle = AbortOnDropHandle::new(self.io.spawn(future));
        cx.spawn(async move |this, cx| {
            let result = handle
                .await
                .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            let _ = this.update(cx, |s, cx| {
                done(s, result, cx);
                cx.notify()
            });
        })
    }

    /// Claim the global lock on the UI thread before starting a mutation. Never drop
    /// a running write on page navigation. Downloads have their own cancellation API.
    pub fn operate<T: Send + 'static>(
        &mut self,
        label: &'static str,
        cx: &mut Context<Self>,
        future: impl Future<Output = Result<T, String>> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
    ) -> bool {
        if self.locked() || self.preview || views::app_update::holds_window(self) {
            return false;
        }
        self.busy = Some(label);
        cx.notify();
        self.read_async(cx, future, move |s, result, cx| {
            s.busy = None;
            done(s, result, cx);
        })
        .detach();
        true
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
            self.navigate(Page::Mods, cx);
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
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke.key;
        let m = event.keystroke.modifiers;
        if views::app_update::holds_window(self) || self.app.app_update.migration_open {
            if key == "escape" {
                let action = if views::app_update::holds_window(self) {
                    app_update::Action::Defer
                } else {
                    app_update::Action::DismissMigration
                };
                self.dispatch(Action::AppUpdate(action), cx);
            }
            if !matches!(key.as_str(), "w" | "q") {
                return;
            }
        } else if pages::onboarding::key_down(self, event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if key == "escape" {
            // Match the visible overlay, never dismiss the one behind it.
            if self.app.mods.modal() {
                views::mods::escape(self, cx);
                return;
            }
            if self.app.ui.settings_open {
                self.dispatch(Action::Ui(ui_state::Action::CloseSettings), cx);
            } else if self.app.game.prompt.confirm {
                self.dispatch(Action::Game(game::Action::DismissPrompt), cx);
            } else {
                // Close the game's menu or dialog first, then the mods', then the launch note.
                let handled = self.app.game.handles_escape();
                let busy = self.busy.is_some();
                self.dispatch(Action::Game(game::Action::Escape { busy }), cx);
                if !handled && !views::mods::escape(self, cx) {
                    self.dispatch(Action::Game(game::Action::DismissPrompt), cx);
                }
            }
            cx.notify();
        } else if (m.platform || m.control) && !m.alt && !m.shift {
            match key.as_str() {
                "w" => window.remove_window(),
                "q" if cfg!(target_os = "macos") => cx.quit(),
                _ if self.modal_open() => {}
                "," => self.dispatch(Action::Ui(ui_state::Action::OpenSettings), cx),
                _ if !self.onboarding_open => {
                    if let Some((page, ..)) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_sub(1))
                        .and_then(|i| Page::ALL.get(i))
                    {
                        self.navigate(*page, cx)
                    }
                }
                _ => {}
            }
        }
    }
}
impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        views::game::tick(self, window);
        views::mods::gate::sync(self, cx);
        views::app_update::sync_busy(self, cx);
        let mut root = div()
            .id("root")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .font(body_font())
            .text_size(u(14.))
            .line_height(u(21.))
            .text_color(rgb(FOREGROUND))
            .bg(rgb(BACKGROUND))
            .on_key_down(cx.listener(Self::key_down))
            .on_modifiers_changed(cx.listener(pages::onboarding::modifiers))
            .drag_over::<ExternalPaths>(|style, _, _, _| {
                style.border_2().border_color(rgb(PRIMARY))
            })
            .on_drop(cx.listener(|s, files: &ExternalPaths, _, cx| {
                s.enqueue(platform::archives(files.paths().to_vec()), cx)
            }));
        if views::app_update::holds_window(self) {
            return root.child(views::app_update::blocking(self, window, cx));
        }
        // Keep a single feedback row. Overlays and onboarding have no workspace slot.
        let mut notice = self.notice.as_ref().map(|(title, message)| {
            row()
                .flex_shrink_0()
                .justify_center()
                .pt(u(4.))
                .pb(u(if self.compact { 12. } else { 22. }))
                .child(ui::toast(
                    "dismiss",
                    self.t(title),
                    self.t(message),
                    self.t("common.close"),
                    cx.listener(|s, _, _, cx| {
                        s.notice = None;
                        cx.notify();
                    }),
                ))
        });
        if self.onboarding_open {
            root = root.child(pages::onboarding::render(self, window, cx));
        } else {
            let page = match self.page {
                Page::Installation => views::game::render(self, window, cx),
                Page::Catalog => views::catalog::render(self, window, cx),
                Page::Mods => views::mods::render(self, window, cx),
                Page::Logs => views::logs::render(self, window, cx),
            };
            let status = if notice.is_none() {
                views::game::status_bar(self, cx)
                    .or_else(|| views::app_update::toast(self, cx))
                    .map(IntoElement::into_any_element)
                    .or_else(|| views::mods::workspace_status(self, cx))
            } else if self.modal_open() {
                None
            } else {
                notice.take().map(IntoElement::into_any_element)
            };
            root = root.child(
                row().size_full().child(self.sidebar(cx)).child(
                    column()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .child(column().flex_1().min_h_0().overflow_hidden().child(page))
                        .children(status),
                ),
            );
        }
        // Every page already leaves this title strip above its toolbar. Keep
        // the update action and the window drag target in separate hit areas.
        let mut title = row()
            .absolute()
            .top_0()
            .left_0()
            .right(u(if self.onboarding_open { 84. } else { 0. }))
            .h(u(28.))
            .justify_end();
        #[cfg(target_os = "macos")]
        {
            title = title.child(
                div()
                    .flex_1()
                    .h_full()
                    .on_mouse_down(MouseButton::Left, |_, w, _| {
                        platform::window::move_window(w)
                    }),
            );
        }
        if !self.modal_open() && !pages::onboarding::error_open(self) {
            title = title.children(views::app_update::banner(self, cx));
        }
        root = root.child(title);
        if self.app.game.prompt.popover && self.app.game.option_warning(self.locked()) {
            root = root.child(self.launch_note(cx));
        }
        if self.app.mods.modal() {
            root = root.children(views::mods::overlay(self, window, cx));
        } else if self.app.ui.settings_open {
            root = root.child(views::settings::render(self, window, cx));
        } else {
            root = root.children(views::game::overlay(self, window, cx));
        }
        if let Some(notice) = notice {
            root = root.child(notice.absolute().bottom_0().left_0().right_0());
        }
        if self.app.app_update.migration_open {
            root = root.child(views::app_update::migration(self, cx));
        }
        root
    }
}
