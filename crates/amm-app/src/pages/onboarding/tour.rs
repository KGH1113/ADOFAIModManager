use super::*;
use std::{cell::Cell, rc::Rc};

pub(super) const CLIPS: [&str; 5] = [
    "element/overlay",
    "element/keys",
    "",
    "element/chatter",
    "element/settings",
];
const TOPICS: [(&str, &str); 5] = [
    ("overlay", "layout"),
    ("keys", "keyboard"),
    ("effects", "eye"),
    ("input", "sliders"),
    ("settings", "settings"),
];

pub(super) struct Tour {
    pub active: usize,
    pub split: u8,
    focused: bool,
}
impl Default for Tour {
    fn default() -> Self {
        Self {
            active: 0,
            split: 50,
            focused: false,
        }
    }
}
pub(super) fn keyboard(s: &mut Shell, e: &KeyDownEvent, cx: &mut Context<Shell>) -> bool {
    if !s.onboarding.tour.focused || s.locked() {
        return false;
    }
    let split = &mut s.onboarding.tour.split;
    *split = match e.keystroke.key.as_str() {
        "left" | "down" => split.saturating_sub(1),
        "right" | "up" => split.saturating_add(1).min(100),
        "home" => 0,
        "end" => 100,
        _ => return false,
    };
    cx.notify();
    true
}
/// Use the final, scaled bounds so dragging works inside a scrolling panel.
pub(super) fn slider(
    id: &'static str,
    cx: &Context<Shell>,
    set: fn(&mut Shell, f32),
) -> Stateful<Div> {
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measure = bounds.clone();
    let set_ratio = move |s: &mut Shell, x: Pixels, cx: &mut Context<Shell>| {
        let rect = bounds.get();
        if rect.size.width > px(0.) && !s.locked() {
            set(s, ((x - rect.origin.x) / rect.size.width).clamp(0., 1.));
            cx.notify()
        }
    };
    let drag = set_ratio.clone();
    div()
        .id(id)
        .relative()
        .cursor(CursorStyle::ResizeLeftRight)
        .child(
            canvas(move |b, _, _| measure.set(b), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |s, e: &MouseDownEvent, _, cx| set_ratio(s, e.position.x, cx)),
        )
        .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
            if e.dragging() {
                drag(s, e.position.x, cx)
            }
        }))
}
fn tag(label: String) -> Div {
    heading(label, 12.)
        .absolute()
        .top(u(10.))
        .px(u(9.))
        .py(u(3.))
        .rounded(u(6.))
        .bg(rgba(0x131517de))
        .border_1()
        .border_color(rgba(0xffffff38))
}
pub(super) fn comparison(s: &Shell, width: f32, height: f32, cx: &Context<Shell>) -> AnyElement {
    let split = width * s.onboarding.tour.split as f32 / 100.;
    let layer = |before: bool| {
        let name = if before { "before" } else { "after" };
        let image = img(format!("onboarding/effects/{name}.webp"))
            .absolute()
            .top_0()
            .w(u(width))
            .h(u(height))
            .when(s.onboarding.flow.step == Step::Effects, |el| {
                el.rounded(u(12.))
            })
            .object_fit(ObjectFit::Cover);
        div()
            .absolute()
            .top_0()
            .h_full()
            .overflow_hidden()
            .when_else(
                before,
                |d| d.left_0().w(u(split)),
                |d| d.right_0().w(u(width - split)),
            )
            .child(if before {
                image.left_0()
            } else {
                image.right_0()
            })
            .child(tag(s.t(&format!("onboarding.effects.{name}"))).when_else(
                before,
                |d| d.left(u(12.)),
                |d| d.right(u(12.)),
            ))
    };
    slider("compare", cx, |s, ratio| {
        s.onboarding.tour.focused = true;
        s.onboarding.tour.split = (ratio * 100.).round() as u8
    })
    .on_mouse_down_out(cx.listener(|s, _, _, _| s.onboarding.tour.focused = false))
    .w(u(width))
    .h(u(height))
    .overflow_hidden()
    .rounded(u(if s.onboarding.flow.step == Step::Element {
        0.
    } else {
        12.
    }))
    .child(layer(true))
    .child(layer(false))
    .child(
        div()
            .absolute()
            .left(u(split - 1.))
            .top_0()
            .h_full()
            .w(u(2.))
            .bg(rgb(FOREGROUND)),
    )
    .child(
        row()
            .absolute()
            .left(u(split - 20.))
            .top(u(height / 2. - 17.))
            .w(u(40.))
            .h(u(34.))
            .rounded_full()
            .justify_center()
            .border_1()
            .border_color(rgb(FOREGROUND))
            .bg(rgba(0x26282bed))
            .child(icon("left", 15., FOREGROUND))
            .child(icon("right", 15., FOREGROUND)),
    )
    .into_any_element()
}
fn keycap(text: impl Into<SharedString>) -> Div {
    heading(text, 13.)
        .px(u(6.))
        .py(u(2.))
        .rounded(u(5.))
        .border_1()
        .border_color(rgba(INPUT))
        .bg(rgb(ACCENT))
}
pub(super) fn render(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let i = s.onboarding.tour.active;
    let compact = a.height <= 640.;
    let width = if a.height <= 720. {
        a.w.min(a.height * 1.7)
    } else {
        a.w
    } - 22.;
    let gap = (width * 0.022).clamp(15., 28.);
    let menu = if compact {
        (width * 0.36).clamp(260., 300.)
    } else {
        (width * 0.27).clamp(250., 300.)
    };
    let frame_w = width - gap - menu - 2.;
    let frame_h = (a.h - if compact { 168. } else { 228. }).max(180.);
    let media_w = frame_w.min(frame_h * 16. / 9.);
    let media_h = media_w * 9. / 16.;
    let topic = TOPICS[i].0;
    let mut frame = row()
        .bg(rgb(0x100f10))
        .flex_1()
        .min_h(u(160.))
        .justify_center();
    frame = if i == 2 {
        frame.child(comparison(s, media_w, media_h, cx))
    } else {
        let clip = media::clip(s, CLIPS[i], w, cx).0;
        frame.child(clip.relative().size_full().when(i == 3, |e| {
            e.child(tag(s.t("elementTour.input.off")).left(u(10.)))
                .child(tag(s.t("elementTour.input.on")).left(u(media_w / 2. + 10.)))
        }))
    };
    let caption = column()
        .border_t_1()
        .border_color(rgba(BORDER))
        .px(u(if s.compact { 12. } else { 17. }))
        .py(u(if s.compact { 8. } else { 12. }))
        .min_h(u(if compact {
            58.
        } else if s.compact {
            63.
        } else {
            79.
        }))
        .flex_shrink_0()
        .child(
            row()
                .gap(u(8.))
                .when(i == 1, |e| {
                    e.child(img("onboarding/element/note-icon.png").size(u(20.)))
                })
                .child(heading(s.t(&format!("elementTour.{topic}.term")), 13.))
                .when(i == 4, |e| {
                    e.child(keycap(s.t("onboarding.element.leftCtrl")))
                        .child(muted("+"))
                        .child(keycap("F9"))
                }),
        )
        .child(
            muted(s.t(&format!("elementTour.{topic}.explain")))
                .mt(u(3.))
                .text_size(u(if compact { 12. } else { 13. }))
                .line_height(u(if compact { 18. } else { 19.5 })),
        );
    let choices = column()
        .w(u(menu))
        .gap(u(2.))
        .children(TOPICS.iter().enumerate().map(|(idx, (key, glyph))| {
            let active = i == idx;
            row()
                .id(("topic", idx))
                .px(u(if compact { 8. } else { 10. }))
                .py(u(if compact { 5. } else { 8. }))
                .gap(u(9.))
                .rounded(u(9.))
                .border_1()
                .border_color(if active { rgba(0xb8e48044) } else { rgba(0) })
                .cursor_pointer()
                .when_else(
                    active,
                    |e| e.bg(rgb(0x22291c)),
                    |e| e.hover(|st| st.bg(rgb(CARD))),
                )
                .child(icon(glyph, 21., if active { BRAND_TEXT } else { MUTED }))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(u(if compact { 1. } else { 3. }))
                        .child(
                            heading(s.t(&format!("elementTour.{key}.label")), 14.)
                                .line_height(u(20.)),
                        )
                        .child(
                            muted(s.t(&format!("elementTour.{key}.hint")))
                                .text_size(u(12.))
                                .line_height(u(17.)),
                        ),
                )
                .when(active, |e| e.child(icon("right", 15., BRAND_TEXT)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.onboarding.tour.active != idx {
                        s.onboarding.tour = Tour {
                            active: idx,
                            ..Default::default()
                        };
                        cx.notify()
                    }
                }))
        }));
    let disabled = g
        .mods
        .iter()
        .any(|m| m.id.eq_ignore_ascii_case("element") && !m.enabled);
    let header = row()
        .items_start()
        .justify_between()
        .gap(u(22.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(heading("Element", a.title))
                .child(
                    muted(s.t("elementTour.lead"))
                        .mt(u(if compact { 4. } else { 7. }))
                        .text_size(u(if compact { 13. } else { 14. }))
                        .max_w(u(650.)),
                ),
        )
        .child(recommendations::element_button(s, g, cx).mt(u(3.)));
    let status = if disabled && !g.game_running && s.onboarding.batch.flow.active.is_none() {
        row().child(muted(s.t("onboarding.element.intro.disabled")).text_color(rgb(WARNING)))
    } else {
        recommendations::status(s, g, cx)
    };
    scroll_area("element-tour")
        .child(
            column()
                .mx_auto()
                .w(u(width))
                .h(u(a.h))
                .pt(u(4.))
                .pb(u(8.))
                .child(header)
                .child(
                    status
                        .min_h(u(32.))
                        .mt(u(if compact { 0. } else { 14. }))
                        .mb(u(if compact { 4. } else { 16. })),
                )
                .child(
                    row()
                        .gap(u(gap))
                        .flex_1()
                        .min_h(u(265.))
                        .child(
                            column()
                                .flex_1()
                                .h_full()
                                .min_h(u(265.))
                                .rounded(u(14.))
                                .border_1()
                                .border_color(rgba(BORDER))
                                .overflow_hidden()
                                .bg(rgb(CARD))
                                .child(frame)
                                .child(caption),
                        )
                        .child(choices),
                ),
        )
        .into_any_element()
}
