//! Scenes of the app update screens: `AMM_PREVIEW=61-*` (the Updates tab), `62-*` (the startup
//! dialog), `63-*` (the update shown over a page) and `64-*` (the AppImage notice), and
//! `AMM_UPDATE_PREVIEW=63-ready|63-downloading|63-retry|63-available` over any other scene.
//! A scene fills `app.app_update` the way the updater would have (`fixture::apply`), and the
//! scene's name decides what a click on the status button shows next (`offline.rs`).
use super::{Profile, Scene};
use adofai_mod_manager::ViewSeed;
use adofai_mod_manager::views::settings::Tab;
use amm_domain::{
    Action,
    app_update::{State, fixture},
    ui,
};
use amm_effects::updater::convert;

/// The update scene `AMM_PREVIEW` names.
pub fn scene(preview: &str) -> Option<String> {
    matches!(
        preview.split_once('-'),
        Some(("61" | "62" | "63" | "64", _))
    )
    .then(|| preview.to_owned())
}

/// The scene that shapes the update state. `AMM_UPDATE_PREVIEW` wins over the page's own scene.
pub fn active(scene: Option<&str>, update_preview: Option<&str>) -> Option<String> {
    update_preview
        .filter(|p| {
            matches!(
                *p,
                "63-ready" | "63-downloading" | "63-retry" | "63-available"
            )
        })
        .or(scene)
        .map(str::to_owned)
}

/// Whether the scene opens the settings dialog.
fn opens_settings(scene: Option<&str>) -> bool {
    scene.is_some_and(|p| {
        p.starts_with("61-") || matches!(p, "63-check-error" | "63-settings" | "64-settings")
    })
}

/// The state a run starts the update in: the saved options, and what a debug build can do (it
/// asks no server and needs no administrator).
pub fn base(profile: &Profile) -> State {
    State::new(
        convert::version(&adofai_mod_manager::app_version()),
        profile.locale.language().into(),
        Some(profile.prefs.auto_update),
        profile.prefs.update_notify,
        false,
        false,
    )
}

/// Shape the first state into the scene.
pub fn shape(state: &mut State, scene: &str) {
    if scene.starts_with("64-") {
        state.appimage = true;
        state.migration_open = scene != "64-settings";
    }
    *state = fixture::apply(state.clone(), scene, false);
}

/// What the scene's dialog and screens need from the window and the state around it.
pub fn start(scene: &mut Scene, page_scene: Option<&str>, active: Option<&str>) {
    seed(&mut scene.seed, page_scene, active);
    if active == Some("61-locked") {
        scene.app.ui.busy = Some("updates.locked");
    }
    if opens_settings(page_scene) {
        scene.then.push(Action::Ui(ui::Action::OpenSettings));
    }
}

fn seed(seed: &mut ViewSeed, page_scene: Option<&str>, active: Option<&str>) {
    // The `61-*` scenes show the Updates tab over the page, so they never hold the window.
    seed.update_hold_off = active.is_some_and(|scene| scene.starts_with("61-"));
    seed.settings_tab = match page_scene {
        Some("61-about") => Some(Tab::About),
        Some("61-settings" | "61-general" | "61-language") => Some(Tab::General),
        Some(scene)
            if scene.starts_with("61-")
                || matches!(scene, "63-settings" | "63-check-error" | "64-settings") =>
        {
            Some(Tab::Updates)
        }
        _ => None,
    };
}
