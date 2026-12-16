//! Screens that read `Shell::app` and send actions. A feature that moved to the one-way flow
//! has its view here; the pages in `pages/` have not moved yet.
//!
//! `ViewState` holds what only the window needs: scroll handles, focus, hover. Nothing here
//! is decided by rules or saved.
pub mod game;
pub mod logs;

#[derive(Default)]
pub struct ViewState {
    pub game: game::ViewState,
    pub logs: logs::ViewState,
}
