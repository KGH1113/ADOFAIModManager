use super::{State, act};
use crate::{
    PRODUCT, platform,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_effects::updater::{
    CONFIRM_DESCRIPTION_KEY, CONFIRM_TITLE_KEY, LATER_KEY, NOTES_KEY, Phase,
};
use gpui::{prelude::*, *};
use std::sync::{Arc, LazyLock};

pub(super) const LAST_APPIMAGE: &str = "0.2.6";
pub(super) const DOWNLOAD_PAGE: &str =
    "https://github.com/KGH1113/ADOFAIModManager/releases/latest";
static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../../resources/AppIconMaster.png").to_vec(),
    ))
});

pub(super) struct Display<'a> {
    pub(super) phase: Phase,
    pub(super) status: &'static str,
    action: &'static str,
    pub(super) enabled: bool,
    pub(super) progress: Option<(u64, Option<u64>)>,
    admin: Option<&'static str>,
    pub(super) version: Option<String>,
    pub(super) notes: Option<&'a str>,
}

impl State {
    pub(super) fn display<'a>(&self, cx: &'a App) -> Display<'a> {
        let view = self.controller.read(cx).view();
        #[cfg(debug_assertions)]
        if let Some(p) = self.preview.as_deref() {
            return Display::fixture(p, &view.language, view.busy != Default::default());
        }
        Display {
            phase: view.phase,
            status: view.status_key(),
            action: view.action_key(),
            enabled: view.can_restart() || view.can_check() || view.can_download(),
            progress: view.progress,
            admin: view.admin_warning_key(),
            version: view.available.as_ref().map(ToString::to_string),
            notes: view.notes.as_deref().filter(|s| !s.trim().is_empty()),
        }
    }
}

// Offline screens use the same status card, key bindings and lock rules.
#[cfg(any(test, debug_assertions))]
impl Display<'static> {
    pub(super) fn fixture(scene: &str, language: &str, busy: bool) -> Self {
        let (phase, status) = match scene {
            "62-hold" | "61-checking" => (Phase::Checking, "updates.checking"),
            "61-available" | "63-available" => (Phase::Available, "updates.available"),
            "61-manual" => (Phase::Idle, "updates.hintManual"),
            "61-notify" => (Phase::Idle, "updates.hintNotify"),
            "62-download" | "63-downloading" | "61-download" | "61-unknown" | "61-notes" => {
                (Phase::Downloading, "updates.downloading")
            }
            "62-installing" | "61-installing" => (Phase::Installing, "updates.installing"),
            "62-error" | "63-check-error" | "61-error" => (Phase::Error, "updates.error"),
            "63-retry" | "61-retry" => (Phase::Ready, "updates.error"),
            "62-ready" | "62-linux" | "62-notes" | "63-ready" | "63-settings" | "63-linux"
            | "61-ready" | "61-locked" | "61-linux" | "61-empty" => (Phase::Ready, "updates.ready"),
            "61-unchecked" => (Phase::Idle, "updates.hint"),
            _ => (Phase::Idle, "updates.current"),
        };
        let available = matches!(
            phase,
            Phase::Available | Phase::Downloading | Phase::Ready | Phase::Installing
        ) || scene == "62-error";
        let action = match phase {
            Phase::Ready => "updates.restart",
            Phase::Available => "updates.download",
            Phase::Error => "updates.retry",
            _ => "updates.check",
        };
        const KO: &str = "- Tauri 대신 네이티브 GPUI로 다시 만들었어요.\n- Linux AppImage를 다시 지원해요.\n- 업데이트 창이 저장한 언어로 표시돼요.";
        const EN: &str = "- Native **GPUI** interface\n- Linux AppImage support\n- Update dialogs use your saved language.";
        static LONG_KO: LazyLock<String> = LazyLock::new(|| format!("{KO}\n").repeat(8));
        static LONG_EN: LazyLock<String> = LazyLock::new(|| format!("{EN}\n").repeat(8));
        let notes = match (scene, language) {
            ("61-notes", "ko") => LONG_KO.as_str(),
            ("61-notes", _) => LONG_EN.as_str(),
            (_, "ko") => KO,
            _ => EN,
        };
        Self {
            phase,
            status,
            action,
            enabled: (matches!(phase, Phase::Idle | Phase::Error | Phase::Available)
                && scene != "61-disabled")
                || (phase == Phase::Ready && !busy && scene != "61-locked"),
            progress: (phase == Phase::Downloading)
                .then_some((42, (scene != "61-unknown").then_some(100))),
            version: available.then(|| "0.3.3".into()),
            admin: (scene == "62-linux").then_some("updates.confirmAdmin"),
            notes: (available && scene != "61-empty").then_some(notes),
        }
    }
}

pub(super) fn message(s: &Shell, key: &str, version: Option<&str>) -> String {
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

fn notes(s: &Shell, text: &str, cx: &Context<Shell>) -> Div {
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
                    .max_h(u(100.))
                    .text_size(u(12.))
                    .line_height(u(18.))
                    .child(super::notes::render(text)),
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
                    .when_some(d.notes, |e, n| e.child(notes(s, n, cx)))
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
    // A found release is announced by the toast, not the title strip.
    if d.phase == Phase::Available {
        return None;
    }
    let version = d.version.as_deref()?;
    Some(
        row()
            .id("update-banner")
            .max_w(relative(0.7))
            .mr(u(if s.onboarding_open { 0. } else { 24. }))
            .gap(u(10.))
            .child(
                muted(message(s, d.status, Some(version)))
                    .id("open-update-settings")
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(FOREGROUND)))
                    .on_click(
                        cx.listener(|s, _, _, cx| crate::pages::settings::open_updates(s, cx)),
                    )
                    .text_size(u(12.))
                    .min_w_0()
                    .truncate(),
            )
            .child(action(s, &d, false, cx).h(u(24.)).rounded(u(7.))),
    )
}

/// The new-version toast for a release that a notification-only check found.
pub(crate) fn toast(s: &Shell, cx: &Context<Shell>) -> Option<Div> {
    let d = s.updates.display(cx);
    if d.phase != Phase::Available {
        return None;
    }
    let version = d.version.clone()?;
    if s.updates.toast_closed.as_deref() == Some(version.as_str()) {
        return None;
    }
    let closed = version.clone();
    let toast = row()
        .bg(rgb(POPOVER))
        .border_1()
        .border_color(rgba(INPUT))
        .rounded(u(14.))
        .shadow_lg()
        .pl(u(15.))
        .pr(u(8.))
        .py(u(8.))
        .min_h(u(50.))
        .gap(u(10.))
        .max_w(relative(0.96))
        .child(icon("download", 17., BRAND_TEXT))
        .child(heading(s.t(CONFIRM_TITLE_KEY), 13.).flex_shrink_0())
        .child(
            muted(message(s, d.status, Some(&version)))
                .id("update-toast-settings")
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(FOREGROUND)))
                .on_click(cx.listener(|s, _, _, cx| crate::pages::settings::open_updates(s, cx)))
                .text_size(u(12.))
                .min_w_0()
                .line_height(u(17.)),
        )
        .child(
            row()
                .gap(u(4.))
                .ml(u(10.))
                .flex_shrink_0()
                .child(button(
                    "update-toast-close",
                    Variant::Ghost,
                    ButtonSize::Small,
                    None,
                    s.t("common.close"),
                    true,
                    cx.listener(move |s, _, _, cx| {
                        s.updates.toast_closed = Some(closed.clone());
                        cx.notify();
                    }),
                ))
                .child(button(
                    "update-toast-download",
                    Variant::Primary,
                    ButtonSize::Small,
                    None,
                    s.t(d.action),
                    d.enabled,
                    cx.listener(|s, _, _, cx| act(s, false, cx)),
                )),
        );
    Some(
        column()
            .items_center()
            .flex_shrink_0()
            .pt(u(4.))
            .pb(u(if s.compact { 12. } else { 22. }))
            .child(toast),
    )
}

pub(super) fn migration_link(s: &Shell, small: bool) -> Stateful<Div> {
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
