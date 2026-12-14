pub mod theme;
use gpui::{prelude::*, *};
use rust_embed::RustEmbed;
use std::{borrow::Cow, rc::Rc, time::Instant};
use theme::*;

#[derive(RustEmbed)]
#[folder = "assets/"]
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get(path).map(|file| file.data))
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|p| p.starts_with(path))
            .map(|p| p.into_owned().into())
            .collect())
    }
}
pub fn load_fonts(cx: &App) -> anyhow::Result<()> {
    cx.text_system().add_fonts(
        Assets::iter()
            .filter(|p| p.ends_with(".ttf"))
            .filter_map(|p| Assets::get(&p).map(|f| f.data))
            .collect(),
    )
}
pub fn row() -> Div {
    div().flex().items_center()
}
pub fn column() -> Div {
    div().flex().flex_col()
}
pub fn icon(name: &str, size: f32, color: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(u(size))
        .flex_shrink_0()
        .text_color(rgb(color))
}
pub fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(u(13.))
        .line_height(u(21.))
        .text_color(rgb(MUTED))
        .child(text.into())
}
pub fn heading(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(u(size))
        .line_height(u(size * 1.28))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}
pub fn card() -> Div {
    column()
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgba(BORDER))
        .rounded(u(CARD_RADIUS))
        .px(u(24.))
        .pt(u(20.))
        .pb(u(24.))
}
pub fn scroll_area(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id).min_h_0().size_full().overflow_y_scroll()
}
pub fn page_header(eyebrow: &'static str, title: String, subtitle: String, compact: bool) -> Div {
    row()
        .justify_between()
        .gap(u(20.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgba(BORDER))
        .pt(u(if compact { 40. } else { 48. }))
        .px(u(if compact { 24. } else { 28. }))
        .pb(u(if compact { 16. } else { 24. }))
        .child(
            column()
                .min_w_0()
                .child(
                    div()
                        .text_size(u(11.))
                        .line_height(u(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(MUTED))
                        .child(eyebrow),
                )
                .child(heading(title, 26.).mt(u(6.)))
                .child(muted(subtitle).mt(u(8.)).line_height(u(19.))),
        )
}
pub fn page_body(compact: bool) -> Div {
    column()
        .px(u(if compact { 24. } else { 28. }))
        .pt(u(if compact { 16. } else { 24. }))
        .pb(u(if compact { 16. } else { 32. }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Normal,
    Small,
    Icon,
}
pub fn button(
    id: impl Into<ElementId>,
    variant: Variant,
    size: ButtonSize,
    glyph: Option<&str>,
    label: impl Into<SharedString>,
    enabled: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let small = size == ButtonSize::Small;
    let (bg, border, fg, hover) = match variant {
        Variant::Primary => (rgb(PRIMARY), rgba(0), PRIMARY_TEXT, rgb(0x8bdf0d)),
        Variant::Secondary => (rgb(CARD), rgba(INPUT), FOREGROUND, rgb(ACCENT)),
        Variant::Ghost => (rgba(0), rgba(0), MUTED, rgb(ACCENT)),
        Variant::Danger => (rgba(0xff64671a), rgba(0), DESTRUCTIVE, rgba(0xff646733)),
    };
    let label = label.into();
    row()
        .id(id)
        .justify_center()
        .gap(u(8.))
        .flex_shrink_0()
        .whitespace_nowrap()
        .h(u(if small { 32. } else { 36. }))
        .rounded(u(CONTROL_RADIUS))
        .border_1()
        .border_color(border)
        .bg(bg)
        .when(size == ButtonSize::Icon, |e| e.w(u(36.)))
        .when(size != ButtonSize::Icon, |e| {
            e.px(u(if small { 12. } else { 16. }))
        })
        .text_color(rgb(fg))
        .font_weight(if variant == Variant::Primary {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_size(u(if small { 12. } else { 13. }))
        .when_some(glyph, |e, g| e.child(icon(g, 18., fg)))
        .when(!label.is_empty(), |e| e.child(label))
        .when_else(
            enabled,
            |e| {
                e.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(|s| s.opacity(0.8))
                    .on_click(click)
            },
            |e| e.opacity(0.5),
        )
}
pub fn icon_button(
    id: impl Into<ElementId>,
    glyph: &str,
    hint: String,
    enabled: bool,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    button(
        id,
        Variant::Ghost,
        ButtonSize::Icon,
        Some(glyph),
        "",
        enabled,
        click,
    )
    .tooltip(tooltip(hint))
}
struct Hint(SharedString);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        popover()
            .max_w(u(480.))
            .px(u(10.))
            .py(u(6.))
            .font(body_font())
            .text_size(u(12.))
            .text_color(rgb(FOREGROUND))
            .child(self.0.clone())
    }
}
pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let value = text.into();
    move |_, cx| cx.new(|_| Hint(value.clone())).into()
}
pub fn popover() -> Div {
    column()
        .occlude()
        .rounded(u(12.))
        .bg(rgb(POPOVER))
        .px(u(14.))
        .py(u(12.))
        .border_1()
        .border_color(rgba(INPUT))
        .shadow_lg()
}
pub fn toast(
    id: impl Into<ElementId>,
    label: String,
    message: String,
    close: String,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    row()
        .shadow_lg()
        .bg(rgb(POPOVER))
        .rounded(u(14.))
        .border_1()
        .border_color(rgba(INPUT))
        .gap(u(14.))
        .pl(u(16.))
        .pr(u(8.))
        .py(u(10.))
        .child(
            column()
                .max_w(u(480.))
                .child(heading(label, 14.))
                .child(muted(message).text_size(u(12.))),
        )
        .child(icon_button(id, "close", close, true, click))
}

/// Mount last at the root. The caller owns visibility and Escape handling.
pub fn dialog(
    title: String,
    close: String,
    content: impl IntoElement,
    locked: bool,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let dismiss = Rc::new(dismiss);
    let outside = dismiss.clone();
    let panel = column()
        .occlude()
        .p(u(22.))
        .w(u(520.))
        .max_h(relative(0.94))
        .rounded(u(18.))
        .bg(rgb(POPOVER))
        .border_1()
        .border_color(rgba(BORDER))
        .shadow_xl()
        .gap(u(14.))
        .child(
            row()
                .justify_between()
                .child(heading(title, 20.))
                .when(!locked, |e| {
                    e.child(icon_button(
                        "dialog-close",
                        "close",
                        close,
                        true,
                        move |_, w, cx| dismiss(w, cx),
                    ))
                }),
        )
        .child(content);
    row()
        .absolute()
        .inset_0()
        .occlude()
        .justify_center()
        .bg(rgba(0x00000099))
        .when(!locked, |e| {
            e.child(
                div()
                    .id("dialog-backdrop")
                    .absolute()
                    .inset_0()
                    .on_click(move |_, window, cx| outside(window, cx)),
            )
        })
        .child(panel)
}

/// A controlled choice with a window-aware menu. State is stored under a component-local ID.
pub fn select(
    id: &'static str,
    labels: Vec<String>,
    selected: usize,
    width: f32,
    window: &mut Window,
    cx: &mut App,
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let open = window.use_keyed_state(id, cx, |_, _| false);
    let keyboard = window.use_keyed_state((id, 0_usize), cx, |_, cx| (cx.focus_handle(), selected));
    let (focus, cursor) = keyboard.read(cx).clone();
    let len = labels.len();
    let change = Rc::new(on_change);
    let choose = change.clone();
    let keys = keyboard.clone();
    let menu = open.clone();
    let toggle = open.clone();
    let active = *open.read(cx);
    let value = labels.get(selected).cloned().unwrap_or_default();
    let mut trigger = row()
        .id(id)
        .track_focus(&focus)
        .tab_stop(true)
        .w(u(width))
        .h(u(38.))
        .px(u(12.))
        .gap(u(10.))
        .justify_between()
        .bg(rgb(BACKGROUND))
        .text_size(u(13.))
        .border_1()
        .border_color(rgba(INPUT))
        .rounded(u(10.))
        .cursor_pointer()
        .child(div().min_w_0().truncate().child(value))
        .child(icon("down", 16., MUTED))
        .on_key_down(move |event, w, cx| {
            let key = event.keystroke.key.as_str();
            match key {
                "up" | "down" if active && len > 0 => {
                    let next = if key == "down" {
                        cursor + 1
                    } else {
                        cursor + len - 1
                    };
                    keys.update(cx, |state, cx| {
                        state.1 = next % len;
                        cx.notify()
                    });
                }
                "enter" | "space" | "up" | "down" => {
                    if active && cursor < len {
                        choose(cursor, w, cx);
                    } else {
                        keys.update(cx, |state, _| state.1 = selected);
                    }
                    menu.update(cx, |v, cx| {
                        *v = !active;
                        cx.notify()
                    });
                }
                "escape" if active => menu.update(cx, |v, cx| {
                    *v = false;
                    cx.notify()
                }),
                _ => return,
            }
            cx.stop_propagation();
        })
        .on_click(move |_, w, cx| {
            w.focus(&focus);
            keyboard.update(cx, |state, _| state.1 = selected);
            toggle.update(cx, |value, cx| {
                *value = !active;
                cx.notify()
            })
        });
    if active {
        let close = open.clone();
        let options = scroll_area("choices").max_h(u(228.)).h_auto().children(
            labels.into_iter().enumerate().map(|(idx, label)| {
                let change = change.clone();
                let selected = idx == selected;
                let open = open.clone();
                row()
                    .id(idx)
                    .cursor_pointer()
                    .justify_between()
                    .rounded(u(6.))
                    .px(u(8.))
                    .h(u(32.))
                    .when(cursor == idx, |e| e.bg(rgb(ACCENT)))
                    .hover(|s| s.bg(rgb(ACCENT)))
                    .child(div().min_w_0().truncate().child(label))
                    .when(selected, |e| e.child(icon("check", 16., PRIMARY)))
                    .on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        open.update(cx, |value, cx| {
                            *value = false;
                            cx.notify()
                        });
                        change(idx, w, cx);
                    })
            }),
        );
        let panel = popover()
            .p(u(5.))
            .w(u(width))
            .child(options)
            .on_mouse_down_out(move |_, _, cx| {
                close.update(cx, |v, cx| {
                    *v = false;
                    cx.notify()
                })
            });
        trigger = trigger.child(
            div()
                .absolute()
                .left_0()
                .top(u(43.))
                .child(deferred(anchored().snap_to_window().child(panel)).with_priority(2)),
        );
    }
    trigger
}

/// One line at rest, then pan the full shaped path under a clipping mask.
pub fn sliding_text(
    id: &'static str,
    text: String,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let hover = window.use_keyed_state(id, cx, |_, _| None::<Instant>);
    let start = *hover.read(cx);
    let label: SharedString = text.replace(['\r', '\n'], " ").into();
    let line = div()
        .id(id)
        .w_full()
        .h(u(18.))
        .text_color(rgb(MUTED))
        .text_size(u(12.))
        .line_height(u(18.))
        .overflow_hidden()
        .on_hover(move |over, _, cx| {
            hover.update(cx, |t, cx| {
                *t = over.then(Instant::now);
                cx.notify()
            })
        });
    line.child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let style = window.text_style();
                let shape = |text: SharedString| {
                    let run = style.to_run(text.len());
                    window.text_system().shape_line(
                        text,
                        style.font_size.to_pixels(window.rem_size()),
                        &[run],
                        None,
                    )
                };
                let mut shaped = shape(label.clone());
                let mut origin = bounds.origin;
                let remaining = shaped.width - bounds.size.width;
                if remaining > px(0.) {
                    if let Some(start) = start {
                        let progress = (start.elapsed().as_secs_f32()
                            / (f32::from(remaining) / 70.).clamp(1.2, 6.))
                        .min(1.);
                        if progress < 1. {
                            window.request_animation_frame();
                        }
                        origin.x -= remaining * progress;
                    } else {
                        let available = bounds.size.width - shape("…".into()).width;
                        let cut = shaped.index_for_x(available).unwrap_or(0);
                        shaped = shape(format!("{}…", &label[..cut]).into());
                    }
                }
                let _ = shaped.paint(origin, bounds.size.height, window, cx);
            },
        )
        .size_full(),
    )
}
