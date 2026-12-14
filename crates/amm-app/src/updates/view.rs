use super::{State, act};
use crate::{
    PRODUCT, platform,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_update::{CONFIRM_DESCRIPTION_KEY, CONFIRM_TITLE_KEY, LATER_KEY, NOTES_KEY, Phase};
use gpui::{prelude::*, *};
use std::sync::{Arc, LazyLock};

const LAST_APPIMAGE: &str = "0.2.6";
const DOWNLOAD_PAGE: &str = "https://github.com/KGH1113/ADOFAIModManager/releases/latest";
static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../../Resources/AppIconMaster.png").to_vec(),
    ))
});

pub(super) struct Display<'a> {
    pub(super) phase: Phase,
    status: &'static str,
    action: &'static str,
    enabled: bool,
    admin: Option<&'static str>,
    version: Option<String>,
    notes: Option<&'a str>,
}

impl State {
    pub(crate) fn has_notes(&self, cx: &App) -> bool {
        self.display(cx).notes.is_some()
    }
    pub(super) fn display<'a>(&self, cx: &'a App) -> Display<'a> {
        let view = self.controller.read(cx).view();
        let mut display = Display {
            phase: view.phase,
            status: view.status_key(),
            action: view.action_key(),
            enabled: view.can_restart() || view.can_check(),
            admin: view.admin_warning_key(),
            version: view.available.as_ref().map(ToString::to_string),
            notes: view.notes.as_deref().filter(|s| !s.trim().is_empty()),
        };
        // Screenshot fixtures only. They have no installer and make no feed requests.
        if let Some(p) = self.preview.as_deref() {
            let (phase, status) = match p {
                "62-hold" | "61-checking" => (Phase::Checking, "updates.checking"),
                "62-download" | "63-downloading" => (Phase::Downloading, "updates.downloading"),
                "62-installing" => (Phase::Installing, "updates.installing"),
                "62-error" | "63-check-error" => (Phase::Error, "updates.error"),
                "63-retry" => (Phase::Ready, "updates.error"),
                "62-ready" | "62-linux" | "62-notes" | "63-ready" | "63-settings" | "63-linux" => {
                    (Phase::Ready, "updates.ready")
                }
                "61-unchecked" => (Phase::Idle, "updates.hint"),
                _ => (Phase::Idle, "updates.current"),
            };
            display.phase = phase;
            display.status = status;
            display.action = match phase {
                Phase::Ready => "updates.restart",
                Phase::Error => "updates.retry",
                _ => "updates.check",
            };
            display.enabled = matches!(phase, Phase::Ready | Phase::Idle | Phase::Error)
                && view.busy == Default::default();
            if matches!(phase, Phase::Ready | Phase::Downloading | Phase::Installing)
                || p == "62-error"
            {
                display.version = Some("0.3.3".into());
                display.notes = Some("ADOFAI Mod Manager v0.3.3 · Preview");
            }
            display.admin = (p == "62-linux").then_some("updates.confirmAdmin");
        }
        display
    }
}

fn message(s: &Shell, key: &str, version: Option<&str>) -> String {
    s.locale
        .format(key, &[("version", version.unwrap_or_default())])
}

fn later(s: &Shell, cx: &Context<Shell>) -> Stateful<Div> {
    button(
        "later",
        Variant::Secondary,
        ButtonSize::Normal,
        None,
        s.t(LATER_KEY),
        true,
        cx.listener(|s, _, _, cx| s.updates.defer(cx)),
    )
}

fn action(s: &Shell, d: &Display, confirm: bool, cx: &Context<Shell>) -> Stateful<Div> {
    let ready = d.phase == Phase::Ready;
    button(
        if confirm {
            "update-confirm"
        } else {
            "update-action"
        },
        if ready {
            Variant::Primary
        } else {
            Variant::Secondary
        },
        if confirm {
            ButtonSize::Normal
        } else {
            ButtonSize::Small
        },
        matches!(d.phase, Phase::Checking | Phase::Downloading).then_some("loading"),
        s.t(d.action),
        d.enabled,
        cx.listener(move |s, _, _, cx| act(s, confirm, cx)),
    )
}

fn notes(s: &Shell, text: &str, compact: bool, cx: &Context<Shell>) -> Div {
    let open = s.updates.notes_open;
    column()
        .w_full()
        .items_start()
        .child(
            row()
                .id("notes-toggle")
                .gap(u(4.))
                .cursor_pointer()
                .text_size(u(12.))
                .child(icon(if open { "down" } else { "right" }, 12., FOREGROUND))
                .child(s.t(NOTES_KEY))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.updates.notes_open = !s.updates.notes_open;
                    cx.notify();
                })),
        )
        .when(open, |e| {
            e.child(
                scroll_area("notes-body")
                    .w_full()
                    .h_auto()
                    .max_h(u(if compact { 36. } else { 100. }))
                    .text_size(u(12.))
                    .line_height(u(18.))
                    .child(text.to_owned()),
            )
        })
}

pub(crate) fn blocking(s: &Shell, window: &Window, cx: &mut Context<Shell>) -> Div {
    let d = s.updates.display(cx);
    let body = column()
        .size_full()
        .items_center()
        .justify_center()
        .gap(u(14.));
    let body = if d.phase == Phase::Ready {
        let weak = cx.weak_entity();
        body.child(
            dialog(
                s.t(CONFIRM_TITLE_KEY),
                s.t("common.close"),
                column()
                    .gap(u(18.))
                    .child(muted(message(
                        s,
                        CONFIRM_DESCRIPTION_KEY,
                        d.version.as_deref(),
                    )))
                    .when_some(d.admin, |e, key| {
                        e.child(div().text_size(u(13.)).child(s.t(key)))
                    })
                    .when_some(d.notes, |e, n| e.child(notes(s, n, false, cx)))
                    .child(
                        row()
                            .justify_end()
                            .gap(u(8.))
                            .child(later(s, cx))
                            .child(action(s, &d, true, cx)),
                    ),
                false,
                move |_, cx| {
                    let _ = weak.update(cx, |s, cx| s.updates.defer(cx));
                },
            )
            .when(d.notes.is_some(), |e| {
                let top = (window.viewport_size().height / 2.
                    - window.rem_size() * (if d.admin.is_some() { 125. } else { 105. } / 16.))
                    .max(px(0.));
                e.items_start().pt(top)
            }),
        )
    } else {
        body.child(img(LOGO.clone()).size(u(64.)))
            .child(heading(PRODUCT, 24.))
            .child(muted(message(s, d.status, d.version.as_deref())))
            .when(d.phase != Phase::Installing, |e| e.child(later(s, cx)))
    };
    #[cfg(target_os = "macos")]
    let body = body.child(
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(u(28.))
            .on_mouse_down(MouseButton::Left, |_, w, _| {
                platform::window::move_window(w)
            }),
    );
    body
}

pub(crate) fn banner(s: &Shell, cx: &Context<Shell>) -> Option<Stateful<Div>> {
    let d = s.updates.display(cx);
    let version = d.version.as_deref()?;
    Some(
        row()
            .id("update-banner")
            .absolute()
            .top(u(44.))
            .right(u(24.))
            .max_w(relative(0.92))
            .occlude()
            .bg(rgb(POPOVER))
            .rounded(u(14.))
            .border_1()
            .border_color(rgba(BORDER))
            .shadow_lg()
            .gap(u(16.))
            .px(u(16.))
            .py(u(12.))
            .text_size(u(13.))
            .child(message(s, d.status, Some(version)))
            .child(action(s, &d, false, cx)),
    )
}

pub(crate) fn settings(s: &Shell, cx: &Context<Shell>) -> Div {
    let d = s.updates.display(cx);
    let mut status = message(s, d.status, d.version.as_deref());
    if d.phase == Phase::Ready
        && (super::PACKAGE.installed.is_some() || s.updates.preview.as_deref() == Some("63-linux"))
    {
        status.push('\n');
        status.push_str(&s.t("updates.confirmAdmin"));
    }
    let status = muted(status).text_size(u(12.)).line_height(u(18.));
    let mut body = column()
        .w_full()
        .items_start()
        .gap(u(if s.compact { 8. } else { 12. }));
    if s.updates.appimage {
        body = body.child(
            row()
                .w_full()
                .gap(u(12.))
                .child(
                    muted(message(s, "migration.settings", Some(LAST_APPIMAGE)))
                        .flex_1()
                        .min_w_0()
                        .text_size(u(12.)),
                )
                .child(migration_link(s, true)),
        );
    }
    if s.compact && (d.notes.is_some() || s.updates.appimage) {
        body = body.child(
            row()
                .w_full()
                .justify_between()
                .gap(u(8.))
                .child(status.flex_1().min_w_0())
                .child(action(s, &d, false, cx)),
        );
        body.when_some(d.notes, |e, n| e.child(notes(s, n, true, cx)))
    } else {
        body.child(status)
            .when_some(d.notes, |e, n| e.child(notes(s, n, false, cx)))
            .child(action(s, &d, false, cx))
    }
}

fn migration_link(s: &Shell, small: bool) -> Stateful<Div> {
    button(
        "migration-link",
        if small {
            Variant::Secondary
        } else {
            Variant::Primary
        },
        if small {
            ButtonSize::Small
        } else {
            ButtonSize::Normal
        },
        None,
        s.t("migration.open"),
        true,
        |_, _, cx| {
            let _ = platform::open_external(cx, DOWNLOAD_PAGE);
        },
    )
}

pub(crate) fn migration(s: &Shell, cx: &Context<Shell>) -> Div {
    let weak = cx.weak_entity();
    let download_key = match s.updates.recommended {
        Some("deb") => "migration.download.deb",
        Some("rpm") => "migration.download.rpm",
        _ => "migration.download",
    };
    dialog(
        s.t("migration.title"),
        s.t("common.close"),
        column()
            .gap(u(14.))
            .text_size(u(13.))
            .child(muted(message(
                s,
                "migration.description",
                Some(LAST_APPIMAGE),
            )))
            .children(
                [download_key, "migration.remove"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, key)| {
                        row()
                            .items_start()
                            .gap(u(8.))
                            .child(format!("{}.", i + 1))
                            .child(div().flex_1().min_w_0().child(s.t(key)))
                    }),
            )
            .child(
                row()
                    .justify_end()
                    .gap(u(8.))
                    .child(button(
                        "later",
                        Variant::Secondary,
                        ButtonSize::Normal,
                        None,
                        s.t("migration.later"),
                        true,
                        cx.listener(|s, _, _, cx| {
                            s.updates.migration_open = false;
                            cx.notify();
                        }),
                    ))
                    .child(migration_link(s, false)),
            ),
        false,
        move |_, cx| {
            let _ = weak.update(cx, |s, cx| {
                s.updates.migration_open = false;
                cx.notify();
            });
        },
    )
}
