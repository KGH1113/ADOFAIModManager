//! The shell provides preferences, UI activity and connectivity. AppUpdates owns
//! all deadlines, periodic checks, verification and the native install guard.
mod notes;
mod settings;
mod view;
use crate::shell::Shell;
use amm_domain::{i18n::Locale, settings::Settings};
use amm_effects::Runtime;
use amm_effects::updater::{AppUpdates, Busy, LinuxPackage, Phase};
use gpui::{prelude::*, *};
pub(crate) use settings::{Control, activate_control, controls, settings};
use std::{net::UdpSocket, sync::Arc, time::Duration};
pub(crate) use view::{banner, blocking, migration, toast};

pub(crate) struct State {
    controller: Entity<AppUpdates>,
    pub(crate) migration_open: bool,
    appimage: bool,
    recommended: Option<&'static str>,
    notes_open: bool,
    preview: Option<String>,
    /// The release whose new-version toast was closed. Closing never repeats it this run.
    toast_closed: Option<String>,
}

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

// UDP connect asks the kernel for a route without sending a packet or
// resolving a hostname. Changes wake the throttled controller, never force it.
fn route() -> Option<std::net::IpAddr> {
    [
        ("0.0.0.0:0", "192.0.2.1:443"),
        ("[::]:0", "[2001:db8::1]:443"),
    ]
    .into_iter()
    .find_map(|(local, dest)| {
        let socket = UdpSocket::bind(local).ok()?;
        socket.connect(dest).ok()?;
        Some(socket.local_addr().ok()?.ip())
    })
}

impl State {
    pub(crate) fn running(&self, cx: &App) -> String {
        self.controller.read(cx).view().running.to_string()
    }

    pub(crate) fn new(
        backend: Arc<Runtime>,
        prefs: &Settings,
        locale: &Locale,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let package = &*PACKAGE;
        let controller = cx.new(|cx| {
            AppUpdates::new(
                crate::app_version(),
                locale.language(),
                Some(prefs.auto_update),
                prefs.update_notify,
                package.installed,
                cx,
            )
            .with_install_lock(move || backend.try_update())
        });
        controller.update(cx, |u, cx| u.bind_window(window, cx));
        cx.observe(&controller, |s, u, cx| {
            if u.read(cx).view().available.is_none() {
                s.updates.notes_open = false;
            }
            cx.notify()
        })
        .detach();
        if controller.read(cx).view().enabled {
            let weak = controller.downgrade();
            cx.spawn(async move |_, cx| {
                let mut previous = route();
                loop {
                    Timer::after(Duration::from_secs(10)).await;
                    let now = route();
                    if now.is_some() && now != previous {
                        if weak.update(cx, |u, cx| u.wake(cx)).is_err() {
                            break;
                        }
                    } else if weak.upgrade().is_none() {
                        break;
                    }
                    previous = now;
                }
            })
            .detach();
        }
        let preview = preview();
        // Exercise a deferred update on any existing offline page fixture.
        #[cfg(debug_assertions)]
        let preview = if crate::pages::preview_enabled() {
            std::env::var("AMM_UPDATE_PREVIEW")
                .ok()
                .filter(|p| {
                    matches!(
                        p.as_str(),
                        "63-ready" | "63-downloading" | "63-retry" | "63-available"
                    )
                })
                .or(preview)
        } else {
            preview
        };
        let appimage = package.appimage || preview.as_deref().is_some_and(|p| p.starts_with("64-"));
        Self {
            controller,
            appimage,
            recommended: package.recommended,
            migration_open: appimage && preview.as_deref() != Some("64-settings"),
            notes_open: preview.as_deref() == Some("62-notes"),
            preview,
            toast_closed: None,
        }
    }

    pub(crate) fn sync(&self, locale: &Locale, prefs: &Settings, cx: &mut App) {
        self.controller.update(cx, |u, cx| {
            if u.view().language != locale.language() {
                u.set_language(locale.language(), cx);
            }
            u.set_automatic(prefs.auto_update, cx);
            u.set_notify(prefs.update_notify, cx);
        });
    }

    pub(crate) fn blocking(&self, cx: &App) -> bool {
        self.controller.read(cx).view().blocking()
            || matches!(
                self.preview.as_deref(),
                Some(
                    "62-hold"
                        | "62-download"
                        | "62-ready"
                        | "62-notes"
                        | "62-linux"
                        | "62-installing"
                )
            )
    }

    pub(crate) fn defer(&mut self, cx: &mut Context<Shell>) {
        if self.controller.read(cx).view().phase == Phase::Installing
            || self.preview.as_deref() == Some("62-installing")
        {
            return;
        }
        self.notes_open = false;
        self.preview = match self.preview.as_deref() {
            Some("62-download") => Some("63-downloading".into()),
            Some("62-ready" | "62-notes") => Some("63-ready".into()),
            Some("62-linux") => Some("63-linux".into()),
            _ => None,
        };
        self.controller.update(cx, AppUpdates::defer);
    }
}

pub(crate) fn preview() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("AMM_PREVIEW")
            .ok()
            .filter(|p| matches!(p.split_once('-'), Some(("61" | "62" | "63" | "64", _))))
    } else {
        None
    }
}

pub(crate) fn sync_busy(s: &Shell, cx: &mut App) {
    let busy = Busy {
        engine: s.busy.is_some() || s.app.mods.busy() || s.app.game.loading || s.launch_pending(),
        mod_download: s.app.mods.download().is_some() || s.busy == Some("catalog.downloading"),
        import_confirmation: s.app.mods.import_pending() || s.app.mods.queued() > 0,
    };
    if s.updates.controller.read(cx).view().busy != busy {
        s.updates
            .controller
            .update(cx, |u, cx| u.set_busy(busy, cx));
    }
}

fn act(s: &mut Shell, confirm: bool, cx: &mut Context<Shell>) {
    // Recheck in the click handler, even between a queued file event and paint.
    sync_busy(s, cx);
    if s.updates.preview.is_some() {
        s.updates.preview = Some(
            match s.updates.display(cx).phase {
                Phase::Ready => "62-installing",
                Phase::Available => "63-downloading",
                _ => "61-checking",
            }
            .into(),
        );
        cx.notify();
        return;
    }
    s.updates.controller.update(cx, |u, cx| {
        if confirm {
            u.confirm(cx);
        } else if u.view().phase == Phase::Ready {
            u.restart(cx);
        } else if u.view().can_download() {
            u.download(cx);
        } else {
            u.check(cx);
        }
    });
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
