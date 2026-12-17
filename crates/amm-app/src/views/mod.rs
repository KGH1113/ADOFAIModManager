//! Screens that read `Shell::app` and send actions. A feature that moved to the one-way flow
//! has its view here; the pages in `pages/` have not moved yet.
//!
//! `ViewState` holds what only the window needs: scroll handles, focus, hover. Nothing here
//! is decided by rules or saved.
pub mod app_update;
pub mod catalog;
pub mod game;
pub mod logs;
pub mod mods;
pub mod onboarding;
pub mod settings;

/// A debug scene was asked for with `AMM_PREVIEW`: the window shows it instead of the real data.
pub fn preview_enabled() -> bool {
    #[cfg(debug_assertions)]
    if mods::preview::scene().is_some()
        || catalog::preview::name().is_some()
        || app_update::preview::scene().is_some()
    {
        return true;
    }
    game::preview_enabled()
}

#[derive(Default)]
pub struct ViewState {
    pub catalog: catalog::ViewState,
    pub game: game::ViewState,
    pub logs: logs::ViewState,
    pub onboarding: onboarding::ViewState,
    pub settings: settings::ViewState,
    pub app_update: app_update::ViewState,
}
