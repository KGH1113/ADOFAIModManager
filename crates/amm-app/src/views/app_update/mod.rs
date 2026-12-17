//! The app update screens: the startup dialog, the Updates tab of the settings, the title-strip
//! banner and the new-version toast. They read `app.app_update` and send `app_update::Action`s.
//! `amm-effects` updates the app; `start.rs` wires it up when the store is built.
mod notes;
mod settings;
mod start;
mod view;

use crate::store::Store;
use amm_domain::{Action, app_update};
use gpui::Context;
pub(crate) use settings::{Control, activate_control, controls, settings, show_indicator};
pub(crate) use start::{controller, prepare, start, state};
pub(crate) use view::{banner, blocking, migration, toast};

/// What only the window needs.
#[derive(Default)]
pub struct ViewState {
    /// A tool shows the Updates tab over the page: the update never holds the window, even
    /// while it is "installing".
    pub hold_off: bool,
}

/// The update holds the whole window: the startup offer, or an install on its way.
pub(crate) fn holds_window(s: &Store) -> bool {
    !s.view.app_update.hold_off && s.app.app_update.blocking()
}

/// The status card's button, the startup dialog's button and the toast's button.
fn act(s: &mut Store, confirm: bool, cx: &mut Context<Store>) {
    let action = if confirm {
        app_update::Action::Confirm
    } else {
        app_update::Action::Primary
    };
    s.dispatch(Action::AppUpdate(action), cx);
}
