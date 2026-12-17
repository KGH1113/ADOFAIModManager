//! The Mods page: installed mods, ZIP import, removal and the move out of the app bundle.
//! It reads `s.app.mods` and sends `Action::Mods`. Catalog clients start a download with
//! [from_catalog] and read its progress from `s.app.mods.download()`.
mod dialogs;
mod guide;
mod list;
#[cfg(debug_assertions)]
pub(crate) mod preview;
mod status;

use crate::{
    shell::Shell,
    ui::{theme::*, *},
};
use amm_domain::{Action, Page, catalog::CatalogMod, mods};
use gpui::{prelude::*, *};
use std::time::Duration;

pub use list::render;
pub(crate) use status::workspace_status;

/// Start a catalog import. Pass the chosen release (including its version-specific URL).
/// The mods state owns the request, token, inspection, confirmation and eventual cleanup.
/// While active, use `s.app.mods.download()` for progress and [cancel_download] to stop it.
pub fn from_catalog(s: &mut Shell, item: &CatalogMod, cx: &mut Context<Shell>) {
    #[cfg(debug_assertions)]
    if s.preview && !s.locked() && s.app.game.detected() && !s.app.game.game_running() {
        preview::catalog_confirmation(s, item);
        cx.notify();
        return;
    }
    s.dispatch(
        Action::Mods(mods::Action::DownloadFromCatalog {
            slug: item.id.clone(),
            version: item.version.clone(),
            url: item.url.clone(),
        }),
        cx,
    );
}

pub fn cancel_download(s: &mut Shell, cx: &mut Context<Shell>) {
    s.dispatch(Action::Mods(mods::Action::CancelDownload), cx);
}

fn count(s: &Shell, key: &str, n: impl ToString) -> String {
    s.app
        .settings
        .locale
        .format(key, &[("count", &n.to_string())])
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
        && !s.app.game.loading
        && s.app.game.detected()
        && !s.app.game.game_running()
        && s.game_path().is_some()
}

/// Escape closes the dialog or the menu of this page. True if there was one, even if a
/// running command keeps it open.
pub(crate) fn escape(s: &mut Shell, cx: &mut Context<Shell>) -> bool {
    if !s.app.mods.escapable() {
        return false;
    }
    if s.app.busy().is_none() {
        s.dispatch(Action::Mods(mods::Action::Escape), cx);
    }
    true
}

pub(crate) fn overlay(
    s: &mut Shell,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> Option<AnyElement> {
    dialogs::overlay(s, w, cx)
}
