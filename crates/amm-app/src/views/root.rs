//! The root view: the page and the dialogs over it, the toasts, the title strip, and the window's
//! keyboard shortcuts. Everything it shows is read from `s.app`; every key and click is an action.
use crate::{
    platform,
    store::Store,
    ui::{self, column, row, theme::*},
    views,
};
use amm_domain::{Action, Page, app_update, game, ui as ui_state};
use gpui::{prelude::*, *};

impl Store {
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
        } else if views::onboarding::key_down(self, event, window, cx) {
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
                let busy = self.app.busy().is_some();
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
                _ if !self.app.onboarding.open => {
                    if let Some((page, ..)) = key
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_sub(1))
                        .and_then(|i| super::sidebar::PAGES.get(i))
                    {
                        self.dispatch(Action::Ui(ui_state::Action::Navigate(*page)), cx)
                    }
                }
                _ => {}
            }
        }
    }
}

impl Render for Store {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render(self, window, cx)
    }
}

/// The whole window for the current `app` state.
pub fn render(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> impl IntoElement {
    views::game::tick(s, window);
    let mut root = div()
        .id("root")
        .track_focus(&s.focus)
        .relative()
        .size_full()
        .overflow_hidden()
        .font(body_font())
        .text_size(u(14.))
        .line_height(u(21.))
        .text_color(rgb(FOREGROUND))
        .bg(rgb(BACKGROUND))
        .on_key_down(cx.listener(Store::key_down))
        .on_modifiers_changed(cx.listener(views::onboarding::modifiers))
        .drag_over::<ExternalPaths>(|style, _, _, _| style.border_2().border_color(rgb(PRIMARY)))
        .on_drop(cx.listener(|s, files: &ExternalPaths, _, cx| {
            s.enqueue(platform::archives(files.paths().to_vec()), cx)
        }));
    if views::app_update::holds_window(s) {
        return root.child(views::app_update::blocking(s, window, cx));
    }
    // Keep a single feedback row. Overlays and onboarding have no workspace slot.
    let mut notice = s.app.ui.notice.as_ref().map(|notice| {
        row()
            .flex_shrink_0()
            .justify_center()
            .pt(u(4.))
            .pb(u(if s.app.ui.compact { 12. } else { 22. }))
            .child(ui::toast(
                "dismiss",
                s.t(notice.title),
                s.t(notice.message),
                s.t("common.close"),
                cx.listener(|s, _, _, cx| {
                    s.dispatch(Action::Ui(ui_state::Action::DismissNotice), cx);
                }),
            ))
    });
    if s.app.onboarding.open {
        root = root.child(views::onboarding::render(s, window, cx));
    } else {
        // The guide no longer renders, so nothing else stops its last clip: the decoder
        // thread, its frame pool and the painted frames would stay in memory for good.
        views::onboarding::release_clips(s, window);
        // Same for the catalog's decoded pictures: its sync only runs on its own page.
        if s.app.ui.page != Page::Catalog {
            views::catalog::release_images(s, window);
        }
        let page = match s.app.ui.page {
            Page::Install => views::game::render(s, window, cx),
            Page::Catalog => views::catalog::render(s, window, cx),
            Page::Mods => views::mods::render(s, window, cx),
            Page::Logs => views::logs::render(s, window, cx),
        };
        let status = if notice.is_none() {
            views::game::status_bar(s, cx)
                .or_else(|| views::app_update::toast(s, cx))
                .map(IntoElement::into_any_element)
                .or_else(|| views::mods::workspace_status(s, cx))
        } else if s.modal_open() {
            None
        } else {
            notice.take().map(IntoElement::into_any_element)
        };
        root = root.child(
            row().size_full().child(s.sidebar(cx)).child(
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
        .right(u(if s.app.onboarding.open { 84. } else { 0. }))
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
    if !s.modal_open() && !views::onboarding::error_open(s) {
        title = title.children(views::app_update::banner(s, cx));
    }
    root = root.child(title);
    if s.app.game.prompt.popover && s.app.game.option_warning(s.locked()) {
        root = root.child(s.launch_note(cx));
    }
    if s.app.mods.modal() {
        root = root.children(views::mods::overlay(s, window, cx));
    } else if s.app.ui.settings_open {
        root = root.child(views::settings::render(s, window, cx));
    } else {
        root = root.children(views::game::overlay(s, window, cx));
    }
    if let Some(notice) = notice {
        root = root.child(notice.absolute().bottom_0().left_0().right_0());
    }
    if s.app.app_update.migration_open {
        root = root.child(views::app_update::migration(s, cx));
    }
    root
}
