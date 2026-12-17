//! Screens that read `Shell::app` and send actions. A feature that moved to the one-way flow
//! has its view here; the pages in `pages/` have not moved yet.
//!
//! `ViewState` holds what only the window needs: scroll handles, focus, hover. Nothing here
//! is decided by rules or saved.
pub mod catalog;
pub mod logs;
pub mod mods;

#[derive(Default)]
pub struct ViewState {
    pub catalog: catalog::ViewState,
    pub logs: logs::ViewState,
}
