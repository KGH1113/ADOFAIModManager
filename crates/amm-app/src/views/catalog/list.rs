use super::*;
use catalog::Sort;

const SORTS: [(Sort, &str); 5] = [
    (Sort::Newest, "catalog.sort.newest"),
    (Sort::Oldest, "catalog.sort.oldest"),
    (Sort::Downloads, "catalog.sort.downloads"),
    (Sort::Likes, "catalog.sort.likes"),
    (Sort::Name, "catalog.sort.name"),
];

fn toolbar(s: &Store, w: &mut Window, cx: &mut Context<Store>) -> Div {
    let filter = s.app.catalog.browser.filter();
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
            let _ = weak.update(cx, |s, cx| dispatch(s, Action::SortBy(SORTS[idx].0), cx));
        },
    )
    .into_any_element();
    let tags = &s.view.catalog.tags;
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
            let _ = weak.update(cx, |s, cx| dispatch(s, Action::FilterTag(ids[idx]), cx));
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
    s: &Store,
    m: &CatalogMod,
    installed: Option<&InstalledMod>,
    narrow: bool,
    cx: &Context<Store>,
) -> Stateful<Div> {
    let id = m.id.clone();
    let title_id = id.clone();
    let title = div()
        .id("title")
        .when_some(
            s.view
                .catalog
                .title
                .as_ref()
                .filter(|_| s.view.catalog.return_id.as_ref() == Some(&m.id)),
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
        .on_click(cx.listener(move |s, _, w, cx| open_detail(s, title_id.clone(), w, cx)));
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
        .view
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
        cx.listener(move |s, _, w, cx| open_detail(s, id.clone(), w, cx)),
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

const COLUMNS: usize = 3;

// Item zero scrolls with the cards as before. Each subsequent list item is a
// three-column grid so the tallest card (wrapped tags, warnings) sizes its row.
fn filters(s: &Store, w: &mut Window, cx: &mut Context<Store>) -> Div {
    let state = &s.app.catalog;
    let total = state.filtered().len();
    let mut body = column()
        .w_full()
        .px(u(28.))
        .pt(u(24.))
        .gap(u(14.))
        .child(toolbar(s, w, cx));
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
                                dispatch(s, Action::ClearFilters, cx);
                                search::clear(s, cx);
                            })),
                    )
                }),
        );
    }
    let grid = div().grid().grid_cols(COLUMNS as u16).gap(u(14.)).w_full();
    if state.list.failed || (state.list.data.is_some() && total == 0) {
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
                        cx.listener(|s, _, _, cx| dispatch(s, Action::Refresh, cx)),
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
        body
    }
}

fn grid_row(s: &mut Store, row: usize, w: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    if row == 0 {
        return filters(s, w, cx).into_any_element();
    }
    let state = &s.app.catalog;
    let first = (row - 1) * COLUMNS;
    let shown = state.filtered().len().min(state.browser.limit());
    let indices = &state.filtered()[first..(first + COLUMNS).min(shown)];
    let items = || indices.iter().map(|&i| &state.items()[i]);
    summarize(&mut s.view.catalog.summaries, items());
    let narrow =
        w.viewport_size().width <= w.rem_size() * ((SIDEBAR_WIDTH + 84. + 3. * 210.) / 16.);
    div()
        .grid()
        .grid_cols(COLUMNS as u16)
        .w_full()
        .gap(u(14.))
        .px(u(28.))
        .pt(u(14.))
        .when(first + COLUMNS >= shown, |e| e.pb(u(32.)))
        .children(items().map(|m| card_view(s, m, installed(s, m), narrow, cx)))
        .into_any_element()
}

/// Read measured row bounds after layout, when the list is no longer borrowed.
/// A resize can change the visible range even without a scroll event.
fn viewport(s: &mut Store, _: &mut Window, cx: &mut Context<Store>) {
    let state = &s.app.catalog;
    let Some(scroll) = &s.view.catalog.scroll else {
        return;
    };
    if !state.open || state.browser.selected_id.is_some() || state.list.failed {
        return;
    }
    let first = scroll.logical_scroll_top().item_ix.max(1);
    let bottom = scroll.viewport_bounds().bottom();
    let rows = (first..scroll.item_count())
        .take_while(|&row| {
            scroll
                .bounds_for_item(row)
                .is_some_and(|b| b.top() < bottom)
        })
        .count();
    let start = (first - 1) * COLUMNS;
    let visible = start..(start + rows * COLUMNS).min(state.filtered().len());
    let more =
        state.browser.limit() < state.filtered().len() && first + rows + 1 >= scroll.item_count();
    if visible != state.visible_cards {
        dispatch(s, Action::VisibleCards(visible), cx);
        let state = &s.app.catalog;
        s.view
            .catalog
            .summaries
            .retain(|slug, _| state.nearby().iter().any(|&i| &state.items()[i].id == slug));
    }
    if more {
        dispatch(s, Action::ShowMore, cx);
    }
}

pub(super) fn render(s: &mut Store, w: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    let state = &s.app.catalog;
    let header = page_header(
        "TUF MODS",
        s.t("모드 찾기"),
        s.t("manager.discover.subtitle"),
        s.app.ui.compact,
    )
    .child(button(
        "catalog-refresh",
        Variant::Secondary,
        ButtonSize::Small,
        Some("refresh"),
        s.t("목록 새로 고침"),
        state.list.loading.is_none(),
        cx.listener(|s, _, _, cx| dispatch(s, Action::Refresh, cx)),
    ));
    let shown = if state.list.failed {
        0
    } else {
        state.filtered().len().min(state.browser.limit())
    };
    let count = 1 + shown.div_ceil(COLUMNS);
    let scroll = s
        .view
        .catalog
        .scroll
        .get_or_insert_with(|| ListState::new(count, ListAlignment::Top, px(500.)));
    let old_count = scroll.item_count();
    if count > old_count {
        scroll.splice(old_count..old_count, count - old_count);
    } else if count < old_count {
        scroll.reset(count);
    }
    if shown > 0 {
        cx.defer_in(w, viewport);
    }
    column()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(header)
        .child(
            gpui::list(scroll.clone(), cx.processor(grid_row))
                .flex_1()
                .w_full()
                .min_h_0(),
        )
        .into_any_element()
}
