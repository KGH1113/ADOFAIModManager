//! The shell provides preferences, UI activity and connectivity. AppUpdates owns
//! all deadlines, periodic checks, verification and the native install guard.
mod view;
use crate::shell::Shell;
use amm_core::{
    Runtime,
    settings::{Locale, Settings},
};
use amm_update::{AppUpdates, Busy, LinuxPackage, Phase};
use gpui::{prelude::*, *};
use std::{net::UdpSocket, sync::Arc, time::Duration};
pub(crate) use view::{banner, blocking, migration, settings};

pub(crate) struct State {
    controller: Entity<AppUpdates>,
    pub(crate) migration_open: bool,
    appimage: bool,
    recommended: Option<&'static str>,
    notes_open: bool,
    preview: Option<String>,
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

#[cfg(target_os = "linux")]
fn package() -> Package {
    // A distro recommendation alone does not establish ownership of this executable.
    if std::env::var_os("APPIMAGE").is_some() {
        return Package {
            appimage: true,
            recommended: amm_core::linux_package::recommended(),
            installed: None,
        };
    }
    let installed = std::env::current_exe().ok().and_then(|exe| {
        [
            ("/usr/bin/dpkg-query", "-S", LinuxPackage::Deb),
            ("/usr/bin/rpm", "-qf", LinuxPackage::Rpm),
        ]
        .into_iter()
        .find_map(|(cmd, flag, package)| {
            std::process::Command::new(cmd)
                .arg(flag)
                .arg(&exe)
                .output()
                .is_ok_and(|out| out.status.success())
                .then_some(package)
        })
    });
    Package {
        installed,
        ..Default::default()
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
        let appimage = package.appimage || preview.as_deref().is_some_and(|p| p.starts_with("64-"));
        Self {
            controller,
            appimage,
            recommended: package.recommended,
            migration_open: appimage && preview.as_deref() != Some("64-settings"),
            notes_open: preview.as_deref() == Some("62-notes"),
            preview,
        }
    }

    pub(crate) fn sync(&self, locale: &Locale, prefs: &Settings, cx: &mut App) {
        self.controller.update(cx, |u, cx| {
            if u.view().language != locale.language() {
                u.set_language(locale.language(), cx);
            }
            u.set_automatic(prefs.auto_update, cx);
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
        engine: s.busy.is_some() || s.status_task.is_some() || s.launch_pending(),
        mod_download: s.mods.download().is_some() || s.busy == Some("catalog.downloading"),
        import_confirmation: s.pending_import || !s.imports.is_empty(),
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
            if s.updates.display(cx).phase == Phase::Ready {
                "62-installing"
            } else {
                "61-checking"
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
        } else {
            u.check(cx);
        }
    });
}
