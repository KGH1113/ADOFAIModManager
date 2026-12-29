//! The screens. Each reads `Store::app` and sends actions; none of them changes `app` itself.
//!
//! `ViewState` holds what only the window needs: scroll handles, focus, hover. Nothing here
//! is decided by rules or saved.
pub mod app_update;
pub mod catalog;
pub mod game;
pub mod logs;
pub mod mods;
pub mod onboarding;
pub mod presets;
pub mod root;
pub mod settings;
mod sidebar;

/// What a tool may set in `ViewState` before the first frame: the window facts that no rule
/// decides, such as the platform a window pretends to run on. `Default` is a normal run.
#[derive(Clone, Default)]
pub struct ViewSeed {
    /// The platform the install page and the launch button pretend to run on.
    pub game_platform: Option<amm_domain::Platform>,
    /// The platform the welcome guide pretends to run on.
    pub onboarding_platform: Option<amm_domain::Platform>,
    /// The tab the settings open on.
    pub settings_tab: Option<settings::Tab>,
    /// A key of the guide's key editor was just selected, so its marker pulses.
    pub keys_pulse: bool,
    /// The catalog's detail title holds the focus, as after a click on a card.
    pub catalog_title_focus: bool,
    /// The app update draws beside the page and never holds the window.
    pub update_hold_off: bool,
}

#[derive(Default)]
pub struct ViewState {
    pub catalog: catalog::ViewState,
    pub game: game::ViewState,
    pub logs: logs::ViewState,
    pub onboarding: onboarding::ViewState,
    pub presets: presets::ViewState,
    pub settings: settings::ViewState,
    pub app_update: app_update::ViewState,
}

impl ViewState {
    pub(crate) fn seeded(seed: &ViewSeed, cx: &mut gpui::App) -> Self {
        let mut view = Self::default();
        view.game.platform = seed.game_platform;
        view.onboarding
            .seed(seed.onboarding_platform, seed.keys_pulse);
        if let Some(tab) = seed.settings_tab {
            view.settings.open_on(tab);
        }
        if seed.catalog_title_focus {
            view.catalog.title = Some(cx.focus_handle());
        }
        view.app_update.hold_off = seed.update_hold_off;
        view
    }
}
