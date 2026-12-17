//! The preview scenes. A scene is a name (`AMM_PREVIEW=mods:41-list`, `installation:26-accounts`,
//! `50-list`, `61-settings`, with `AMM_ONBOARDING` and `AMM_UPDATE_PREVIEW` layered over it) that
//! its feature's file turns into the `AppState` a real run would reach, plus what only the window
//! needs (`ViewSeed`) and the actions to send once the window exists (`then`).
//!
//! | file | names |
//! |---|---|
//! | `mods.rs` | `mods:40-*` .. `mods:43-*` (the Mods page); `mods:60-*` go to `logs.rs` |
//! | `catalog.rs` | `50-*`, `51-*`, `52-*` |
//! | `game.rs` | `launch`, `installation:*` |
//! | `onboarding.rs` | `AMM_ONBOARDING=<scene>` over any of the above |
//! | `app_update.rs` | `61-*` .. `64-*`, `AMM_UPDATE_PREVIEW` over any of the above |
//!
//! `resolve` applies them in the order the app used to: update state, Mods, the install snapshot
//! when nothing loaded the game, Catalog, the guide, then the update's window. Nothing here runs
//! an effect: a scene fills the state directly, or calls `update` and drops the effects.
pub mod app_update;
pub mod catalog;
pub mod game;
pub mod logs;
pub mod mods;
pub mod onboarding;

use crate::offline::Offline;
use adofai_mod_manager::{
    EffectsMode, RunOptions, ViewSeed, WindowOptions, platform::window::StartSize,
};
use amm_domain::{Action, AppState, Env, Platform, i18n::Locale, settings::Settings};
use std::{
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

/// What a scene is built from.
pub struct Scene {
    pub app: AppState,
    pub seed: ViewSeed,
    pub then: Vec<Action>,
}

/// What a scene may read about the person: the profile the run starts with.
pub struct Profile<'a> {
    pub prefs: &'a Settings,
    pub locale: &'a Locale,
}

/// The variables that choose a scene.
#[derive(Clone, Debug, Default)]
pub struct Vars {
    /// `AMM_PREVIEW`
    pub preview: Option<String>,
    /// `AMM_ONBOARDING`
    pub onboarding: Option<String>,
    /// `AMM_UPDATE_PREVIEW`
    pub update: Option<String>,
    /// `AMM_SIZE`
    pub size: Option<String>,
}

impl Vars {
    pub fn from_env() -> Self {
        let var = |name| std::env::var(name).ok();
        Self {
            preview: var("AMM_PREVIEW"),
            onboarding: var("AMM_ONBOARDING"),
            update: var("AMM_UPDATE_PREVIEW"),
            size: var("AMM_SIZE"),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The platform this build runs on.
pub fn host() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

/// What `update` reads from outside. A scene never reaches the outside world.
pub fn env() -> Env {
    Env {
        now_ms: now_ms(),
        platform: host(),
        preview: true,
    }
}

/// Send an action through the rules, as the store would, and drop the effects: nothing runs in a
/// scene.
pub fn settle(app: &mut AppState, action: Action) {
    let _ = amm_domain::update(app, action, &env());
}

/// The scene the variables name, or `None` when they name no scene.
pub fn resolve(vars: &Vars, profile: &Profile) -> Option<RunOptions> {
    let preview = vars.preview.as_deref()?;
    let mods = mods::scene(preview);
    let catalog = catalog::name(preview);
    let update = app_update::scene(preview);
    let game = game::enabled(preview);
    if mods.is_none() && catalog.is_none() && update.is_none() && !game {
        return None;
    }
    let active = app_update::active(update.as_deref(), vars.update.as_deref());
    let mut scene = Scene {
        app: AppState::default(),
        seed: ViewSeed::default(),
        then: vec![],
    };
    scene.app.app_update = app_update::base(profile);
    if let Some(active) = &active {
        app_update::shape(&mut scene.app.app_update, active);
    }
    if let Some(name) = &mods {
        mods::prepare(&mut scene, profile, name);
    }
    if !scene.app.game.loaded() {
        game::install(&mut scene, preview);
    }
    if let Some(name) = &catalog {
        catalog::init(&mut scene, profile, name);
    }
    if let Some(name) = &vars.onboarding {
        onboarding::show(&mut scene, name);
    }
    app_update::start(&mut scene, update.as_deref(), active.as_deref());
    Some(RunOptions {
        initial: Some(scene.app),
        view_seed: scene.seed,
        effects: EffectsMode::Offline,
        responder: Some(Rc::new(Offline::new(active))),
        then: scene.then,
        window: WindowOptions {
            start: if vars.size.as_deref() == Some("900x560") {
                StartSize::Minimum
            } else {
                StartSize::Initial
            },
        },
    })
}
