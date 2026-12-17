//! The game: the install page, its dialogs, the UMM update toast and the launch pieces of the
//! sidebar. Every screen here reads `s.app.game` and sends `game::Action`s; what a click does is
//! decided in `amm_domain::game`.
mod card;
mod dialogs;
mod failure;
#[cfg(any(debug_assertions, test))]
pub mod preview;
#[cfg(test)]
mod tests;
mod toast;
mod view_state;

use crate::store::Store;
use amm_domain::{
    Action,
    game::{
        self,
        umm::{Answer, Kind, Source},
    },
};
use gpui::{Context, Window};
use std::time::Duration;

pub use card::{compact_card, render, update_button};
pub(crate) use dialogs::overlay;
#[cfg(any(debug_assertions, test))]
pub(crate) use preview::preview_enabled;
pub(crate) use toast::status_bar;
pub use view_state::ViewState;

#[cfg(not(any(debug_assertions, test)))]
pub(crate) fn preview_enabled() -> bool {
    false
}

fn dispatch(s: &mut Store, action: game::Action, cx: &mut Context<Store>) {
    s.dispatch(Action::Game(action), cx);
}

/// Something holds the window: another feature, a job, a status read or a launch on its way.
pub(crate) fn locked(s: &Store) -> bool {
    s.locked() || s.app.game.loading || s.app.game.launch_pending()
}

/// Called from the window render pass: a dialog that grew past the window is anchored again.
pub(crate) fn tick(s: &mut Store, window: &Window) {
    let top = &s.view.game.dialog_top;
    if top.get() > window.viewport_size().height * 0.4 {
        top.set(gpui::px(0.));
    }
}

/// An answer to one of the job's dialogs.
fn answer(s: &mut Store, answer: Answer, cx: &mut Context<Store>) {
    if locked(s) || s.app.mods.import_pending() {
        return;
    }
    s.view.game.dialog_top.set(gpui::px(0.));
    dispatch(s, game::Action::Answer(answer), cx);
}

/// Close the open dialog and the failure guide, unless a job holds the window.
fn close(s: &mut Store, cx: &mut Context<Store>) {
    if s.app.busy().is_none() {
        s.view.game.dialog_top.set(gpui::px(0.));
        dispatch(s, game::Action::Close, cx);
    }
}

impl Store {
    /// Install, update, repair or add the launch option. Nothing starts while another feature
    /// holds the window or a dialog is open.
    pub fn start_umm(
        &mut self,
        source: Source,
        kind: Kind,
        launch_after: bool,
        cx: &mut Context<Self>,
    ) {
        if locked(self) || self.modal_open() {
            return;
        }
        dispatch(
            self,
            game::Action::Start {
                source,
                kind,
                launch_after,
            },
            cx,
        );
    }
    pub fn manual_guide(&mut self, cx: &mut Context<Self>) {
        dispatch(self, game::Action::ShowManual, cx);
    }
    pub fn cancel_steam_quit(&mut self, cx: &mut Context<Self>) {
        dispatch(self, game::Action::CancelSteamQuit, cx);
    }
    pub fn reopen_steam(&mut self, cx: &mut Context<Self>) {
        if !locked(self) {
            dispatch(self, game::Action::ReopenSteam, cx);
        }
    }
    /// Open the folder picker.
    pub fn choose_game(&mut self, cx: &mut Context<Self>) {
        dispatch(self, game::Action::ChooseFolder, cx);
    }
    /// A launch is on its way, so the window keeps polling and the update waits.
    pub(crate) fn launch_pending(&self) -> bool {
        self.app.game.launch_pending()
    }
}

fn mono_font() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(windows) {
        "Consolas"
    } else {
        "DejaVu Sans Mono"
    }
}
pub(crate) fn spinner(id: &'static str, sz: f32, color: u32) -> impl gpui::IntoElement {
    use gpui::*;
    crate::ui::icon("loading", sz, color).with_animation(
        id,
        Animation::new(Duration::from_millis(950)).repeat(),
        |e, t| e.with_transformation(Transformation::rotate(radians(std::f32::consts::TAU * t))),
    )
}
