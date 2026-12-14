use super::*;
use crate::platform;
use amm_models::mods::{Update, updates};
use std::{collections::HashMap, path::Path};

/// Keep only the row text key and an optional actionable release. Matching a
/// whole TUF list on every frame would also run during scrolling and hovering.
#[derive(Default)]
pub(super) struct Badges {
    available: Option<usize>,
    by_path: HashMap<String, Badge>,
}

struct Badge {
    key: &'static str,
    release: Option<Box<CatalogMod>>,
}

impl Badges {
    pub(super) fn new(mods: &[InstalledMod], catalog: Option<&[CatalogMod]>, failed: bool) -> Self {
        let results = updates(mods, catalog, failed);
        let Some(rows) = results.results else {
            return Self::default();
        };
        let by_path = rows
            .into_iter()
            .map(|(path, state)| {
                let (key, release) = match state {
                    Update::Available(m) => ("mods.update.available", Some(Box::new(m.clone()))),
                    Update::Current(_) => ("mods.update.current", None),
                    Update::Unknown(_) => ("mods.update.unknown", None),
                    Update::Unlisted => ("mods.update.unlisted", None),
                };
                (path.to_owned(), Badge { key, release })
            })
            .collect();
        Self {
            available: Some(results.available),
            by_path,
        }
    }
}

pub fn render(s: &mut Shell, _: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let mods = s.mods.installed();
    let results = &s.mods.badges;
    let bundle = s.mods.game.as_ref().map_or(0, |g| g.app_mods.len());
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
        .child(
            muted(s.t("mods.dropHint"))
                .text_size(u(12.))
                .line_height(u(18.))
                .flex_shrink_0()
                .px(u(28.))
                .pt(u(12.))
                .pb(u(18.)),
        )
        .into_any_element()
}

fn header(s: &Shell, updates: &Badges, bundle: usize, cx: &mut Context<Shell>) -> Div {
    let n = s.mods.installed().len();
    let fetching = s.mods.catalog_task.is_some();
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
        .when(s.mods.catalog_failed, |e| {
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
                                .on_click(cx.listener(|s, _, _, cx| moves::open(s, cx)))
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
                cx.listener(|s, _, _, cx| actions::check_updates(s, cx)),
            )
            .when(fetching, |e| {
                e.child(spinner("checking-updates", FOREGROUND))
            })
            .child(s.t("mods.update.check")),
        )
        .when(s.mods.download().is_some(), |e| {
            e.child(button(
                "cancel-update",
                Variant::Ghost,
                ButtonSize::Small,
                None,
                s.t("common.cancel"),
                !s.mods.cancelling,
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
            cx.listener(|s, _, _, cx| {
                if !s.preview {
                    s.pick_archive(cx)
                }
            }),
        ));
    // Keep the count and update summary on one line even when the download action appears.
    column()
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgba(BORDER))
        .pt(u(if s.compact { 32. } else { 48. }))
        .px(u(if s.compact { 24. } else { 28. }))
        .pb(u(if s.compact { 10. } else { 24. }))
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

fn menu(s: &Shell, cx: &mut Context<Shell>) -> Stateful<Div> {
    let trigger = button(
        "mod-menu",
        Variant::Ghost,
        ButtonSize::Small,
        Some("more"),
        s.t("목록 관리"),
        true,
        cx.listener(|s, _, _, cx| {
            s.mods.menu = !s.mods.menu;
            cx.notify()
        }),
    )
    .relative();
    if !s.mods.menu {
        return trigger;
    }
    let path = s.mods.game.as_ref().and_then(|g| g.mods_path.clone());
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
                    s.mods.menu = false;
                    if !s.preview {
                        s.mods.list_task = None;
                        s.refresh(cx)
                    }
                    cx.notify();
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
                cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    s.mods.menu = false;
                    if !s.preview
                        && let Some(p) = path.as_deref()
                        && platform::reveal(cx, Path::new(p)).is_err()
                    {
                        s.notify_user("operation.failed", "operation.retry", cx)
                    }
                    cx.notify();
                }),
            )
            .justify_start()
            .text_color(rgb(FOREGROUND))
            .px(u(10.)),
        )
        .on_mouse_down_out(cx.listener(|s, _, _, cx| {
            s.mods.menu = false;
            cx.notify()
        }));
    trigger.child(
        div()
            .absolute()
            .top(u(40.))
            .right_0()
            .w(u(190.))
            .child(deferred(anchored().snap_to_window().child(popup)).with_priority(2)),
    )
}

fn empty(s: &Shell, bundle: usize, cx: &mut Context<Shell>) -> AnyElement {
    let (glyph, title, hint, action) = if s.status.is_null() && s.status_task.is_some() {
        ("loading", s.t("common.loading"), "", None)
    } else if s.status["detected"] != true {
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
                cx.listener(|s, _, _, cx| moves::open(s, cx)),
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
                cx.listener(|s, _, _, cx| s.navigate(Page::Catalog, cx)),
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
    s: &Shell,
    i: usize,
    item: &InstalledMod,
    update: Option<&Badge>,
    cx: &mut Context<Shell>,
) -> Div {
    let enabled = can_change(s);
    let ink = if item.enabled { FOREGROUND } else { MUTED };
    let toggle = item.clone();
    let checkbox = row()
        .id(("toggle-mod", i))
        .flex_shrink_0()
        .size(u(16.))
        .justify_center()
        .rounded(u(2.))
        .tooltip(tooltip(
            s.locale.format("mods.enable", &[("name", &item.name)]),
        ))
        .when_else(
            item.enabled,
            |e| {
                e.bg(rgb(if enabled { PRIMARY } else { MUTED })).child(icon(
                    "check",
                    15.,
                    PRIMARY_TEXT,
                ))
            },
            |e| e.bg(rgb(0x3b3b3b)).border_1().border_color(rgb(0x858585)),
        )
        .when_else(
            enabled,
            |e| {
                e.cursor_pointer().on_click(
                    cx.listener(move |s, _, _, cx| actions::change(s, &toggle, false, cx)),
                )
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
                s.locale.format(status.key, &[("version", &latest.version)]),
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
                cx.listener(move |s, _, _, cx| imports::start(s, &release, Some(&local), cx)),
            )
            .tooltip(tooltip(
                s.locale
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
            s.mods.removing = Some(remove.clone());
            cx.notify()
        }),
    ))
}

pub(super) fn initial(name: &str) -> String {
    name.chars().take(1).collect::<String>().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::State;
    use amm_models::catalog;
    use serde_json::json;

    #[test]
    fn badges_invalidate_on_catalog_failure_and_recalculate_after_an_install() {
        let mut state = State::default();
        let mut game = json!({"ok":true,"detected":true,"status":{"appPath":"fixture"},
            "mods":[{"id":"JipperResourcePack","name":"JRP","version":"1.0","installed":true,
                "enabled":false,"status":"installed","path":"mods/JRP"}]});
        state.sync_game(&game);
        assert!(state.badges.available.is_none());
        let entries =
            catalog::parse_list(json!([{"id":1,"slug":"jrp","name":"JRP","version":"2.0"}]))
                .unwrap();
        state.set_catalog(entries.clone());
        assert_eq!(state.badges.available, Some(1));
        assert_eq!(
            state.badges.by_path["mods/JRP"]
                .release
                .as_ref()
                .unwrap()
                .version,
            "2.0"
        );
        state.catalog_failed = true;
        state.rebuild_badges();
        assert!(state.badges.available.is_none());
        assert!(state.badges.by_path.is_empty());
        state.set_catalog(entries);
        game["mods"][0]["version"] = json!("2.0");
        state.sync_game(&game);
        assert_eq!(state.badges.available, Some(0));
        assert_eq!(state.badges.by_path["mods/JRP"].key, "mods.update.current");
    }
}
