//! The Mods update cannot read the shell's own locks and dialogs, nor a game status that an
//! old page wrote without an action. The shell tells it when they change.
//!
//! This is a bridge until installation, settings and onboarding move to the flow: each of
//! them then sends its own action, and this file goes away.
use super::*;
use amm_domain::mods::state::{Game, Gate};

/// Called once per frame. It sends an action only when something differs, and not from
/// inside the render pass: the action runs right after it.
pub(crate) fn sync(s: &mut Shell, cx: &mut Context<Shell>) {
    let gate = Gate {
        busy: s.busy.is_some() || super::super::app_update::holds_window(s),
        modal: s.app.app_update.migration_open
            || s.app.ui.settings_open
            || s.launch.confirm
            || s.installation.modal(),
        launching: s.launch_pending(),
        onboarding: s.onboarding_open,
    };
    let mut actions = vec![];
    if gate != s.app.mods.gate {
        actions.push(mods::Action::Gate(gate));
    }
    if !s.app.mods.game.matches(&s.app.game) {
        actions.push(mods::Action::GameChanged(Box::new(Game::of(&s.app.game))));
    }
    if actions.is_empty() {
        return;
    }
    cx.spawn(async move |this, cx| {
        let _ = this.update(cx, |s, cx| {
            for action in actions {
                s.dispatch(Action::Mods(action), cx);
            }
        });
    })
    .detach();
}
