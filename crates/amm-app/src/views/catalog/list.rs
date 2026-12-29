use super::*;
use catalog::Sort;
use std::ops::Range;

/// Cards per row, and the gap between cards and rows. The grid is always three across;
/// `narrow` only changes what a card draws inside its column.
pub(super) const COLS: usize = 3;
pub(super) const GAP: f32 = 14.;

/// Every card is exactly this tall, so a row's height is known before layout and the
/// list can render only the rows on screen (with exact spacers for the rest) instead
/// of laying out every card shown so far on every scroll frame.
pub(super) fn card_height(narrow: bool) -> f32 {
    if narrow { 408. } else { 360. }
}

pub(super) fn narrow(w: &Window) -> bool {
    w.viewport_size().width <= w.rem_size() * ((SIDEBAR_WIDTH + 84. + 3. * 210.) / 16.)
}

/// One row's pitch in pixels: the fixed card height plus the row gap.
pub(super) fn pitch(w: &Window, narrow: bool) -> f32 {
    f32::from(u(card_height(narrow) + GAP).to_pixels(w.rem_size()))
}

/// The rows to render for a scroll position: the visible ones plus a margin of two
/// rows each side, so small scrolls do not re-render at the edges. Before the first
/// layout (no viewport yet) a few rows are rendered and corrected next frame.
pub(super) fn row_range(offset_y: f32, viewport_h: f32, pitch: f32, rows: usize) -> Range<usize> {
    if rows == 0 {
        return 0..0;
    }
    if pitch <= 0. || viewport_h <= 0. {
        return 0..rows.min(12);
    }
    let top = (-offset_y).max(0.);
    let first = (((top / pitch).floor() as usize).saturating_sub(2)).min(rows);
    let last = ((((top + viewport_h) / pitch).ceil() as usize)
        .saturating_add(2))
    .min(rows)
    .max(first);
    first..last
}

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
    // `sync` rebuilds the tag choices only when the list changes; collecting and
    // sorting them here would run on every frame.
    let tags = s
        .view
        .catalog
        .tags
        .as_ref()
        .map_or(&[][..], |(_, t)| t.as_slice());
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
        // Fixed height: see `card_height`. Content that does not fit is clipped;
        // the flex spacer above the buttons absorbs the slack.
        .h(u(card_height(narrow)))
        .overflow_hidden()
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
        // One row of tags fits the fixed height; more would push the buttons out.
        .when(!m.tags.is_empty(), |e| {
            e.child(tags(m).mt(u(14.)).max_h(u(26.)).overflow_hidden())
        })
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
    s: &Store,
    matches: &HashMap<&str, &InstalledMod>,
    w: &mut Window,
    cx: &mut Context<Store>,
) -> AnyElement {
    let state = &s.app.catalog;
    let items = state.items();
    // `sync` filtered and sorted once for this state; a scroll frame reuses its indices
    // instead of filtering and sorting the whole catalog again.
    let visible: Vec<&CatalogMod> = match &s.view.catalog.filtered {
        Some((epoch, _, indices)) if *epoch == state.list_epoch => indices
            .iter()
            .map(|&i| &items[i as usize])
            .collect(),
        _ => state.browser.filter().items(items),
    };
    let total = visible.len();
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
    // The toolbar and result count stay put; only the cards scroll.
    let mut fixed = column()
        .px(u(28.))
        .pt(u(24.))
        .gap(u(14.))
        .child(toolbar(s, w, cx));
    if !state.list.failed && state.list.data.is_some() {
        let f = state.browser.filter();
        fixed = fixed.child(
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
    let narrow = narrow(w);
    let content = if state.list.failed || (state.list.data.is_some() && total == 0) {
        let error = state.list.failed;
        column()
            .px(u(28.))
            .pt(u(24.))
            .pb(u(32.))
            .child(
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
        column()
            .px(u(28.))
            .pt(u(24.))
            .pb(u(32.))
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap(u(GAP))
                    .w_full()
                    .children((0..6).map(|_| {
                        div()
                            .bg(rgb(CARD))
                            .rounded(u(14.))
                            .h(u(card_height(narrow)))
                            .border_1()
                            .border_color(rgba(BORDER))
                    })),
            )
    } else {
        // Only the rows near the scroll position are built; spacers of the exact
        // remaining height keep the scrollbar and offsets honest. Laying out every
        // card shown so far on every scroll frame is what made this page lag.
        let shown = total.min(state.browser.limit());
        let rows_total = shown.div_ceil(COLS);
        let pitch_px = pitch(w, narrow);
        let range = row_range(
            f32::from(s.view.catalog.scroll.offset().y),
            f32::from(s.view.catalog.scroll.bounds().size.height),
            pitch_px,
            rows_total,
        );
        let mut rows_el = column().gap(u(GAP));
        for r in range.clone() {
            let start = (r * COLS).min(shown);
            let end = ((r + 1) * COLS).min(shown);
            rows_el = rows_el.child(
                div()
                    .grid()
                    .grid_cols(COLS as u16)
                    .gap(u(GAP))
                    .w_full()
                    .children(
                        visible[start..end]
                            .iter()
                            .map(|&m| card_view(s, m, matches.get(m.id.as_str()).copied(), narrow, cx)),
                    ),
            );
        }
        column()
            .px(u(28.))
            .pt(u(14.))
            .pb(u(32.))
            .child(div().h(px(range.start as f32 * pitch_px)))
            .child(rows_el)
            .child(div().h(px((rows_total - range.end) as f32 * pitch_px)))
    };
    let scroll = scroll_area("catalog-list")
        .track_scroll(&s.view.catalog.scroll)
        .flex_1()
        .child(content)
        .when(total > state.browser.limit(), |e| {
            e.on_scroll_wheel(cx.listener(move |_, _, w, cx| {
                cx.on_next_frame(w, move |s, _, cx| {
                    let h = &s.view.catalog.scroll;
                    if h.max_offset().height + h.offset().y <= px(400.) {
                        dispatch(s, Action::ShowMore, cx);
                    }
                });
            }))
        });
    column()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(header)
        .child(fixed)
        .child(scroll)
        .into_any_element()
}
