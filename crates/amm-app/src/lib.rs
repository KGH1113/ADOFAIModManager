pub mod pages;
pub mod platform;
pub mod shell;
mod sidebar;
mod status;
mod store;
pub mod ui;
mod updates;
pub mod views;

use amm_domain::i18n::Locale;
use amm_effects::{os::system_locale, storage::settings_file};
use gpui::{App, AppContext, Application};
use platform::Instance;
use shell::Shell;
use std::{path::PathBuf, sync::mpsc};

pub const PRODUCT: &str = "ADOFAI Mod Manager";

pub fn app_version() -> gpui_updater::Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("Cargo requires a valid semantic version")
}

fn settings_path() -> anyhow::Result<PathBuf> {
    if cfg!(debug_assertions)
        && let Some(path) = std::env::var_os("AMM_CONFIG_DIR")
    {
        return Ok(PathBuf::from(path).join("settings.json"));
    }
    settings_file::path()
        .ok_or_else(|| anyhow::anyhow!("Could not locate the OS configuration directory"))
}

pub fn run() -> anyhow::Result<()> {
    let path = settings_path()?;
    let files = platform::archives(std::env::args_os().skip(1).map(PathBuf::from));
    let Some(instance) = Instance::acquire(path.parent().unwrap(), &files)? else {
        return Ok(());
    };

    // Must precede GPUI, including any startup update check or prompt.
    let runtime = tokio::runtime::Runtime::new()?;
    let prefs = settings_file::load_or_import(&path, || {
        if pages::preview_enabled() {
            return true;
        }
        runtime.block_on(amm_effects::engine::status::existing_installation())
    });
    let locale = Locale::new(&prefs.language, system_locale().as_deref());
    updates::prepare();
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
        let options = platform::window::options(cx);
        cx.open_window(options, move |window, cx| {
            let root = cx.new(|cx| {
                let mut shell = Shell::new(path, prefs, locale, handle, window, cx);
                shell.enqueue(files, cx);
                shell.receive_open_events(instance, rx, window, cx);
                shell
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
