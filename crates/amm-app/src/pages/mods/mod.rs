//! Installed mods share the shell's game snapshot, mutation lock and ZIP queue.
//! Catalog clients can hand off a selected release with [from_catalog].
mod actions;
mod dialogs;
mod guide;
mod imports;
mod list;
mod moves;
#[cfg(debug_assertions)]
pub(crate) mod preview;
#[cfg(test)]
mod tests;

use crate::{
    pages::Page,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_models::{
    catalog::CatalogMod,
    engine::InstalledMod,
    installation::{Installation, Manager},
    mods::{
        app_mods::AppMods,
        imports::{Completion, Download, Imports},
    },
};
use gpui::{prelude::*, *};
use serde_json::Value;
use std::time::Duration;

pub use imports::{cancel_download, from_catalog};
pub use list::render;

#[derive(Default)]
pub struct State {
    snapshot: Value,
    game: Option<Installation>,
    list_task: Option<Task<()>>,
    entered: bool,
    menu: bool,
    removing: Option<InstalledMod>,
    imports: Imports,
    cancelling: bool,
    waiting_for_game: bool,
    catalog: Option<Vec<CatalogMod>>,
    badges: list::Badges,
    catalog_task: Option<Task<()>>,
    catalog_failed: bool,
    moves: AppMods,
    move_timer: Option<Task<()>>,
    details: bool,
    copied: bool,
    error: Option<String>,
    notice: Option<Task<()>>,
}

impl State {
    /// Active catalog request, also visible on the Mods tab.
    pub fn download(&self) -> Option<&Download> {
        self.imports.download.as_ref()
    }
    pub fn completed_import(&self) -> Option<&Completion> {
        self.imports.completed.as_ref()
    }

    /// Seed update badges from an already validated catalog without a second request.
    pub fn set_catalog(&mut self, items: Vec<CatalogMod>) {
        self.catalog_task = None;
        self.catalog_failed = false;
        self.catalog = Some(items);
        self.rebuild_badges();
    }
    fn rebuild_badges(&mut self) {
        self.badges = list::Badges::new(
            self.installed(),
            self.catalog.as_deref(),
            self.catalog_failed,
        );
    }
    pub(crate) fn modal(&self) -> bool {
        self.removing.is_some()
            || self.imports.pending.is_some()
            || self.error.is_some()
            || self.moves.confirm_open
            || self.moves.details_open
    }
    fn manager(&self) -> Manager {
        Manager {
            game: self.game.clone(),
            ..Default::default()
        }
    }
    fn installed(&self) -> &[InstalledMod] {
        self.game.as_ref().map_or(&[], |g| g.mods.as_slice())
    }
    fn sync_game(&mut self, status: &Value) {
        if self.snapshot == *status {
            return;
        }
        self.snapshot.clone_from(status);
        let game = amm_models::engine::parse(status.clone())
            .ok()
            .map(Installation::from);
        if self.game.as_ref().and_then(|g| g.game_path.as_ref())
            != game.as_ref().and_then(|g| g.game_path.as_ref())
        {
            self.list_task = None;
            self.entered = false;
            self.removing = None;
            self.moves = AppMods {
                dismissed: self.moves.dismissed,
                ..Default::default()
            };
            self.move_timer = None;
            self.notice = None;
            self.details = false;
            self.copied = false;
        }
        let mods_changed = self.game.as_ref().map(|g| &g.mods) != game.as_ref().map(|g| &g.mods);
        self.game = game;
        if mods_changed {
            if self
                .removing
                .as_ref()
                .is_some_and(|item| !self.installed().contains(item))
            {
                self.removing = None;
            }
            self.rebuild_badges();
        }
        if self.game.as_ref().is_none_or(|g| g.app_mods.is_empty()) {
            self.moves.confirm_open = false;
        }
    }
}

fn count(s: &Shell, key: &str, n: impl ToString) -> String {
    s.locale.format(key, &[("count", &n.to_string())])
}

fn spinner(id: &'static str, color: u32) -> impl IntoElement {
    icon("loading", 17., color).with_animation(
        id,
        Animation::new(Duration::from_secs(1)).repeat(),
        |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
    )
}

fn can_change(s: &Shell) -> bool {
    !s.locked()
        && s.status_task.is_none()
        && s.status["detected"] == true
        && s.status["gameRunning"] != true
        && s.game_path().is_some()
}

fn complete(s: &mut Shell, cx: &mut Context<Shell>) {
    s.logs.invalidate();
    s.mods.list_task = None;
    s.refresh(cx);
    s.mods.notice = Some(cx.spawn(async move |this, cx| {
        Timer::after(Duration::from_millis(4500)).await;
        let _ = this.update(cx, |s, cx| {
            s.mods.notice = None;
            cx.notify()
        });
    }));
}

pub(crate) fn escape(s: &mut Shell, cx: &mut Context<Shell>) -> bool {
    if !s.mods.modal() && !s.mods.menu {
        return false;
    }
    if s.busy.is_none() {
        if s.mods.error.is_some() {
            s.mods.error = None;
        } else if s.mods.imports.pending.is_some() {
            imports::cancel(s, cx);
        } else {
            s.mods.menu = false;
            s.mods.removing = None;
            s.mods.moves.confirm_open = false;
            s.mods.moves.details_open = false;
            s.mods.details = false;
            s.mods.copied = false;
        }
        cx.notify();
    }
    true
}

/// Observe queue arrivals, navigation and changed engine responses once per transition.
pub(crate) fn sync(s: &mut Shell, cx: &mut Context<Shell>) {
    s.mods.sync_game(&s.status);
    if s.page != Page::Mods {
        s.mods.menu = false;
        s.mods.entered = false;
    }
    if s.preview
        || s.locked()
        || s.status_task.is_some()
        || s.mods.modal()
        || s.settings_open
        || s.launch.confirm
    {
        return;
    }
    if !s.imports.is_empty() {
        s.mods.menu = false;
        imports::next_file(s, cx);
    } else if s.page == Page::Mods && !s.mods.entered && !s.onboarding_open {
        s.mods.entered = true;
        actions::refresh_list(s, cx);
    }
}

pub(crate) fn overlay(
    s: &mut Shell,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    dialogs::overlay(s, w, cx)
}

/// Mount under the page body only if the UMM/launch status slot is free.
pub(crate) fn workspace_status(
    s: &mut Shell,
    w: &Window,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    if s.onboarding_open {
        return None;
    }
    let toast = moves::toast(s, w, cx);
    let success = s.mods.notice.is_some();
    if toast.is_none() && !success {
        return None;
    }
    Some(
        column()
            .items_center()
            .flex_shrink_0()
            .px(u(16.))
            .pt(u(4.))
            .pb(u(if s.compact { 12. } else { 22. }))
            .gap(u(6.))
            .children(toast)
            .when(success, |e| {
                e.child(
                    row()
                        .gap(u(9.))
                        .px(u(18.))
                        .py(u(8.))
                        .rounded(u(14.))
                        .shadow_md()
                        .bg(rgb(POPOVER))
                        .border_1()
                        .border_color(rgba(BORDER))
                        .text_size(u(13.))
                        .child(icon("check", 16., SUCCESS))
                        .child(s.t("operation.complete")),
                )
            })
            .into_any_element(),
    )
}
