use super::*;
use amm_domain::{
    engine::InstalledMod,
    mods::badges::{Badge, Badges},
};

pub fn render(s: &mut Store, _: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    let mods = s.app.mods.installed();
    let results = &s.app.mods.badges;
    let bundle = s.app.mods.game.app_mods.len();
    let content = if mods.is_empty() {
        empty(s, bundle, cx)
    } else {
        scroll_area("mod-list")
            .flex_1()
            .px(u(28.))
            .py(u(8.))
            .children(mods.iter().enumerate().map(|(i, item)| {
                let update = results.by_path.get(&item.path);
                mod_row(s, i, item, update, cx)
            }))
            .into_any_element()
    };
    column()
        .size_full()
        .child(header(s, results, bundle, cx))
        .child(content)
        // The divider marks where the scrolled list ends, so a clipped last row
        // reads as scrolled content instead of text under the hint.
        .child(
            muted(s.t("mods.dropHint"))
                .text_size(u(12.))
                .line_height(u(18.))
                .flex_shrink_0()
                .border_t_1()
                .border_color(rgba(BORDER))
                .px(u(28.))
                .pt(u(12.))
                .pb(u(18.)),
        )
        .into_any_element()
}

fn header(s: &Store, updates: &Badges, bundle: usize, cx: &mut Context<Store>) -> Div {
    let n = s.app.mods.installed().len();
    let fetching = s.app.mods.checking.is_some();
    let mut summary = count(s, "mods.count", n);
    if let Some(available) = updates.available {
        summary.push_str(" · ");
        summary.push_str(&count(s, "mods.update.summary", available));
    }
    let subtitle = row()
        .min_w_0()
        .text_size(u(13.))
        .line_height(u(19.5))
        .text_color(rgb(MUTED))
        .child(div().whitespace_nowrap().flex_shrink_0().child(summary))
        .when(s.app.mods.catalog_failed, |e| {
            e.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(WARNING))
                    .child(format!(" · {}", s.t("mods.update.failed"))),
            )
        })
        .when(n > 0 && bundle > 0, |e| {
            let warning = count(s, "appMods.subtitle", bundle);
            e.child(" · ")
                .child(
                    div()
                        .id("bundle-count")
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(WARNING))
                        .tooltip(tooltip(warning.clone()))
                        .child(warning),
                )
                .child(" · ")
                .child(
                    div()
                        .id("move-link")
                        .flex_shrink_0()
                        .text_color(rgb(BRAND_TEXT))
                        .child(s.t("appMods.subtitleAction"))
                        .when(!s.locked(), |link| {
                            link.cursor_pointer()
                                .hover(|style| style.underline())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.dispatch(Action::Mods(mods::Action::AskMove), cx)
                                }))
                        }),
                )
        });
    let actions = row()
        .gap(u(8.))
        .child(
            button(
                "mod-check",
                Variant::Secondary,
                ButtonSize::Small,
                (!fetching).then_some("refresh"),
                "",
                !s.locked() && n > 0 && !fetching,
                cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::CheckUpdates), cx)),
            )
            .when(fetching, |e| {
                e.child(spinner("checking-updates", FOREGROUND))
            })
            .child(s.t("mods.update.check")),
        )
        .when(s.app.mods.download().is_some(), |e| {
            e.child(button(
                "cancel-update",
                Variant::Ghost,
                ButtonSize::Small,
                None,
                s.t("common.cancel"),
                !s.app.mods.cancelling,
                cx.listener(|s, _, _, cx| cancel_download(s, cx)),
            ))
        })
        .child(menu(s, cx))
        .child(button(
            "add-mod",
            Variant::Primary,
            ButtonSize::Small,
            Some("add"),
            s.t("모드 추가"),
            can_change(s),
            cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::Add), cx)),
        ));
    // Keep the count and update summary on one line even when the download action appears.
    column()
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgba(BORDER))
        .pt(u(if s.app.ui.compact { 32. } else { 48. }))
        .px(u(if s.app.ui.compact { 24. } else { 28. }))
        .pb(u(if s.app.ui.compact { 10. } else { 24. }))
        .child(
            div()
                .text_size(u(11.))
                .line_height(u(16.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(MUTED))
                .child("INSTALLED MODS"),
        )
        .child(
            row()
                .mt(u(6.))
                .justify_between()
                .child(heading(s.t("모드"), 26.).line_height(u(32.5)))
                .child(actions),
        )
        .child(subtitle.mt(u(8.)))
}

fn menu(s: &Store, cx: &mut Context<Store>) -> Stateful<Div> {
    let trigger = button(
        "mod-menu",
        Variant::Ghost,
        ButtonSize::Small,
        Some("more"),
        s.t("목록 관리"),
        true,
        cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::ToggleMenu), cx)),
    )
    .relative();
    if !s.app.mods.menu {
        return trigger;
    }
    let path = s.app.mods.game.mods_path.clone();
    let popup = popover()
        .w(u(190.))
        .p(u(5.))
        .child(
            button(
                "refresh-mods",
                Variant::Ghost,
                ButtonSize::Normal,
                Some("refresh"),
                s.t("common.refresh"),
                !s.locked(),
                cx.listener(|s, _, _, cx| {
                    cx.stop_propagation();
                    s.dispatch(Action::Mods(mods::Action::Refresh), cx)
                }),
            )
            .justify_start()
            .text_color(rgb(FOREGROUND))
            .px(u(10.)),
        )
        .child(
            button(
                "show-mods",
                Variant::Ghost,
                ButtonSize::Normal,
                Some("folder"),
                s.t("common.showFolder"),
                path.is_some(),
                cx.listener(|s, _, _, cx| {
                    cx.stop_propagation();
                    s.dispatch(Action::Mods(mods::Action::ShowFolder), cx)
                }),
            )
            .justify_start()
            .text_color(rgb(FOREGROUND))
            .px(u(10.)),
        )
        .on_mouse_down_out(
            cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::CloseMenu), cx)),
        );
    trigger.child(
        div()
            .absolute()
            .top(u(40.))
            .right_0()
            .w(u(190.))
            .child(deferred(anchored().snap_to_window().child(popup)).with_priority(2)),
    )
}

fn empty(s: &Store, bundle: usize, cx: &mut Context<Store>) -> AnyElement {
    let (glyph, title, hint, action) = if !s.app.game.loaded() && s.app.game.loading {
        ("loading", s.t("common.loading"), "", None)
    } else if !s.app.game.detected() {
        (
            "folder",
            s.t("umm.failure.game_not_found.title"),
            "error.choose_game",
            Some(button(
                "mod-choose-game",
                Variant::Secondary,
                ButtonSize::Normal,
                Some("folder"),
                s.t("onboarding.game.choose"),
                !s.locked(),
                cx.listener(|s, _, _, cx| s.choose_game(cx)),
            )),
        )
    } else if bundle > 0 {
        (
            "folderMove",
            count(s, "appMods.empty.title", bundle),
            "appMods.empty.description",
            Some(button(
                "move-empty",
                Variant::Primary,
                ButtonSize::Normal,
                Some("folderMove"),
                s.t("appMods.empty.action"),
                !s.locked(),
                cx.listener(|s, _, _, cx| s.dispatch(Action::Mods(mods::Action::AskMove), cx)),
            )),
        )
    } else {
        (
            "puzzle",
            s.t("mods.empty"),
            "mods.emptyHint",
            Some(button(
                "empty-catalog",
                Variant::Secondary,
                ButtonSize::Normal,
                None,
                s.t("모드 찾기"),
                true,
                cx.listener(|s, _, _, cx| {
                    s.dispatch(
                        amm_domain::Action::Ui(amm_domain::ui::Action::Navigate(
                            amm_domain::Page::Catalog,
                        )),
                        cx,
                    )
                }),
            )),
        )
    };
    column()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(u(12.))
        .text_center()
        .child(div().mb(u(4.)).child(icon(glyph, 32., MUTED)))
        .child(heading(title, 17.).line_height(u(25.5)))
        .when(!hint.is_empty(), |e| {
            e.child(muted(s.t(hint)).line_height(u(19.5)).max_w(u(360.)))
        })
        .children(action)
        .into_any_element()
}

fn mod_row(
    s: &Store,
    i: usize,
    item: &InstalledMod,
    update: Option<&Badge>,
    cx: &mut Context<Store>,
) -> Div {
    let enabled = can_change(s);
    let ink = if item.enabled { FOREGROUND } else { MUTED };
    let toggle = item.clone();
    let checkbox = checkbox(("toggle-mod", i), item.enabled, enabled)
        .tooltip(tooltip(
            s.app
                .settings
                .locale
                .format("mods.enable", &[("name", &item.name)]),
        ))
        .when_else(
            enabled,
            |e| {
                e.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| {
                    s.dispatch(
                        Action::Mods(mods::Action::Toggle(Box::new(toggle.clone()))),
                        cx,
                    )
                }))
            },
            |e| e.opacity(0.65),
        );
    let mut text = column()
        .flex_1()
        .min_w_0()
        .gap(u(3.))
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ink))
                .child(item.name.clone()),
        )
        .child(
            muted(format!("{} · {}", item.id, item.version))
                .text_size(u(12.))
                .line_height(u(18.))
                .truncate(),
        );
    if let Some(status) = update {
        let (label, tint) = match &status.release {
            Some(latest) => (
                s.app
                    .settings
                    .locale
                    .format(status.key, &[("version", &latest.version)]),
                PRIMARY,
            ),
            None => (s.t(status.key), MUTED),
        };
        text = text.child(
            div()
                .text_size(u(11.))
                .line_height(u(16.5))
                .text_color(rgb(tint))
                .truncate()
                .child(label),
        );
    }
    if item
        .requirements
        .iter()
        .any(|r| !matches!(r.state.as_str(), "installed" | "ok"))
    {
        let ids = item
            .requirements
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        text = text.child(
            div()
                .text_size(u(11.))
                .line_height(u(16.5))
                .text_color(rgb(WARNING))
                .child(format!("{}: {}", s.t("mods.requirements"), ids)),
        );
    }
    let remove = item.clone();
    let mut line = row()
        .gap(u(14.))
        .py(u(18.))
        .min_h(u(76.))
        .border_b_1()
        .border_color(rgba(BORDER))
        .child(checkbox)
        .child(
            row()
                .size(u(38.))
                .justify_center()
                .flex_shrink_0()
                .rounded(u(10.))
                .bg(rgb(if item.enabled { ACCENT } else { CARD }))
                .text_color(rgb(ink))
                .font_weight(FontWeight::MEDIUM)
                .text_size(u(15.))
                .child(initial(&item.name)),
        )
        .child(text);
    if let Some(latest) = update.and_then(|badge| badge.release.as_deref()) {
        let release = latest.clone();
        let local = item.clone();
        line = line.child(
            button(
                ("mod-update", i),
                Variant::Secondary,
                ButtonSize::Small,
                Some("download"),
                s.t("mods.update.download"),
                enabled,
                cx.listener(move |s, _, _, cx| {
                    s.dispatch(
                        Action::Mods(mods::Action::Update {
                            release: Box::new(release.clone()),
                            installed: Box::new(local.clone()),
                        }),
                        cx,
                    )
                }),
            )
            .tooltip(tooltip(
                s.app
                    .settings
                    .locale
                    .format("mods.update.downloadNamed", &[("name", &item.name)]),
            )),
        );
    }
    line.child(icon_button(
        ("mod-remove", i),
        "trash",
        format!("{} {}", s.t("common.remove"), item.name),
        enabled,
        cx.listener(move |s, _, _, cx| {
            s.dispatch(
                Action::Mods(mods::Action::AskRemove(Box::new(remove.clone()))),
                cx,
            )
        }),
    ))
}

pub(super) fn initial(name: &str) -> String {
    name.chars().take(1).collect::<String>().to_uppercase()
}
