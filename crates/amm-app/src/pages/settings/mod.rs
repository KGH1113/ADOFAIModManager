use crate::{
    PRODUCT, app_version,
    shell::Shell,
    ui::{theme::*, *},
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
    );
    let content = column()
        .gap(u(14.))
        .child(
            row()
                .border_t_1()
                .border_color(rgba(BORDER))
                .pt(u(14.))
                .justify_between()
                .child(s.t("settings.language"))
                .child(lang),
        )
        .child(
            row()
                .border_t_1()
                .border_color(rgba(BORDER))
                .pt(u(14.))
                .justify_between()
                .child(PRODUCT)
                .child(muted(app_version().to_string())),
        )
        .child(muted(s.t("settings.aboutHint")));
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
    .into_any_element()
}
