use crate::{
    PRODUCT, app_version,
    shell::Shell,
    ui::{theme::*, *},
    updates,
};
use amm_core::settings::LANGS;
use gpui::{prelude::*, *};

#[derive(Default)]
pub struct State {}
pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let labels = vec![
        s.t("settings.system"),
        "한국어".into(),
        "English".into(),
        "Español (Latinoamérica)".into(),
        "简体中文".into(),
    ];
    let selected = LANGS
        .iter()
        .position(|&l| l == s.prefs.language)
        .unwrap_or_default();
    let weak = cx.weak_entity();
    let change = weak.clone();
    let lang = select(
        "language",
        labels,
        selected,
        210.,
        window,
        cx,
        move |idx, _, cx| {
            let _ = change.update(cx, |s, cx| {
                s.prefs.language = LANGS[idx].into();
                s.save_preferences(cx)
            });
        },
    )
    .into_any_element();
    let with_notes = s.updates.has_notes(cx);
    let spacing = if s.compact && with_notes {
        12.
    } else if s.compact {
        14.
    } else {
        21.
    };
    let section = || {
        row()
            .w_full()
            .justify_between()
            .gap(u(16.))
            .border_t_1()
            .border_color(rgba(BORDER))
            .pt(u(spacing))
    };
    let automatic = s.prefs.auto_update;
    let toggle = section()
        .id("auto-update")
        .cursor_pointer()
        .child(
            column()
                .flex_1()
                .min_w_0()
                .gap(u(3.))
                .child(s.t("settings.autoUpdate"))
                .child(
                    muted(s.t("settings.autoUpdateHint"))
                        .text_size(u(12.))
                        .line_height(u(19.)),
                ),
        )
        .child(
            row()
                .size(u(16.))
                .flex_shrink_0()
                .rounded(u(2.))
                .justify_center()
                .when_else(
                    automatic,
                    |e| e.bg(rgb(PRIMARY)).child(icon("check", 16., PRIMARY_TEXT)),
                    |e| e.border_1().border_color(rgb(MUTED)),
                ),
        )
        .on_click(cx.listener(|s, _, _, cx| {
            s.prefs.auto_update = !s.prefs.auto_update;
            s.save_preferences(cx);
        }));
    let replay = button(
        "replay",
        Variant::Secondary,
        ButtonSize::Small,
        None,
        s.t("manager.returnToWelcome"),
        !s.locked(),
        cx.listener(|s, _, _, cx| {
            if !s.locked() {
                s.settings_open = false;
                s.onboarding = Default::default();
                s.onboarding_open = true;
                cx.notify();
            }
        }),
    )
    .child(icon("right", 16., FOREGROUND));
    let content = column()
        .text_size(u(13.))
        .gap(u(spacing))
        .child(section().child(s.t("settings.language")).child(lang))
        .child(toggle)
        .child(
            section()
                .child(s.t("onboarding.settings.welcome"))
                .child(replay),
        )
        .child(
            column()
                .gap(u(8.))
                .child(
                    section()
                        .child(PRODUCT)
                        .child(muted(app_version().to_string()).text_size(u(12.))),
                )
                .child(muted(s.t("settings.aboutHint")).text_size(u(12.))),
        )
        .child(updates::settings(s, cx));
    dialog(
        s.t("settings.title"),
        s.t("common.close"),
        content,
        false,
        move |_, cx| {
            let _ = weak.update(cx, |s, cx| {
                s.settings_open = false;
                cx.notify()
            });
        },
    )
    .when(with_notes, |e| {
        // Keep the summary under the pointer while notes grow downwards.
        let offset = (window.viewport_size().height / 2.
            - window.rem_size() * (if s.compact { 245. } else { 290. } / 16.))
            .max(px(0.));
        e.items_start().pt(offset)
    })
    .into_any_element()
}
