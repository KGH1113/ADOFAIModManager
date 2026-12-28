mod motion;
pub(crate) mod search_input;
mod sliding_text;
pub(crate) use motion::{bezier, reduce_motion};
pub use sliding_text::sliding_text;
pub mod theme;
use gpui::{prelude::*, *};
use rust_embed::RustEmbed;
use std::{borrow::Cow, rc::Rc};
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

pub(crate) fn sidebar_item(
    id: impl Into<ElementId>,
    selected: bool,
    glyph: Svg,
    label: impl IntoElement,
) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .h(u(40.))
        .gap(u(10.))
        .px(u(12.))
        .rounded(u(CONTROL_RADIUS))
        .when_else(
            selected,
            |e| {
                e.bg(rgb(PRIMARY))
                    .text_color(rgb(PRIMARY_TEXT))
                    .font_weight(FontWeight::SEMIBOLD)
            },
            |e| {
                e.text_color(rgb(MUTED))
                    .hover(|s| s.bg(rgb(ACCENT)).text_color(rgb(FOREGROUND)))
                    .font_weight(FontWeight::MEDIUM)
            },
        )
        .child(glyph)
        .child(label)
}

pub(crate) fn checkbox(id: impl Into<ElementId>, checked: bool, enabled: bool) -> Stateful<Div> {
    row()
        .id(id)
        .flex_shrink_0()
        .size(u(16.))
        .justify_center()
        .rounded(u(2.))
        .when_else(
            checked,
            |e| {
                e.bg(rgb(if enabled { PRIMARY } else { MUTED })).child(icon(
                    "check",
                    15.,
                    PRIMARY_TEXT,
                ))
            },
            |e| e.bg(rgb(0x3b3b3b)).border_1().border_color(rgb(0x858585)),
        )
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
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // GPUI sizes a tooltip as a separate root with indefinite available space.
        // Give the label a definite width so wrapping contributes to its height.
        let rem = window.rem_size();
        let limit = (u(420.).to_pixels(rem).min(window.viewport_size().width)
            - u(20.).to_pixels(rem)
            - px(2.))
        .floor()
        .max(px(1.));
        let mut run = window.text_style().to_run(self.0.len());
        run.font = body_font();
        let width = window
            .text_system()
            .shape_text(
                self.0.clone(),
                u(12.).to_pixels(rem),
                &[run],
                Some(limit),
                None,
            )
            .ok()
            .and_then(|lines| lines.iter().map(|line| line.width().ceil()).max())
            .unwrap_or(limit);
        popover()
            .px(u(10.))
            .py(u(6.))
            .font(body_font())
            .text_size(u(12.))
            .line_height(u(18.))
            .text_color(rgb(FOREGROUND))
            .overflow_hidden()
            .child(div().w(width).whitespace_normal().child(self.0.clone()))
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
    select_with_focus(
        id,
        labels,
        selected,
        SelectLayout::Standard(width),
        window,
        cx,
        on_change,
    )
    .0
}

pub(crate) enum SelectLayout {
    Standard(f32),
    Dialog,
}

/// Dialogs with their own tab order can move focus to the same catalog selector.
pub(crate) fn select_with_focus(
    id: &'static str,
    labels: Vec<String>,
    selected: usize,
    layout: SelectLayout,
    window: &mut Window,
    cx: &mut App,
    on_change: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> (Stateful<Div>, FocusHandle) {
    let open = window.use_keyed_state(id, cx, |_, _| false);
    let keyboard = window.use_keyed_state((id, 0_usize), cx, |_, cx| (cx.focus_handle(), selected));
    let (focus, cursor) = keyboard.read(cx).clone();
    let handle = focus.clone();
    let dialog = matches!(layout, SelectLayout::Dialog);
    let (width, menu_width) = match layout {
        SelectLayout::Standard(width) => (width, width),
        SelectLayout::Dialog => (180., 200.),
    };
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
        .when(dialog, |e| {
            e.flex_shrink_0()
                .h(u(40.))
                .pl(u(14.))
                .bg(rgb(CARD))
                .text_size(u(14.))
                .when(active, |e| e.border_color(rgba(0x7ccf0099)))
        })
        .child(
            div()
                .min_w_0()
                .when_else(
                    dialog,
                    |e| e.flex_1().line_height(u(16.)).whitespace_normal(),
                    |e| e.truncate(),
                )
                .child(value),
        )
        .child(icon("down", if dialog { 14. } else { 16. }, MUTED))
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
                "escape" | "tab" if active && (key == "escape" || dialog) => {
                    menu.update(cx, |v, cx| {
                        *v = false;
                        cx.notify()
                    })
                }
                _ => return,
            }
            if key != "tab" {
                cx.stop_propagation();
            }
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
                    .when(dialog, |e| {
                        e.h(u(34.))
                            .px(u(10.))
                            .rounded(u(8.))
                            .text_size(u(13.5))
                            .text_color(rgb(if selected { FOREGROUND } else { 0xe5e5e5 }))
                            .when(selected, |e| e.font_weight(FontWeight::MEDIUM))
                    })
                    .when(cursor == idx, |e| e.bg(rgb(ACCENT)))
                    .hover(|s| s.bg(rgb(ACCENT)))
                    .child(
                        div()
                            .min_w_0()
                            .when_else(
                                dialog,
                                |e| e.flex_1().line_height(u(16.)).whitespace_normal(),
                                |e| e.truncate(),
                            )
                            .child(label),
                    )
                    .when(selected, |e| {
                        e.child(icon("check", if dialog { 13. } else { 16. }, PRIMARY))
                    })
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
            .w(u(menu_width))
            .when(dialog, |e| {
                e.p(u(4.)).bg(rgb(0x1f1f1f)).border_color(rgba(0xffffff1f))
            })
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
                .left(u(width - menu_width))
                .top(u(if dialog { 45. } else { 43. }))
                .child(deferred(anchored().snap_to_window().child(panel)).with_priority(2)),
        );
    }
    (trigger, handle)
}
