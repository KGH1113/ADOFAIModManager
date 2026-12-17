//! Local packaging smoke test. Compile A and B with different
//! AMM_EXAMPLE_VERSION values. Only an explicit flag approves installation.
use amm_domain::{
    Action, AppState, Effect, Env, Platform,
    app_update::{self, Phase},
};
use amm_effects::{
    Sink,
    updater::{AppUpdates, Version, convert},
};
use gpui::{
    Application, Bounds, Context, Entity, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    size,
};
use std::{
    io::Write as _,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

/// A store with only the update feature: the domain decides, `AppUpdates` carries it out.
struct Fixture {
    app: AppState,
    updates: Entity<AppUpdates>,
    last: Phase,
    approve: bool,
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

impl Fixture {
    fn dispatch(&mut self, action: app_update::Action, cx: &mut Context<Self>) {
        let env = Env {
            now_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            platform: Platform::Macos,
            preview: false,
        };
        for effect in amm_domain::update(&mut self.app, Action::AppUpdate(action), &env) {
            if let Effect::AppUpdate(effect) = effect {
                self.updates
                    .update(cx, |updates, cx| updates.run(effect, cx));
            }
        }
        let state = &self.app.app_update;
        if state.phase != self.last || state.error.is_some() {
            record(format!(
                "phase={:?} confirming={} error={:?}",
                state.phase,
                state.confirming(),
                state.error
            ));
            self.last = state.phase;
        }
        if self.approve && state.confirming() {
            record("approve-test-update");
            self.dispatch(app_update::Action::Confirm, cx);
        }
        cx.notify();
    }
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(format!(
                "ADOFAI Mod Manager {}",
                self.app.app_update.running
            ))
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
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let sink: Sink = Arc::new(move |action| {
                    let _ = tx.send(action);
                });
                let updates = cx.new(|cx| AppUpdates::new(version.clone(), None, sink, cx));
                let state = app_update::State::new(
                    convert::version(&version),
                    "ko".into(),
                    None,
                    true,
                    updates.read(cx).enabled(),
                    updates.read(cx).needs_admin(),
                );
                record(format!(
                    "GPUI running={} phase={:?}",
                    state.running, state.phase
                ));
                cx.new(|cx| {
                    // The updater answers through the sink; deliver each answer to the store.
                    cx.spawn(async move |this: gpui::WeakEntity<Fixture>, cx| {
                        let _ =
                            this.update(cx, |f, cx| f.dispatch(app_update::Action::Startup, cx));
                        while let Some(Action::AppUpdate(action)) = rx.recv().await {
                            if this.update(cx, |f, cx| f.dispatch(action, cx)).is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                    // Window focus wakes the check, as the app does.
                    cx.observe_window_activation(window, |f, window, cx| {
                        if window.is_window_active() {
                            f.dispatch(app_update::Action::Wake, cx);
                        }
                    })
                    .detach();
                    Fixture {
                        app: AppState {
                            app_update: state,
                            ..Default::default()
                        },
                        updates,
                        last: Phase::Idle,
                        approve,
                    }
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
