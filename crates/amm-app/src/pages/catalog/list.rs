use super::*;
use catalog::Sort;

const SORTS: [(Sort, &str); 5] = [
    (Sort::Newest, "catalog.sort.newest"),
    (Sort::Oldest, "catalog.sort.oldest"),
    (Sort::Downloads, "catalog.sort.downloads"),
    (Sort::Likes, "catalog.sort.likes"),
    (Sort::Name, "catalog.sort.name"),
];

fn toolbar(s: &Shell, items: &[CatalogMod], w: &mut Window, cx: &mut Context<Shell>) -> Div {
    let filter = s.catalog.browser.filter();
    let idx = SORTS
        .iter()
        .position(|(k, _)| *k == filter.sort)
        .unwrap_or_default();
    let weak = cx.weak_entity();
    let sort = select(
        "sort",
        SORTS.iter().map(|(_, k)| s.t(k)).collect(),
        idx,
        164.,
        w,
        cx,
        move |idx, _, cx| {
            let _ = weak.update(cx, |s, cx| {
                let mut f = s.catalog.browser.filter().clone();
                f.sort = SORTS[idx].0;
                s.catalog.browser.set_filter(f);
                s.catalog.scroll.set_offset(Point::default());
                cx.notify()
            });
        },
    )
    .into_any_element();
    let tags = catalog::tags(items);
    let ids: Vec<_> = std::iter::once(None)
        .chain(tags.iter().map(|t| Some(t.id)))
        .collect();
    let idx = ids
        .iter()
        .position(|id| *id == filter.tag)
        .unwrap_or_default();
    let weak = cx.weak_entity();
    let tag = select(
        "tags",
        std::iter::once(s.t("catalog.tags.all"))
            .chain(tags.iter().map(|t| t.name.clone()))
            .collect(),
        idx,
        150.,
        w,
        cx,
        move |idx, _, cx| {
            let _ = weak.update(cx, |s, cx| {
                let mut f = s.catalog.browser.filter().clone();
                f.tag = ids[idx];
                s.catalog.browser.set_filter(f);
                s.catalog.scroll.set_offset(Point::default());
                cx.notify()
            });
        },
    )
    .into_any_element();
    let control = |key: &str, field: AnyElement| {
        column()
            .flex_shrink_0()
            .gap(u(6.))
            .child(muted(s.t(key)).text_size(u(11.)).line_height(u(16.)))
            .child(field)
    };
    row()
        .items_end()
        .gap(u(12.))
        .child(search::render(s, w, cx))
        .child(control("catalog.sort", sort))
        .child(control("catalog.tags", tag))
}

fn meta(glyph: &str, value: String, fg: u32) -> Div {
    row()
        .gap(u(8.))
        .text_color(rgb(fg))
        .text_size(u(12.))
        .line_height(u(18.))
        .child(icon(glyph, 16., MUTED))
        .child(div().flex_1().min_w_0().truncate().child(value))
}

fn card_view(
    s: &Shell,
    m: &CatalogMod,
    installed: Option<&InstalledMod>,
    narrow: bool,
    cx: &Context<Shell>,
) -> Stateful<Div> {
    let id = m.id.clone();
    let title_id = id.clone();
    let title = div()
        .id("title")
        .when_some(
            s.catalog
                .title
                .as_ref()
                .filter(|_| s.catalog.return_id.as_ref() == Some(&m.id)),
            |e, focus| e.track_focus(focus),
        )
        .cursor_pointer()
        .text_size(u(15.))
        .line_height(u(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|style| style.text_color(rgb(BRAND_TEXT)))
        .line_clamp(2)
        .overflow_hidden()
        .max_h(u(40.))
        .child(m.name.clone())
        .tooltip(tooltip(m.name.clone()))
        .on_click(cx.listener(move |s, _, w, cx| select_mod(s, title_id.clone(), w, cx)));
    let title = column()
        .min_w_0()
        .items_start()
        .gap(u(4.))
        .child(title)
        .when(m.pinned, |e| e.child(pinned(s)));
    let likes = row()
        .flex_shrink_0()
        .gap(u(4.))
        .text_color(rgb(MUTED))
        .text_size(u(11.))
        .line_height(u(16.))
        .child(icon("heart", 16., MUTED))
        .child(m.likes.to_string());
    let art = artwork::render(s, m, 38.);
    let header = if narrow {
        column()
            .gap(u(10.))
            .child(
                row()
                    .items_start()
                    .justify_between()
                    .child(art)
                    .child(likes),
            )
            .child(title)
    } else {
        row()
            .items_start()
            .gap(u(10.))
            .min_h(u(60.))
            .child(art)
            .child(title.flex_1())
            .child(likes)
    };
    let summary = s
        .catalog
        .summaries
        .get(&m.id)
        .filter(|text| !text.is_empty())
        .cloned()
        .unwrap_or_else(|| s.t("catalog.noDescription"));
    let newer = installed
        .is_some_and(|i| mods::compare_versions(&m.version, &i.version).is_some_and(|o| o.is_gt()));
    let ver = if newer {
        version(s, "mods.update.available", &m.version)
    } else {
        format!("{}: {}", s.t("catalog.version"), fallback(&m.version))
    };
    let details = button(
        "detail",
        Variant::Secondary,
        ButtonSize::Small,
        None,
        if narrow {
            String::new()
        } else {
            s.t("operation.details")
        },
        true,
        cx.listener(move |s, _, w, cx| select_mod(s, id.clone(), w, cx)),
    )
    .px(u(9.))
    .gap(u(4.))
    .child(icon("right", 16., FOREGROUND))
    .tooltip(tooltip(s.t("operation.details")));
    column()
        .id(SharedString::from(m.id.clone()))
        .min_w_0()
        .bg(rgb(CARD))
        .rounded(u(14.))
        .border_1()
        .border_color(rgba(BORDER))
        .p(u(16.))
        .child(header)
        .child(
            muted(summary)
                .mt(u(14.))
                .text_size(u(12.))
                .line_height(u(19.))
                .h(u(57.))
                .overflow_hidden()
                .line_clamp(3),
        )
        .child(
            column()
                .mt(u(14.))
                .gap(u(5.))
                .child(meta("user", fallback(&m.author).into(), FOREGROUND))
                .child(meta(
                    if newer { "updateAvailable" } else { "package" },
                    ver,
                    if newer { BRAND_TEXT } else { MUTED },
                ))
                .child(meta("calendar", date(s, m.uploaded_at), MUTED)),
        )
        .when(!m.tags.is_empty(), |e| e.child(tags(m).mt(u(14.))))
        .child(
            muted(count(s, "catalog.downloads", m.download_count))
                .text_size(u(11.))
                .mt(u(4.)),
        )
        .when_some(m.deprecated_after.as_ref(), |e, v| {
            e.child(deprecation(s, v))
        })
        .child(div().flex_1().min_h(u(16.)))
        .child(
            row()
                .gap(u(7.))
                .child(download::button_for(s, m, installed, Some(narrow), cx))
                .child(details),
        )
}

pub(super) fn render(
    s: &Shell,
    matches: &HashMap<&str, &InstalledMod>,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let state = &s.catalog;
    let items = state.list.data.as_deref().unwrap_or_default();
    let visible = state.browser.filter().items(items);
    let total = visible.len();
    let header = page_header(
        "TUF MODS",
        s.t("모드 찾기"),
        s.t("manager.discover.subtitle"),
        s.compact,
    )
    .child(button(
        "catalog-refresh",
        Variant::Secondary,
        ButtonSize::Small,
        Some("refresh"),
        s.t("목록 새로 고침"),
        state.list.task.is_none(),
        cx.listener(|s, _, _, cx| refresh(s, cx)),
    ));
    let mut body = column()
        .px(u(28.))
        .pt(u(24.))
        .pb(u(32.))
        .gap(u(14.))
        .child(toolbar(s, items, w, cx));
    if !state.list.failed && state.list.data.is_some() {
        let f = state.browser.filter();
        body = body.child(
            row()
                .gap(u(12.))
                .child(muted(count(s, "catalog.results", total)).text_size(u(12.)))
                .when(!f.search.is_empty() || f.tag.is_some(), |e| {
                    e.child(
                        div()
                            .id("clear")
                            .text_size(u(12.))
                            .cursor_pointer()
                            .text_color(rgb(BRAND_TEXT))
                            .child(s.t("catalog.clearFilters"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.catalog.browser.clear_filters();
                                search::clear(s, cx);
                                s.catalog.scroll.set_offset(Point::default());
                                cx.notify()
                            })),
                    )
                }),
        );
    }
    let grid = div().grid().grid_cols(3).gap(u(14.)).w_full();
    let narrow =
        w.viewport_size().width <= w.rem_size() * ((SIDEBAR_WIDTH + 84. + 3. * 210.) / 16.);
    body = if state.list.failed || (state.list.data.is_some() && total == 0) {
        let error = state.list.failed;
        body.child(
            column()
                .items_center()
                .justify_center()
                .gap(u(14.))
                .h(u(210.))
                .child(icon(if error { "alert" } else { "search" }, 32., MUTED))
                .child(heading(
                    s.t(if error {
                        "catalog.loadError"
                    } else {
                        "catalog.empty"
                    }),
                    16.,
                ))
                .when(error, |e| {
                    e.child(button(
                        "retry",
                        Variant::Secondary,
                        ButtonSize::Normal,
                        None,
                        s.t("operation.retry"),
                        true,
                        cx.listener(|s, _, _, cx| refresh(s, cx)),
                    ))
                }),
        )
    } else if state.list.data.is_none() {
        body.child(grid.children((0..6).map(|_| {
            div()
                .bg(rgb(CARD))
                .rounded(u(14.))
                .h(u(300.))
                .border_1()
                .border_color(rgba(BORDER))
        })))
    } else {
        body.child(
            grid.children(
                visible
                    .into_iter()
                    .take(state.browser.limit())
                    .map(|m| card_view(s, m, matches.get(m.id.as_str()).copied(), narrow, cx)),
            ),
        )
    };
    let scroll = scroll_area("catalog-list")
        .track_scroll(&state.scroll)
        .flex_1()
        .child(body)
        .when(total > state.browser.limit(), |e| {
            e.on_scroll_wheel(cx.listener(move |_, _, w, cx| {
                cx.on_next_frame(w, move |s, _, cx| {
                    let h = &s.catalog.scroll;
                    if h.max_offset().height + h.offset().y <= px(400.) {
                        s.catalog.browser.reveal_more(total);
                        cx.notify();
                    }
                });
            }))
        });
    column()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(header)
        .child(scroll)
        .into_any_element()
}
