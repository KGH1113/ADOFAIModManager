use super::*;
use amm_domain::operations::Operations;

/// Nothing holds the engine, so a dialog may close.
fn idle(s: &Store) -> bool {
    s.app.busy().is_none() && !s.app.mods.busy()
}

pub(super) fn overlay(s: &Store, w: &mut Window, cx: &mut Context<Store>) -> Option<AnyElement> {
    if let Some(error) = &s.app.mods.error {
        let mut op = Operations::default();
        op.finish(Some(error.clone()));
        let key = op.error_key().unwrap_or("operation.failed");
        let known = if key != "operation.failed" {
            Some(key)
        } else if s.app.settings.locale.has(error) {
            Some(error.as_str())
        } else {
            None
        };
        let body = if let Some(key) = known {
            muted(s.t(key))
        } else {
            column()
                .child(heading(s.t("operation.details"), 13.))
                .child(muted(error.clone()).mt(u(8.)))
        };
        return Some(panel(
            s,
            480.,
            title(s.t("operation.failed")),
            body.mt(u(10.)),
            footer().child(close(s, "common.close", cx)),
            w,
            cx,
        ));
    }
    if let Some(p) = &s.app.mods.imports.pending {
        let info = &p.inspection;
        let description = if s.app.game.game_running() {
            "error.game_running"
        } else if info.already_installed {
            "mods.replaceHint"
        } else {
            "mods.importHint"
        };
        let meta = column()
            .p(u(16.))
            .gap(u(6.))
            .border_1()
            .border_color(rgba(BORDER))
            .rounded(u(10.))
            .child(
                heading(info.name.clone(), 15.)
                    .line_height(u(22.5))
                    .truncate(),
            )
            .child(
                muted(format!("{} · {}", info.id, info.version))
                    .text_size(u(12.))
                    .line_height(u(18.))
                    .truncate(),
            )
            .child(div().mt(u(10.)).font_family(mono()).child(sliding_text(
                "import-target",
                p.game_path.clone(),
                w,
                cx,
            )));
        let ok = button(
            "confirm-import",
            Variant::Primary,
            ButtonSize::Normal,
            None,
            s.t("common.install"),
            idle(s) && !s.app.game.game_running(),
            cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::ConfirmImport), cx)),
        );
        return Some(panel(
            s,
            480.,
            title(s.t("mods.importTitle")),
            column()
                .child(description_line(s.t(description)))
                .child(meta),
            footer().child(close(s, "common.cancel", cx)).child(ok),
            w,
            cx,
        ));
    }
    if let Some(item) = &s.app.mods.removing {
        let hint = if s.app.game.game_running() {
            s.t("error.game_running")
        } else {
            s.app
                .settings
                .locale
                .format("mods.removeHint", &[("name", &item.name)])
        };
        let item = item.clone();
        let ok = button(
            "confirm-remove",
            Variant::Danger,
            ButtonSize::Normal,
            None,
            s.t("common.remove"),
            can_change(s),
            cx.listener(move |s, _, _, cx| {
                s.dispatch(
                    Action::Mods(mods::Action::Remove(Box::new(item.clone()))),
                    cx,
                )
            }),
        );
        return Some(panel(
            s,
            480.,
            title(s.t("mods.removeTitle")),
            muted(hint).mt(u(10.)).line_height(u(22.)),
            footer().child(close(s, "common.cancel", cx)).child(ok),
            w,
            cx,
        ));
    }
    if s.app.mods.moves.details_open {
        return super::guide::render(s, w, cx);
    }
    if s.app.mods.moves.confirm_open {
        return confirm_move(s, w, cx);
    }
    None
}

fn mono() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(windows) {
        "Consolas"
    } else {
        "monospace"
    }
}

pub(super) fn title(text: String) -> Div {
    heading(text, 20.).line_height(u(28.)).pr(u(28.))
}
pub(super) fn description_line(text: String) -> Div {
    muted(text).line_height(u(22.)).mt(u(10.)).mb(u(20.))
}
pub(super) fn footer() -> Div {
    row()
        .gap(u(8.))
        .justify_end()
        .flex_shrink_0()
        .flex_wrap()
        .mt(u(24.))
}
pub(super) fn close(s: &Store, key: &'static str, cx: &mut Context<Store>) -> Stateful<Div> {
    button(
        "cancel-mod",
        Variant::Secondary,
        ButtonSize::Normal,
        None,
        s.t(key),
        idle(s),
        cx.listener(|s, _, _, cx| {
            escape(s, cx);
        }),
    )
}

/// The header and actions stay pinned. A long mod list or report scrolls independently.
pub(super) fn panel(
    s: &Store,
    width: f32,
    heading: Div,
    body: Div,
    actions: Div,
    w: &Window,
    cx: &mut Context<Store>,
) -> AnyElement {
    let available = f32::from(w.viewport_size().height) / f32::from(w.rem_size()) * 16.;
    let guide = s.app.mods.moves.details_open;
    let top = if guide {
        ((available - if s.app.ui.compact { 333. } else { 376. }) / 2.).max(25.)
    } else {
        25.
    };
    let content = column()
        .relative()
        .occlude()
        .w(u(width))
        .max_h(u(available - top - 25.))
        .bg(rgb(POPOVER))
        .border_1()
        .border_color(rgba(BORDER))
        .shadow_xl()
        .rounded(u(18.))
        .px(u(24.))
        .py(u(if guide && s.app.ui.compact { 18. } else { 24. }))
        .child(heading.flex_shrink_0())
        .child(
            div()
                .id("mod-dialog-body")
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
        .child(actions)
        .when(idle(s), |e| {
            e.child(
                icon_button(
                    "close-mod",
                    "close",
                    s.t("common.close"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        escape(s, cx);
                    }),
                )
                .absolute()
                .top(u(16.))
                .right(u(16.)),
            )
        });
    row()
        .absolute()
        .inset_0()
        .occlude()
        .justify_center()
        .bg(rgba(0x00000099))
        .when(guide, |e| e.items_start().pt(u(top)))
        .child(
            div()
                .id("mod-backdrop")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|s, _, _, cx| {
                    escape(s, cx);
                })),
        )
        .child(content)
        .into_any_element()
}

pub(super) fn label(text: String) -> Div {
    muted(text)
        .text_size(u(12.))
        .line_height(u(18.))
        .font_weight(FontWeight::SEMIBOLD)
}

pub(super) fn bundle_mods_path(app: &str) -> String {
    format!("{}/Mods", app.trim_end_matches('/'))
}

fn confirm_move(s: &Store, w: &mut Window, cx: &mut Context<Store>) -> Option<AnyElement> {
    let game = &s.app.mods.game;
    let mods = &game.app_mods;
    let list = column()
        .mt(u(4.))
        .children(mods.iter().enumerate().map(|(i, m)| {
            row()
                .py(u(10.))
                .gap(u(12.))
                .when(i > 0, |e| e.border_t_1().border_color(rgba(BORDER)))
                .child(
                    row()
                        .size(u(28.))
                        .justify_center()
                        .bg(rgb(ACCENT))
                        .rounded(u(8.))
                        .flex_shrink_0()
                        .text_size(u(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(list::initial(&m.name)),
                )
                .child(
                    row()
                        .min_w_0()
                        .flex_1()
                        .gap(u(6.))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(u(13.))
                                .child(m.name.clone()),
                        )
                        .child(muted(m.version.clone()).text_size(u(12.)).truncate()),
                )
                .child(
                    muted(s.t(if m.already_installed {
                        "appMods.confirm.exists"
                    } else {
                        "appMods.confirm.moves"
                    }))
                    .text_color(rgb(if m.already_installed { WARNING } else { MUTED }))
                    .text_size(u(12.))
                    .flex_shrink_0(),
                )
        }));
    let from = bundle_mods_path(game.path.as_deref().unwrap_or_default());
    let to = game.mods_path.as_deref().unwrap_or_default();
    let mut paths = column()
        .mt(u(16.))
        .p(u(14.))
        .gap(u(7.))
        .rounded(u(10.))
        .border_1()
        .border_color(rgba(BORDER))
        .bg(rgb(BACKGROUND))
        .child(label(s.t("appMods.confirm.folder")));
    for (key, path) in [
        ("appMods.confirm.from", from.as_str()),
        ("appMods.confirm.to", to),
    ] {
        paths = paths.child(
            row()
                .gap(u(12.))
                .child(
                    muted(s.t(key))
                        .w(u(if s.app.settings.locale.language() == "ko" {
                            36.
                        } else {
                            60.
                        }))
                        .whitespace_nowrap()
                        .text_size(u(12.))
                        .line_height(u(18.))
                        .flex_shrink_0(),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .font_family(mono())
                        .child(sliding_text(key, path.to_owned(), w, cx)),
                ),
        );
    }
    let body = column()
        .child(label(s.t("appMods.confirm.list")))
        .child(list)
        .when(mods.iter().any(|m| m.already_installed), |e| {
            e.child(
                row()
                    .mt(u(8.))
                    .gap(u(8.))
                    .child(icon("info", 15., MUTED))
                    .child(
                        muted(s.t("appMods.confirm.existsNote"))
                            .min_w_0()
                            .text_size(u(12.)),
                    ),
            )
        })
        .child(paths)
        .when(game.running, |e| {
            e.child(
                muted(s.t("appMods.closeGame"))
                    .mt(u(16.))
                    .text_color(rgb(WARNING)),
            )
        });
    let actions = footer().child(close(s, "common.cancel", cx)).child(button(
        "confirm-move",
        Variant::Primary,
        ButtonSize::Normal,
        None,
        s.t("appMods.confirm.action"),
        can_change(s),
        cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::Move), cx)),
    ));
    let heading = column()
        .child(title(count(s, "appMods.confirm.title", mods.len())))
        .child(description_line(s.t("appMods.confirm.description")));
    Some(panel(s, 560., heading, body, actions, w, cx))
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundle_mods_path_has_one_separator_after_the_app() {
        for suffix in ["", "/", "//"] {
            let app = format!("/Games/A Dance of Fire and Ice/ADanceOfFireAndIce.app{suffix}");
            assert_eq!(
                super::bundle_mods_path(&app),
                "/Games/A Dance of Fire and Ice/ADanceOfFireAndIce.app/Mods"
            );
        }
    }
}
