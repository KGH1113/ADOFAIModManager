//! The app update screens: the startup dialog, the Updates tab of the settings, the title-strip
//! banner and the new-version toast. They read `app.app_update` and send `app_update::Action`s.
//! `amm-effects` updates the app; `start.rs` wires it up when the shell is built.
mod notes;
pub(crate) mod preview;
mod settings;
mod start;
mod view;

use crate::shell::Shell;
use amm_domain::{
    Action,
    app_update::{self, Busy},
};
use gpui::Context;
pub(crate) use settings::{Control, activate_control, controls, settings, show_indicator};
pub(crate) use start::{controller, prepare, start, state};
pub(crate) use view::{banner, blocking, migration, toast};

/// What only the window needs: the debug scene the update screens show, if any.
#[derive(Default)]
pub struct ViewState {
    /// The `61-*`..`64-*` scene a debug preview shows. Clicks in it step through fake states.
    pub(crate) scene: Option<String>,
    /// The scene holds the work locked, whatever else is going on.
    pub(crate) scene_busy: bool,
}

/// The update holds the whole window: the startup offer, or an install on its way. The `61-*`
/// scenes show the Updates tab over the page, so they never hold it, even while "installing".
pub(crate) fn holds_window(s: &Shell) -> bool {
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

/// What blocks installing right now. Other features still keep these in `Shell`; the flow takes
/// them over when they move.
pub(crate) fn sync_busy(s: &mut Shell, cx: &mut Context<Shell>) {
    let busy = Busy {
        engine: s.busy.is_some()
            || s.app.mods.busy()
            || s.app.game.loading
            || s.launch_pending()
            || s.view.app_update.scene_busy,
        mod_download: s.app.mods.download().is_some() || s.busy == Some("catalog.downloading"),
        import_confirmation: s.app.mods.import_pending() || s.app.mods.queued() > 0,
    };
    if s.app.app_update.busy != busy {
        s.dispatch(Action::AppUpdate(app_update::Action::SetBusy(busy)), cx);
    }
}

/// The status card's button, the startup dialog's button and the toast's button.
fn act(s: &mut Shell, confirm: bool, cx: &mut Context<Shell>) {
    // Recheck in the click handler, even between a queued file event and paint.
    sync_busy(s, cx);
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
