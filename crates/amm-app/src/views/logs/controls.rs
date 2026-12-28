use super::*;
use chrono::{DateTime, Local};
use logs::Severity;

fn divider() -> Div {
    div().w(px(1.)).h(u(15.)).bg(rgba(INPUT))
}

fn actions(s: &Store, cx: &Context<Store>) -> Div {
    let state = &s.app.logs;
    let copied = state.copied;
    let count = state.rows.lines.len();
    let action =
        |id: &'static str, glyph: &str, label: &str, enabled: bool, action: logs::Action| {
            button(
                id,
                Variant::Secondary,
                ButtonSize::Small,
                Some(glyph),
                s.t(label),
                enabled,
                cx.listener(move |s, _, _, cx| dispatch(s, action.clone(), cx)),
            )
            .rounded(u(7.))
            .border_color(rgba(0))
            .gap(u(6.))
            .px(u(10.))
        };
    row()
        .p(u(1.))
        .rounded(u(CONTROL_RADIUS))
        .border_1()
        .border_color(rgba(INPUT))
        .bg(rgb(CARD))
        .child(action(
            "refresh-log",
            if state.loading { "loading" } else { "refresh" },
            "common.refresh",
            !state.loading && state.game_path.is_some(),
            logs::Action::Refresh,
        ))
        .child(divider())
        .child(
            action(
                "copy-log",
                if copied { "check" } else { "copy" },
                "launch.manual.copy",
                count > 0,
                logs::Action::Copy,
            )
            .when(copied, |e| {
                e.text_color(rgb(BRAND_TEXT))
                    .tooltip(tooltip(s.t("setup.copied")))
            })
            .when(!copied && count > 0, |e| {
                e.tooltip(tooltip(
                    s.app
                        .settings
                        .locale
                        .format("logs.copyHint", &[("count", &count.to_string())]),
                ))
            }),
        )
        .child(divider())
        .child(action(
            "reveal-log",
            "folder",
            "common.showFolder",
            state
                .log()
                .and_then(|l| l.path.as_deref())
                .is_some_and(|p| !p.is_empty()),
            logs::Action::Reveal,
        ))
}

pub(super) fn header(s: &Store, cx: &Context<Store>) -> Div {
    let compact = s.app.ui.compact;
    let logs = &s.app.logs;
    let tabs = row().gap(u(22.)).children(
        [
            (LogSource::Game, "게임 로그", "logGame"),
            (LogSource::Umm, "UMM 로그", "logCube"),
        ]
        .into_iter()
        .map(|(kind, label, glyph)| {
            let selected = logs.source == kind;
            let fg = if selected { BRAND_TEXT } else { MUTED };
            row()
                .id(label)
                .h(u(if compact { 38. } else { 44. }))
                .gap(u(8.))
                .px(u(3.))
                .cursor_pointer()
                .text_color(rgb(fg))
                .text_size(u(13.))
                .font_weight(FontWeight::MEDIUM)
                .border_b_2()
                .border_color(rgba(0))
                .when_else(
                    selected,
                    |e| {
                        e.border_color(rgb(PRIMARY))
                            .font_weight(FontWeight::SEMIBOLD)
                    },
                    |e| e.hover(|st| st.text_color(rgb(FOREGROUND))),
                )
                .child(icon(glyph, 18., fg))
                .child(s.t(label))
                .on_click(
                    cx.listener(move |s, _, _, cx| dispatch(s, logs::Action::Select(kind), cx)),
                )
        }),
    );
    let source = row()
        .mt(u(if compact { 7. } else { 13. }))
        .border_b_1()
        .border_color(rgba(BORDER))
        .justify_between()
        .child(tabs)
        .when_some(logs.log(), |e, data| {
            let path = data.path.as_deref().unwrap_or_default();
            let filename = path
                .rsplit(['/', '\\'])
                .next()
                .filter(|v| !v.is_empty())
                .unwrap_or(match logs.source {
                    LogSource::Game => "Player.log",
                    LogSource::Umm => "Log.txt",
                });
            let range = s
                .app
                .settings
                .locale
                .format("logs.lines", &[("count", &logs.rows.total.to_string())]);
            e.child(
                row()
                    .id("log-file")
                    .gap(u(8.))
                    .text_size(u(12.))
                    .text_color(rgb(MUTED))
                    .child(icon("file", 15., MUTED))
                    .child(filename.to_owned())
                    .child("·")
                    .child(range)
                    .when(!path.is_empty(), |e| e.tooltip(tooltip(path.to_owned()))),
            )
        });
    column()
        .flex_shrink_0()
        .mb(u(if compact { 12. } else { 18. }))
        .child(
            row()
                .justify_between()
                .child(heading(s.t("로그"), 26.))
                .child(actions(s, cx)),
        )
        .child(source)
}

fn filters(s: &Store, cx: &Context<Store>) -> Div {
    let logs = &s.app.logs;
    let rows = &logs.rows;
    row().gap(u(4.)).children(
        [
            (None, "logs.all", None, MUTED, rows.found),
            (
                Some(Severity::Warning),
                "logs.warnings",
                Some("alert"),
                WARNING,
                rows.warnings,
            ),
            (
                Some(Severity::Error),
                "logs.errors",
                Some("logError"),
                DESTRUCTIVE,
                rows.errors,
            ),
        ]
        .into_iter()
        .map(|(severity, label, glyph, color, count)| {
            let selected = logs.filter().severity == severity;
            let fill = match severity {
                Some(Severity::Warning) => rgba(0xf6bb561c),
                Some(Severity::Error) => rgba(0xff64671c),
                None => rgba(0xffffff1a),
            };
            row()
                .id(label)
                .h(u(30.))
                .gap(u(6.))
                .px(u(10.))
                .rounded(u(7.))
                .cursor_pointer()
                .text_size(u(12.5))
                .font_weight(FontWeight::MEDIUM)
                .when_else(
                    selected,
                    |e| {
                        e.bg(fill).text_color(rgb(if severity.is_some() {
                            color
                        } else {
                            FOREGROUND
                        }))
                    },
                    |e| {
                        e.text_color(rgb(MUTED))
                            .hover(|st| st.bg(rgb(ACCENT)).text_color(rgb(FOREGROUND)))
                    },
                )
                .when_some(glyph, |e, name| e.child(icon(name, 15., color)))
                .child(s.t(label))
                .child(
                    div()
                        .text_size(u(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(count.to_string()),
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    let mut filter = s.app.logs.filter().clone();
                    filter.severity = if selected { None } else { severity };
                    view_state::change_filter(s, filter, cx);
                }))
        }),
    )
}

pub(super) fn toolbar(s: &Store, w: &Window, cx: &Context<Store>) -> Div {
    let search = search_input::field(
        "log-search",
        s.view.logs.search.clone().unwrap(),
        s.t("logs.search"),
        w,
        cx,
    )
    .h(u(32.))
    .rounded(u(8.))
    .bg(rgb(BACKGROUND))
    .px(u(10.))
    .text_size(u(12.5))
    .when_else(
        s.app.logs.filter().query.is_empty(),
        |e| {
            e.child(
                div()
                    .px(u(4.))
                    .rounded(u(4.))
                    .border_1()
                    .border_color(rgba(BORDER))
                    .text_color(rgb(MUTED))
                    .text_size(u(10.5))
                    .line_height(u(16.))
                    .child(if cfg!(target_os = "macos") {
                        "⌘F"
                    } else {
                        "Ctrl F"
                    }),
            )
        },
        |e| {
            e.child(
                icon_button(
                    "log-clear",
                    "close",
                    s.t("manager.clearSearch"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        let mut filter = s.app.logs.filter().clone();
                        filter.query.clear();
                        view_state::change_filter(s, filter, cx);
                    }),
                )
                .size(u(20.)),
            )
        },
    );
    row()
        .justify_between()
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgba(BORDER))
        .py(u(if s.app.ui.compact { 8. } else { 11. }))
        .px(u(14.))
        .child(filters(s, cx))
        .child(row().w(relative(0.38)).max_w(u(276.)).child(search))
}

pub(super) fn footer(s: &Store, cx: &Context<Store>) -> Div {
    let state = &s.app.logs;
    let page = s.view.logs.page(state);
    let wrap = !s.view.logs.no_wrap;
    let label = if state.loading {
        muted(s.t("common.loading")).into_any_element()
    } else if state.context.is_some() {
        button(
            "log-back",
            Variant::Ghost,
            ButtonSize::Small,
            Some("left"),
            s.t("logs.back"),
            true,
            cx.listener(|s, _, _, cx| dispatch(s, logs::Action::Context(None), cx)),
        )
        .text_color(rgb(BRAND_TEXT))
        .px(u(3.))
        .into_any_element()
    } else if state.filter().active() {
        div()
            .child(s.app.settings.locale.format(
                "logs.results",
                &[("count", &state.rows.lines.len().to_string())],
            ))
            .into_any_element()
    } else {
        row()
            .gap(u(7.))
            .when_some(
                state
                    .updated_ms
                    .and_then(|ms| DateTime::from_timestamp_millis(ms as i64)),
                |e, stamp| {
                    let time = stamp.with_timezone(&Local).format("%H:%M:%S").to_string();
                    e.child(icon("clock", 15., MUTED)).child(
                        s.app
                            .settings
                            .locale
                            .format("logs.updated", &[("time", &time)]),
                    )
                },
            )
            .into_any_element()
    };
    let toggle = row()
        .id("log-wrap")
        .px(u(6.))
        .h(u(28.))
        .gap(u(8.))
        .cursor_pointer()
        .rounded(u(6.))
        .hover(|st| st.bg(rgb(ACCENT)).text_color(rgb(FOREGROUND)))
        .child(s.t("logs.wrap"))
        .child(
            row()
                .w(u(24.))
                .h(u(14.))
                .px(u(2.))
                .rounded_full()
                .bg(if wrap { rgb(PRIMARY) } else { rgb(0x555555) })
                .when(wrap, |e| e.justify_end())
                .child(div().size(u(10.)).rounded_full().bg(rgb(if wrap {
                    PRIMARY_TEXT
                } else {
                    FOREGROUND
                }))),
        )
        .on_click(cx.listener(|s, _, _, cx| {
            let scroll = s.view.logs.scroll(&s.app.logs);
            scroll.scroll_to_top_of_item(scroll.top_item());
            scroll.set_offset(point(px(0.), scroll.offset().y));
            s.view.logs.no_wrap = !s.view.logs.no_wrap;
            cx.notify();
        }));
    let jump = move |scroll: &ScrollHandle| {
        let max = scroll.max_offset().height;
        (max > px(1.) || page.count > 1)
            .then_some(page.index + 1 == page.count && max + scroll.offset().y <= px(1.))
    };
    let scroll = s.view.logs.scroll(state).clone();
    let has_lines = !state.rows.lines.is_empty();
    let direction = if has_lines { jump(&scroll) } else { None };
    let viewport = scroll.bounds().size.width;
    let horizontal = scroll.offset().x;
    let controls = row()
        .gap(u(8.))
        .child(toggle)
        .when_some(direction, |e, up| {
            let (glyph, key) = if up {
                ("logTop", "logs.top")
            } else {
                ("logBottom", "logs.bottom")
            };
            e.child(divider()).child(
                button(
                    "log-jump",
                    Variant::Ghost,
                    ButtonSize::Small,
                    Some(glyph),
                    s.t(key),
                    true,
                    cx.listener(move |s, _, _, cx| view_state::jump(s, up, cx)),
                )
                .px(u(5.))
                .gap(u(5.))
                .h(u(28.)),
            )
        });
    row()
        .flex_shrink_0()
        .justify_between()
        .on_children_prepainted(move |_, window, cx| {
            // The previous sibling has just measured its new scroll range.
            if has_lines
                && (jump(&scroll) != direction
                    || scroll.bounds().size.width != viewport
                    || scroll.offset().x != horizontal)
            {
                window.defer(cx, |window, _| window.refresh());
            }
        })
        .h(u(if s.app.ui.compact { 37. } else { 41. }))
        .pl(u(16.))
        .pr(u(11.))
        .border_t_1()
        .border_color(rgba(BORDER))
        .text_color(rgb(MUTED))
        .text_size(u(12.))
        .child(label)
        .when(page.count > 1, |e| {
            let index = page.index;
            e.child(
                row()
                    .gap(u(5.))
                    .child(
                        icon_button(
                            "log-prev",
                            "left",
                            s.t("logs.prev"),
                            index > 0,
                            cx.listener(move |s, _, _, cx| {
                                view_state::change_page(s, index.saturating_sub(1), cx)
                            }),
                        )
                        .size(u(25.)),
                    )
                    .child(format!("{} / {}", index + 1, page.count))
                    .child(
                        icon_button(
                            "log-next",
                            "right",
                            s.t("logs.next"),
                            index + 1 < page.count,
                            cx.listener(move |s, _, _, cx| {
                                view_state::change_page(s, index + 1, cx)
                            }),
                        )
                        .size(u(25.)),
                    ),
            )
        })
        .child(controls)
}
