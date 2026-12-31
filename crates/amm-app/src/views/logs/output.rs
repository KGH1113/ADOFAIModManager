use super::*;
use logs::Severity;
use regex::Regex;
use std::sync::LazyLock;

const NORMAL: u32 = 0xd6d6d6;
const GUTTER: u32 = 0x888888;

struct Part<'a> {
    number: usize,
    text: &'a str,
    offset: usize,
}

fn message(line: &logs::Line, part: &Part<'_>) -> StyledText {
    static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\[[^\]\n]{1,64}\]|\b[0-9]+(?:\.[0-9]+)*(?:s|f[0-9]+)?\b").unwrap()
    });
    let text = part.text;
    let styled = StyledText::new(text.to_owned());
    if !line.matches.is_empty() {
        let highlight = HighlightStyle {
            color: Some(rgb(BRAND_TEXT).into()),
            background_color: Some(rgba(0x7ccf0033).into()),
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        };
        let start = part.offset;
        let end = start + text.len();
        let first = line.matches.partition_point(|m| m.end <= start);
        styled.with_highlights(
            line.matches[first..]
                .iter()
                .take_while(|m| m.start < end)
                .map(|m| {
                    (
                        m.start.max(start) - start..m.end.min(end) - start,
                        highlight,
                    )
                }),
        )
    } else if line.severity.is_none() {
        styled.with_highlights(TOKENS.find_iter(text).map(|token| {
            let color = if token.as_str().starts_with('[') {
                0x99c0ea
            } else {
                0xbeb4dc
            };
            (
                token.range(),
                HighlightStyle {
                    color: Some(rgb(color).into()),
                    ..Default::default()
                },
            )
        }))
    } else {
        styled
    }
}

pub(super) fn line_height(compact: bool) -> Rems {
    u(if compact { 24. } else { 27. })
}

fn line_button(id: &'static str, number: usize) -> Stateful<Div> {
    row()
        .id((id, number))
        .cursor_pointer()
        .font(body_font())
        .text_size(u(11.))
        .line_height(u(19.))
        .text_color(rgb(FOREGROUND))
        .whitespace_nowrap()
        .rounded(u(5.))
        .bg(rgb(ACCENT))
        .border_1()
        .border_color(rgba(BORDER))
        .px(u(7.))
        .hover(|st| st.bg(rgb(0x363636)))
}

fn line_view(
    s: &Store,
    line: &logs::Line,
    part: Part<'_>,
    expanded: bool,
    cx: &Context<Store>,
) -> Div {
    let wrap = !s.view.logs.no_wrap;
    let number = part.number;
    let header = line.number == number;
    let trace = header && line.line_count > 1;
    let filtered = header && s.app.logs.filter().active();
    let selected = s.app.logs.context == Some(line.number);
    let (color, tint, edge) = match line.severity {
        Some(Severity::Warning) => (0xf5c478, 0xf6bb5619, WARNING),
        Some(Severity::Error) => (0xff9696, 0xff64671c, DESTRUCTIVE),
        None if selected => (NORMAL, 0x7ccf001a, PRIMARY),
        None => (NORMAL, 0, GUTTER),
    };
    let mut bg = rgb(BACKGROUND).blend(rgba(tint));
    if selected {
        bg = bg.blend(rgba((edge << 8) | 0x24));
    }
    // Offset only the text when scrolling horizontally. The gutter and the action stay
    // within the viewport even on long paths and single-line exception messages.
    let scroll = s.view.logs.scroll(&s.app.logs);
    let left = if wrap { px(0.) } else { -scroll.offset().x };
    let width = u(if s.app.ui.compact && s.app.logs.rows.total < 1000 {
        46.
    } else {
        56.
    });
    let gutter = div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(left)
        .w(width)
        .bg(bg)
        .pr(u(12.))
        .border_r_1()
        .border_color(rgba(BORDER))
        .text_align(TextAlign::Right)
        .text_size(u(12.))
        .text_color(rgb(if !header {
            GUTTER
        } else if selected {
            BRAND_TEXT
        } else {
            edge
        }))
        .child(number.to_string())
        .when(selected || line.severity.is_some(), |e| {
            e.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(2.))
                    .bg(rgb(edge)),
            )
        });
    let content = div()
        .px(u(if s.app.ui.compact { 12. } else { 16. }))
        .when(!header, |e| e.pl(u(24.)).text_color(rgb(0xbababa)))
        .when_else(
            wrap,
            |e| e.flex_1().min_w_0().whitespace_normal(),
            |e| {
                e.flex_none()
                    .whitespace_nowrap()
                    .when(filtered || trace, |e| {
                        e.pr(u(if filtered && trace { 202. } else { 110. }))
                    })
            },
        )
        .child(message(line, &part));
    div()
        .flex()
        .relative()
        .flex_shrink_0()
        .min_w(relative(1.))
        .min_h(line_height(s.app.ui.compact))
        .pl(width)
        .when(wrap, |e| e.w_full())
        .text_color(rgb(color))
        .when(selected || line.severity.is_some(), |e| {
            e.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(left)
                    .w_full()
                    .bg(bg),
            )
        })
        .child(content)
        .child(gutter)
        .when(filtered || trace, |e| {
            e.child(
                row()
                    .flex_shrink_0()
                    .when(!wrap, |e| {
                        e.absolute()
                            .top_0()
                            .bottom_0()
                            .left(left)
                            .w(scroll.bounds().size.width)
                            .justify_end()
                    })
                    .child(
                        row()
                            .h_full()
                            .bg(bg)
                            .gap(u(6.))
                            .px(u(9.))
                            .when(trace, |e| {
                                let label = s.app.settings.locale.format(
                                    "logs.stack",
                                    &[("count", &(line.line_count - 1).to_string())],
                                );
                                e.child(
                                    line_button("log-trace", number)
                                        .gap(u(3.))
                                        .child(icon(
                                            if expanded { "down" } else { "right" },
                                            12.,
                                            FOREGROUND,
                                        ))
                                        .child(label)
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.view.logs.set_expanded(
                                                &s.app.logs,
                                                number,
                                                !expanded,
                                            );
                                            cx.notify();
                                        })),
                                )
                            })
                            .when(filtered, |e| {
                                e.child(
                                    line_button("log-context", number)
                                        .child(s.t("logs.context"))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            view_state::show_context(s, number, cx)
                                        })),
                                )
                            }),
                    ),
            )
        })
}

fn entry(s: &Store, line: &logs::Line, raw: &str, cx: &Context<Store>) -> Div {
    let text = &raw[line.text.clone()];
    let expanded = line.line_count > 1
        && s.view.logs.expanded(
            &s.app.logs,
            line.number,
            s.app.logs.context == Some(line.number)
                || line
                    .matches
                    .last()
                    .is_some_and(|m| text[..m.end].contains('\n')),
        );
    let mut offset = 0;
    let parts = text
        .split('\n')
        .take(if expanded { line.line_count } else { 1 });
    let mut children = parts.enumerate().map(|(i, raw)| {
        let part = Part {
            number: line.number + i,
            text: raw.trim_end_matches('\r'),
            offset,
        };
        offset += raw.len() + 1;
        line_view(s, line, part, expanded, cx)
    });
    if !expanded {
        return children.next().unwrap();
    }
    column()
        .flex_shrink_0()
        .min_w(relative(1.))
        .when_else(s.view.logs.no_wrap, |e| e.items_start(), |e| e.w_full())
        .children(children)
}

pub(super) fn render(s: &Store, data: &GameLog, cx: &Context<Store>) -> AnyElement {
    let scroll = s.view.logs.scroll(&s.app.logs);
    let height = line_height(s.app.ui.compact);
    let mono = if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "monospace"
    };
    column()
        .id("log-output")
        .min_h_0()
        .min_w_0()
        .size_full()
        .when_else(
            s.view.logs.no_wrap,
            |e| e.items_start().overflow_scroll(),
            |e| e.overflow_x_hidden().overflow_y_scroll(),
        )
        .track_scroll(scroll)
        .focusable()
        .tab_index(0)
        .on_key_down(cx.listener(move |s, event: &KeyDownEvent, w, cx| {
            let scroll = s.view.logs.scroll(&s.app.logs);
            let key = &event.keystroke;
            let mut pos = scroll.offset();
            let step = height.to_pixels(w.rem_size());
            match key.key.as_str() {
                "c" if key.modifiers.platform || key.modifiers.control => {
                    return dispatch(s, logs::Action::Copy, cx);
                }
                "up" => pos.y += step,
                "down" => pos.y -= step,
                "left" if s.view.logs.no_wrap => pos.x += step,
                "right" if s.view.logs.no_wrap => pos.x -= step,
                "pageup" => pos.y += scroll.bounds().size.height,
                "pagedown" => pos.y -= scroll.bounds().size.height,
                "home" | "end" => return view_state::jump(s, key.key == "home", cx),
                _ => return,
            }
            pos.x = pos.x.clamp(-scroll.max_offset().width, px(0.));
            scroll.set_offset(pos);
            cx.notify()
        }))
        .font_family(mono)
        .text_size(u(if s.app.ui.compact { 12. } else { 12.5 }))
        .line_height(height)
        .children(
            s.app.logs.rows.lines[s.view.logs.page(&s.app.logs).entries]
                .iter()
                .map(|line| entry(s, line, &data.text, cx)),
        )
        .into_any_element()
}
