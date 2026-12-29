pub mod platform;
pub mod store;
pub mod ui;
pub mod views;

use amm_domain::{Action, AppState, Effect, i18n::Locale};
use amm_effects::{os::system_locale, storage::settings_file};
use gpui::{App, AppContext, Application, Context};
use platform::{Instance, window::StartSize};
use std::{path::PathBuf, rc::Rc, sync::mpsc};
use store::Store;
pub use views::ViewSeed;

pub const PRODUCT: &str = "ADOFAI Mod Manager";

pub fn app_version() -> gpui_updater::Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("Cargo requires a valid semantic version")
}

pub fn settings_path() -> anyhow::Result<PathBuf> {
    if cfg!(debug_assertions)
        && let Some(path) = std::env::var_os("AMM_CONFIG_DIR")
    {
        return Ok(PathBuf::from(path).join("settings.json"));
    }
    settings_file::path()
        .ok_or_else(|| anyhow::anyhow!("Could not locate the OS configuration directory"))
}

/// Whether effects reach the outside world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectsMode {
    /// A normal run: `amm-effects` runs every effect.
    #[default]
    Live,
    /// The store runs no effect that leaves the app and sets `Env.preview`. A [`Responder`]
    /// may answer for the outside world.
    Offline,
}

/// How the window starts.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowOptions {
    pub start: StartSize,
}

/// What an offline store asks a tool to do in place of the outside world. Both methods run on
/// the main thread, with the whole store in hand.
pub trait Responder {
    /// Look at an action before `update` does. Return `true` when it was handled here.
    fn intercept(&self, _store: &mut Store, _action: &Action, _cx: &mut Context<Store>) -> bool {
        false
    }
    /// An effect that an offline store does not run.
    fn answer(&self, _store: &mut Store, _effect: Effect, _cx: &mut Context<Store>) {}
}

/// Everything a caller may choose about a run. `Default` is the normal app.
#[derive(Default)]
pub struct RunOptions {
    /// The state to start from instead of the app's own. The settings always come from the
    /// profile, so `initial.settings` is replaced. The app update state is the caller's, too.
    pub initial: Option<AppState>,
    pub view_seed: ViewSeed,
    pub effects: EffectsMode,
    /// Answers for the outside world when `effects` is `Offline`.
    pub responder: Option<Rc<dyn Responder>>,
    /// Actions dispatched once the store exists, as if the person had done them.
    pub then: Vec<Action>,
    pub window: WindowOptions,
}

pub fn run(options: RunOptions) -> anyhow::Result<()> {
    let path = settings_path()?;
    let files = platform::archives(std::env::args_os().skip(1).map(PathBuf::from));
    let Some(instance) = Instance::acquire(path.parent().unwrap(), &files)? else {
        return Ok(());
    };

    // Must precede GPUI, including any startup update check or prompt. The effects are
    // IO-bound (HTTP, subprocesses), so a few workers are plenty: `Runtime::new` would
    // spawn one worker thread per logical core for no benefit.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .max_blocking_threads(8)
        .enable_all()
        .build()?;
    let prefs = settings_file::load_or_import(&path, || {
        if options.effects == EffectsMode::Offline {
            return true;
        }
        runtime.block_on(amm_effects::engine::status::existing_installation())
    });
    let locale = Locale::new(&prefs.language, system_locale().as_deref());
    views::app_update::prepare();
    let handle = runtime.handle().clone();
    let app = Application::new().with_assets(ui::Assets);
    let (tx, rx) = mpsc::channel();
    app.on_open_urls(move |urls| {
        let _ = tx.send(platform::opened_urls(urls));
    });
    app.run(move |cx: &mut App| {
        if let Err(error) = ui::load_fonts(cx) {
            eprintln!("Unable to load fonts: {error}");
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                // X11 dispatches WM_DELETE_WINDOW while borrowing the client.
                // App::defer still runs inside that dispatch. Quit on the next
                // event-loop turn so GPUI can finish tearing down the window.
                #[cfg(target_os = "linux")]
                cx.spawn(async |cx| {
                    let _ = cx.update(|cx| {
                        if cx.windows().is_empty() {
                            cx.quit();
                        }
                    });
                })
                .detach();
                #[cfg(not(target_os = "linux"))]
                cx.quit();
            }
        })
        .detach();
        let window_options = platform::window::options(cx, options.window.start);
        cx.open_window(window_options, move |window, cx| {
            let root = cx.new(|cx| {
                let mut store = Store::new(path, prefs, locale, handle, window, cx, options);
                store.enqueue(files, cx);
                store.receive_open_events(instance, rx, window, cx);
                store
            });
            window.activate_window();
            // X11 may consume the initial expose while presenting the first
            // frame at a new size. Request another paint after that frame.
            #[cfg(target_os = "linux")]
            window.on_next_frame(|window, _| {
                window.on_next_frame(|window, _| window.refresh());
            });
            root
        })
        .expect("Unable to create ADOFAI Mod Manager window");
        cx.activate(true);
    });
    Ok(())
}
