//! What starts the app updates with the store: the updater entity, the first state, the first
//! check, and the wake-ups (window focus, network change) that ask for another.
use crate::store::Store;
use amm_domain::{Action, app_update, i18n::Locale, settings::Settings};
use amm_effects::{
    Runtime, Sink,
    updater::{AppUpdates, LinuxPackage, convert, network_route},
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

#[derive(Default)]
struct Package {
    installed: Option<LinuxPackage>,
    appimage: bool,
    recommended: Option<&'static str>,
}
// Resolve package ownership before GPUI starts, outside its event loop.
static PACKAGE: std::sync::LazyLock<Package> = std::sync::LazyLock::new(package);

pub(crate) fn prepare() {
    std::sync::LazyLock::force(&PACKAGE);
}

#[cfg(any(target_os = "linux", test))]
fn legacy_appimage(installed: Option<LinuxPackage>, mounted: bool) -> bool {
    mounted && installed.is_none()
}

#[cfg(target_os = "linux")]
fn package() -> Package {
    let installed = LinuxPackage::detect();
    let appimage = legacy_appimage(installed, LinuxPackage::mounted_appimage());
    Package {
        installed,
        appimage,
        recommended: appimage
            .then(amm_effects::os::linux_package::recommended)
            .flatten(),
    }
}
#[cfg(not(target_os = "linux"))]
fn package() -> Package {
    Package::default()
}

/// The updater entity. Its answers go to the store through `sink`.
pub(crate) fn controller(
    backend: Arc<Runtime>,
    sink: Sink,
    cx: &mut Context<Store>,
) -> Entity<AppUpdates> {
    cx.new(|cx| {
        AppUpdates::new(crate::app_version(), PACKAGE.installed, sink, cx)
            .with_install_lock(move || backend.try_update())
    })
}

/// The state machine's first state: the saved options, what the build can do, and the package
/// facts. A debug preview shapes it into its scene.
pub(crate) fn state(
    updater: &Entity<AppUpdates>,
    prefs: &Settings,
    locale: &Locale,
    cx: &App,
) -> app_update::State {
    let updater = updater.read(cx);
    let mut state = app_update::State::new(
        convert::version(&crate::app_version()),
        locale.language().into(),
        Some(prefs.auto_update),
        prefs.update_notify,
        updater.enabled(),
        updater.needs_admin(),
    );
    if PACKAGE.appimage {
        state = state.with_appimage(PACKAGE.recommended);
    }
    #[cfg(debug_assertions)]
    super::preview::shape(&mut state);
    state
}

/// Check at startup, then on window focus and when the network comes back. Run once the
/// store exists, because the answers come back through it.
pub(crate) fn start(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) {
    #[cfg(debug_assertions)]
    super::preview::start(s, cx);
    if !s.preview {
        s.dispatch(Action::AppUpdate(app_update::Action::Startup), cx);
    }
    cx.observe_window_activation(window, |s, w, cx| {
        if w.is_window_active() {
            s.dispatch(Action::AppUpdate(app_update::Action::Wake), cx);
        }
    })
    .detach();
    if s.updater.read(cx).enabled() {
        // A new route wakes the throttled check, it never forces one.
        cx.spawn(async move |this, cx| {
            let mut previous = network_route();
            loop {
                Timer::after(Duration::from_secs(10)).await;
                let now = network_route();
                if now.is_some() && now != previous {
                    let woken = this.update(cx, |s, cx| {
                        s.dispatch(Action::AppUpdate(app_update::Action::Wake), cx)
                    });
                    if woken.is_err() {
                        break;
                    }
                } else if this.upgrade().is_none() {
                    break;
                }
                previous = now;
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{LinuxPackage, legacy_appimage};
    #[test]
    fn only_unmarked_legacy_mounts_need_migration() {
        assert!(legacy_appimage(None, true));
        assert!(!legacy_appimage(None, false));
        for package in [LinuxPackage::AppImage, LinuxPackage::Deb, LinuxPackage::Rpm] {
            assert!(!legacy_appimage(Some(package), true));
        }
    }
}
