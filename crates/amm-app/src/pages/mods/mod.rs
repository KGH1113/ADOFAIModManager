use crate::{
    shell::Shell,
    ui::{theme::*, *},
};
use gpui::{prelude::*, *};

#[derive(Default)]
pub struct State {}
pub fn render(s: &mut Shell, _: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let add = button(
        "add-mod",
        Variant::Primary,
        ButtonSize::Small,
        Some("add"),
        s.t("모드 추가"),
        !s.locked(),
        cx.listener(|s, _, _, cx| s.pick_archive(cx)),
    );
    let header = page_header(
        "INSTALLED MODS",
        s.t("모드"),
        s.t("mods.dropHint"),
        s.compact,
    )
    .child(add);
    let pending = s.imports.iter().enumerate().map(|(i, path)| {
        row()
            .justify_between()
            .gap(u(12.))
            .child(icon("file", 18., MUTED))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(path.to_string_lossy().into_owned()),
            )
            .child(icon_button(
                ("discard", i),
                "close",
                s.t("common.cancel"),
                true,
                cx.listener(move |s, _, _, cx| {
                    s.imports.remove(i);
                    cx.notify()
                }),
            ))
    });
    column()
        .size_full()
        .child(header)
        .child(scroll_area("pending-imports").child(page_body(s.compact).children(pending)))
        .into_any_element()
}
