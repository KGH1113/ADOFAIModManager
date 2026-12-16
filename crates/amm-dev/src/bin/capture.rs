//! The macOS capture driver. See scripts/capture-gpui.py for the isolated GPUI build.
#[cfg(all(target_os = "macos", debug_assertions))]
fn main() -> anyhow::Result<()> {
    use adofai_mod_manager::{pages, platform, shell::Shell, ui};
    use amm_domain::i18n::Locale;
    use amm_effects::{os::system_locale, storage::settings_file};
    use anyhow::{Context, ensure};
    use gpui::{AnyWindowHandle, AppContext, Application, Timer};
    use std::{env, path::PathBuf, time::Duration};

    ensure!(pages::preview_enabled(), "Unrecognized AMM_PREVIEW");
    let output =
        PathBuf::from(env::var_os("AMM_CAPTURE_PNG").context("Use scripts/capture-gpui.py")?);
    ensure!(!output.try_exists()?, "Capture target must be new");
    let delay = Duration::from_millis(env::var("AMM_CAPTURE_DELAY_MS")?.parse()?);
    let profile = PathBuf::from(env::var_os("AMM_CONFIG_DIR").context("Missing capture profile")?)
        .join("settings.json");
    let prefs = settings_file::load(&profile).context("Invalid capture settings")?;
    let locale = Locale::new(&prefs.language, system_locale().as_deref());
    let runtime = tokio::runtime::Runtime::new()?;
    let handle = runtime.handle().clone();
    let target = output.clone();

    Application::new().with_assets(ui::Assets).run(move |cx| {
        ui::load_fonts(cx).expect("Unable to load AMM fonts");
        let mut options = platform::window::options(cx);
        options.show = false;
        options.focus = false;
        let view = cx
            .open_window(options, move |window, cx| {
                cx.new(|cx| Shell::new(profile, prefs, locale, handle, window, cx))
            })
            .expect("Unable to create hidden GPUI window");

        cx.spawn(async move |cx| {
            // Let GPUI load images, then force a fresh frame even without a display link.
            Timer::after(delay).await;
            view.update(cx, |s, window, _| {
                assert!(s.preview, "Shell did not enter preview mode");
                window.refresh();
            })
            .unwrap();
            cx.update(|cx| {
                AnyWindowHandle::from(view)
                    .update(cx, |_, window, cx| {
                        // Arm only this frame. Earlier layout passes must never produce a valid file.
                        std::fs::File::create_new(target).expect("Capture target must be new");
                        window.draw(cx).clear();
                    })
                    .unwrap();
                cx.quit();
            })
            .unwrap();
        })
        .detach();
    });
    ensure!(
        output.metadata()?.len() > 0,
        "No frame rendered. Build with scripts/capture-gpui.py"
    );
    Ok(())
}

#[cfg(not(all(target_os = "macos", debug_assertions)))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("The GPUI capture example requires a debug build on macOS")
}
