//! Installation owns the model and the cross-page UMM and game launch workflows.
mod card;
mod dialogs;
mod failure;
mod flow;
mod launch;
#[cfg(any(debug_assertions, test))]
mod preview;
#[cfg(any(target_os = "linux", test))]
mod steam;
#[cfg(test)]
mod tests;
mod toast;
pub use toast::has_status;
pub(crate) use toast::status_bar;

use crate::shell::Shell;
use amm_domain::{
    Platform,
    installation::{
        Account, Action, Manager,
        umm::{Phase, Step},
    },
};
use gpui::{Context, Task, Window};
use serde_json::Value;
use std::time::Duration;

pub use card::{compact_card, render, update_button};
pub(crate) use dialogs::overlay;
pub(crate) use flow::running;
#[cfg(any(debug_assertions, test))]
pub(crate) use preview::preview_enabled;

#[cfg(not(any(debug_assertions, test)))]
pub(crate) fn preview_enabled() -> bool {
    false
}

#[derive(Default)]
pub struct State {
    pub manager: Manager,
    pub on_manual_continue: Option<fn(&mut Shell, &mut Context<Shell>)>,
    menu: bool,
    confirm: Option<Action>,
    account: Option<String>,
    details: bool,
    dialog_top: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    copied: bool,
    preflight: bool,
    launch_check: Option<Task<()>>,
    #[cfg(target_os = "linux")]
    pub(crate) launch_log: Option<steam::LaunchLog>,
    return_check: Option<Task<()>>,
    done_timer: Option<Task<()>>,
    notice: Option<(&'static str, Task<()>)>,
    platform: Option<Platform>,
    previous_patch: bool,
}

impl State {
    fn platform(&self) -> Platform {
        self.platform.unwrap_or(if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Macos
        } else {
            Platform::Linux
        })
    }
    pub(crate) fn modal(&self) -> bool {
        self.confirm.is_some()
            || self.manager.update.dialog.is_some()
            || self.manager.update.details_open
    }
    fn close(&mut self) {
        self.dialog_top.set(gpui::px(0.));
        self.confirm = None;
        self.details = false;
        self.copied = false;
        let update = &mut self.manager.update;
        if update.details_open {
            update.close_details()
        } else if update.dialog.is_some() {
            update.close_dialog(false);
        }
    }
    pub(crate) fn escape(&mut self, busy: bool) -> bool {
        if self.menu {
            self.menu = false;
        } else if self.modal() {
            if !busy {
                self.close()
            }
        } else {
            return false;
        }
        true
    }

    pub(crate) fn navigating(&mut self) {
        self.menu = false;
    }
}

impl Shell {
    /// Synchronize only when a full engine snapshot is replaced, never on every frame.
    pub(crate) fn sync_installation(&mut self) {
        let state = &mut self.installation;
        let manager = &mut state.manager;
        let game = amm_domain::engine::parse(self.status.clone())
            .ok()
            .map(Into::into);
        let old = manager.game.take();
        manager.game = game;
        if old.as_ref().and_then(|g| g.game_path.as_ref())
            != manager.game.as_ref().and_then(|g| g.game_path.as_ref())
        {
            state.account = None;
            manager.update = Default::default();
            state.return_check = None;
            state.done_timer = None;
            state.notice = None;
            state.confirm = None;
            state.menu = false;
            state.details = false;
            state.copied = false;
            manager.launch = Default::default();
            state.launch_check = None;
            self.launch.dismiss();
        }
        manager.selected_path = self.prefs.game_path.clone();
        manager.update.account = self.prefs.account.as_ref().map(|(path, id)| Account {
            path: path.clone(),
            id: id.clone(),
        });
        if manager.game.as_ref().is_some_and(|g| g.game_running) {
            manager.launch.started();
        }
    }
    fn installation_locked(&self) -> bool {
        self.locked() || self.status_task.is_some() || self.launch_pending()
    }
    pub(crate) fn launch_pending(&self) -> bool {
        self.installation.launch_check.is_some()
            || self.installation.manager.launch.launching.is_some()
    }

    /// Called from the window render pass so a completed toast starts timing on focus.
    pub(crate) fn installation_tick(&mut self, window: &Window, cx: &mut Context<Self>) {
        let state = &mut self.installation;
        if state.dialog_top.get() > window.viewport_size().height * 0.4 {
            state.dialog_top.set(gpui::px(0.));
        }
        if state.manager.update.phase != Phase::Done {
            state.done_timer = None;
        } else if state.done_timer.is_none() && window.is_window_active() && !self.preview {
            state.done_timer = Some(cx.spawn(async move |this, cx| {
                gpui::Timer::after(Duration::from_millis(
                    amm_domain::installation::umm::DONE_MS,
                ))
                .await;
                let _ = this.update(cx, |s, cx| {
                    if s.installation.manager.update.phase == Phase::Done {
                        s.installation.manager.update.finish();
                        cx.notify();
                    }
                });
            }));
        }
    }
    pub fn cancel_steam_quit(&mut self, cx: &mut Context<Self>) {
        if self.installation.manager.update.step == Some(Step::Quit) {
            self.installation.manager.update.cancel_quit();
            cx.notify()
        }
    }
    pub(crate) fn installation_status(&mut self, value: Value) {
        self.status_task = None;
        self.status_error = None;
        self.status = value;
        self.sync_installation();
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
