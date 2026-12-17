use super::act;
#[cfg(target_os = "macos")]
use crate::platform;
use crate::{
    PRODUCT,
    store::Store,
    ui::{theme::*, *},
};
use amm_domain::{
    Action,
    app_update::{
        self, Phase, State,
        state::{CONFIRM_DESCRIPTION_KEY, CONFIRM_TITLE_KEY, LAST_APPIMAGE, LATER_KEY, NOTES_KEY},
    },
};
use gpui::{prelude::*, *};
use std::sync::{Arc, LazyLock};

static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../../../resources/AppIconMaster.png").to_vec(),
    ))
});

/// What the status card, the dialog and the toast show, derived from the update state.
pub(super) struct Display {
    pub(super) phase: Phase,
    pub(super) status: &'static str,
    action: &'static str,
    pub(super) enabled: bool,
    pub(super) progress: Option<(u64, Option<u64>)>,
    admin: Option<&'static str>,
    pub(super) version: Option<String>,
    pub(super) notes: Option<String>,
}

impl Display {
    pub(super) fn of(state: &State) -> Self {
        Self {
            phase: state.phase,
            status: state.status_key(),
            action: state.action_key(),
            enabled: state.can_restart() || state.can_check() || state.can_download(),
            progress: state.progress,
            admin: state.admin_warning_key(),
            version: state.available.as_ref().map(ToString::to_string),
            notes: state.notes.clone().filter(|s| !s.trim().is_empty()),
        }
    }

    // Offline screens use the same status card, key bindings and lock rules.
    #[cfg(test)]
    pub(super) fn fixture(scene: &str, language: &str, busy: bool) -> Self {
        Self::of(&app_update::fixture::state(scene, language, busy))
    }
}

pub(super) fn display(s: &Store) -> Display {
    Display::of(&s.app.app_update)
}

pub(super) fn message(s: &Store, key: &str, version: Option<&str>) -> String {
    s.app
        .settings
        .locale
        .format(key, &[("version", version.unwrap_or_default())])
}

fn later(s: &Store, cx: &Context<Store>) -> Stateful<Div> {
    button(
        "later",
        Variant::Secondary,
        ButtonSize::Normal,
        None,
        s.t(LATER_KEY),
        true,
        cx.listener(|s, _, _, cx| s.dispatch(Action::AppUpdate(app_update::Action::Defer), cx)),
    )
}

fn action(s: &Store, d: &Display, confirm: bool, cx: &Context<Store>) -> Stateful<Div> {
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

fn notes(s: &Store, text: &str, cx: &Context<Store>) -> Div {
    let open = s.app.app_update.notes_open;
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
                    s.dispatch(Action::AppUpdate(app_update::Action::ToggleNotes), cx)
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

pub(crate) fn blocking(s: &Store, window: &Window, cx: &mut Context<Store>) -> Div {
    let d = display(s);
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
                    .when_some(d.notes.as_deref(), |e, n| e.child(notes(s, n, cx)))
                    .child(
                        row()
                            .justify_end()
                            .gap(u(8.))
                            .child(later(s, cx))
                            .child(action(s, &d, true, cx)),
                    ),
                false,
                move |_, cx| {
                    let _ = weak.update(cx, |s, cx| {
                        s.dispatch(Action::AppUpdate(app_update::Action::Defer), cx)
                    });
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

pub(crate) fn banner(s: &Store, cx: &Context<Store>) -> Option<Stateful<Div>> {
    let d = display(s);
    // A found release is announced by the toast, not the title strip.
    if d.phase == Phase::Available {
        return None;
    }
    let version = d.version.as_deref()?;
    Some(
        row()
            .id("update-banner")
            .max_w(relative(0.7))
            .mr(u(if s.app.onboarding.open { 0. } else { 24. }))
            .gap(u(10.))
            .child(
                muted(message(s, d.status, Some(version)))
                    .id("open-update-settings")
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(FOREGROUND)))
                    .on_click(
                        cx.listener(|s, _, _, cx| crate::views::settings::open_updates(s, cx)),
                    )
                    .text_size(u(12.))
                    .min_w_0()
                    .truncate(),
            )
            .child(action(s, &d, false, cx).h(u(24.)).rounded(u(7.))),
    )
}

/// The new-version toast for a release that a notification-only check found.
pub(crate) fn toast(s: &Store, cx: &Context<Store>) -> Option<Div> {
    let d = display(s);
    if d.phase != Phase::Available {
        return None;
    }
    let version = d.version.clone()?;
    let closed = s.app.app_update.available.clone()?;
    if s.app.app_update.toast_closed.as_ref() == Some(&closed) {
        return None;
    }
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
                .on_click(cx.listener(|s, _, _, cx| crate::views::settings::open_updates(s, cx)))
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
                        s.dispatch(
                            Action::AppUpdate(app_update::Action::CloseToast(closed.clone())),
                            cx,
                        )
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
            .pb(u(if s.app.ui.compact { 12. } else { 22. }))
            .child(toast),
    )
}

pub(super) fn migration_link(s: &Store, small: bool, cx: &Context<Store>) -> Stateful<Div> {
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
        cx.listener(|s, _, _, cx| {
            s.dispatch(Action::AppUpdate(app_update::Action::OpenDownloadPage), cx)
        }),
    )
}

pub(crate) fn migration(s: &Store, cx: &Context<Store>) -> Div {
    let weak = cx.weak_entity();
    let download_key = match s.app.app_update.recommended {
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
                            s.dispatch(Action::AppUpdate(app_update::Action::DismissMigration), cx)
                        }),
                    ))
                    .child(migration_link(s, false, cx)),
            ),
        false,
        move |_, cx| {
            let _ = weak.update(cx, |s, cx| {
                s.dispatch(Action::AppUpdate(app_update::Action::DismissMigration), cx)
            });
        },
    )
}
