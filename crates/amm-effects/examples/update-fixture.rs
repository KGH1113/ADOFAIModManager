//! Local packaging smoke test. Compile A and B with different
//! AMM_EXAMPLE_VERSION values. Only an explicit flag approves installation.
use amm_effects::updater::{AppUpdates, Phase, Version};
use gpui::{
    Application, Bounds, Context, Entity, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    size,
};
use std::io::Write as _;

struct Fixture {
    updates: Entity<AppUpdates>,
}

fn record(message: impl std::fmt::Display) {
    let line = format!("pid={} {message}", std::process::id());
    eprintln!("{line}");
    // The macOS relaunch via 'open' does not inherit stdout or the parent's environment.
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe
            .ancestors()
            .find(|p| p.extension().is_some_and(|ext| ext == "app"))
        && let Some(dir) = root.parent()
        && let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("fixture.log"))
    {
        let _ = writeln!(log, "{line}");
    }
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.updates.read(cx).view();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(format!("ADOFAI Mod Manager {}", view.running))
    }
}

fn main() {
    let version =
        Version::parse(option_env!("AMM_EXAMPLE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")))
            .unwrap();
    let approve = std::env::args().any(|arg| arg == "--approve-test-update");
    Application::new().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(420.), px(150.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let updates = cx.new(|cx| AppUpdates::new(version, "ko", None, true, None, cx));
                updates.update(cx, |this, cx| this.bind_window(window, cx));
                record(format!(
                    "GPUI running={} phase={:?}",
                    updates.read(cx).view().running,
                    updates.read(cx).view().phase
                ));
                cx.new(|cx| {
                    let mut last = Phase::Idle;
                    cx.observe(&updates, move |_, updates, cx| {
                        let view = updates.read(cx).view();
                        if view.phase != last || view.error.is_some() {
                            record(format!(
                                "phase={:?} confirming={} error={:?}",
                                view.phase,
                                view.confirming(),
                                view.error
                            ));
                            last = view.phase;
                        }
                        if approve && view.confirming() {
                            record("approve-test-update");
                            updates.update(cx, |updates, cx| updates.confirm(cx));
                        }
                        cx.notify();
                    })
                    .detach();
                    Fixture { updates }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
