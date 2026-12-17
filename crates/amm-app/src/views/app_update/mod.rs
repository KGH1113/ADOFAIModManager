//! The app update screens: the startup dialog, the Updates tab of the settings, the title-strip
//! banner and the new-version toast. They read `app.app_update` and send `app_update::Action`s.
//! `amm-effects` updates the app; `start.rs` wires it up when the store is built.
mod notes;
pub(crate) mod preview;
mod settings;
mod start;
mod view;

use crate::store::Store;
use amm_domain::{Action, app_update};
use gpui::Context;
pub(crate) use settings::{Control, activate_control, controls, settings, show_indicator};
pub(crate) use start::{controller, prepare, start, state};
pub(crate) use view::{banner, blocking, migration, toast};

/// What only the window needs: the debug scene the update screens show, if any.
#[derive(Default)]
pub struct ViewState {
    /// The `61-*`..`64-*` scene a debug preview shows. Clicks in it step through fake states.
    pub(crate) scene: Option<String>,
}

/// The update holds the whole window: the startup offer, or an install on its way. The `61-*`
/// scenes show the Updates tab over the page, so they never hold it, even while "installing".
pub(crate) fn holds_window(s: &Store) -> bool {
    #[cfg(debug_assertions)]
    if s.view
        .app_update
        .scene
        .as_deref()
        .is_some_and(|scene| scene.starts_with("61-"))
    {
        return false;
    }
    s.app.app_update.blocking()
}

/// The status card's button, the startup dialog's button and the toast's button.
fn act(s: &mut Store, confirm: bool, cx: &mut Context<Store>) {
    #[cfg(debug_assertions)]
    if s.view.app_update.scene.is_some() {
        preview::act(s, cx);
        return;
    }
    let action = if confirm {
        app_update::Action::Confirm
    } else {
        app_update::Action::Primary
    };
    s.dispatch(Action::AppUpdate(action), cx);
}
