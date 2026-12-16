//! Screens that read `Shell::app` and send actions. A feature that moved to the one-way flow
//! has its view here; the pages in `pages/` have not moved yet.
//!
//! `ViewState` holds what only the window needs: scroll handles, focus, hover. Nothing here
//! is decided by rules or saved.
pub mod app_update;
pub mod logs;
pub mod settings;

#[derive(Default)]
pub struct ViewState {
    pub logs: logs::ViewState,
    pub settings: settings::ViewState,
    pub app_update: app_update::ViewState,
}
