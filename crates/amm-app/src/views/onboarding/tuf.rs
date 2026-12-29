use super::*;
use model::{
    intro::{Control, Difficulty, Link, Mode, Navigation, Slide, Special, rating},
    state::Focus,
};

/// What only the window needs for the slides: transition clocks and tweens.
#[derive(Default)]
pub(super) struct Motion {
    change: Option<(Slide, Difficulty, Instant)>,
    emblem: Option<Instant>,
    seen_moves: u32,
    seen_emblems: u32,
    modes: [motion::Tween; 3],
    tiers: [motion::Tween; 3],
}
/// The slide and emblem changes that `update` counted start the transition clocks.
pub(super) fn sync(s: &mut Store) {
    let slides = &ob(s).tuf;
    let (moves, emblems) = (slides.moves, slides.emblems);
    let from = slides.from.clone();
    let view = &mut s.view.onboarding.tuf;
    if view.seen_moves != moves {
        view.seen_moves = moves;
        view.change = from.map(|(slide, d)| (slide, d, Instant::now()));
    }
    if view.seen_emblems != emblems {
        view.seen_emblems = emblems;
        view.emblem = Some(Instant::now());
    }
}
fn change(s: &mut Store, control: Control, focus: Focus, cx: &mut Context<Store>) {
    s.dispatch(Action::Onboarding(Guide::Difficulty { control, focus }), cx)
}
fn t(s: &Store, k: &str) -> String {
    s.t(&format!("onboarding.tufIntro.{k}"))
}
fn link(s: &Store, key: &str, link: Link, cx: &Context<Store>) -> Stateful<Div> {
    button(
        SharedString::from(key.to_owned()),
        Variant::Secondary,
        ButtonSize::Normal,
        None,
        t(s, key),
        !s.locked(),
        cx.listener(move |s, _, _, cx| s.dispatch(Action::Onboarding(Guide::OpenLink(link)), cx)),
    )
    .child(icon("external", 18., FOREGROUND))
}
fn chevron(
    s: &Store,
    slide: Slide,
    next: bool,
    width: f32,
    w: &Window,
    cx: &Context<Store>,
) -> Stateful<Div> {
    let enabled = !s.locked() && (next || slide != Slide::Home);
    let amount =
        s.view.onboarding.hover[next as usize].amount(160., false, s.view.onboarding.reduced, w);
    let fg = if next { BRAND_TEXT } else { FOREGROUND };
    let key = if !next {
        "previousAction"
    } else if slide == Slide::Community {
        "finishAction"
    } else {
        "nextAction"
    };
    column()
        .id(if next { "slide-next" } else { "slide-back" })
        .w(u(width))
        .h(u(76.))
        .items_center()
        .justify_center()
        .gap(u(4.))
        .flex_shrink_0()
        .rounded(u(12.))
        .border_1()
        .border_color(rgba(if next { 0xb8e48044 } else { INPUT }))
        .bg(rgb(if next { 0x22291c } else { ACCENT }))
        .text_color(rgb(fg))
        .text_size(u(11.))
        .child(icon(if next { "right" } else { "left" }, 28., fg))
        .child(t(s, key))
        .when_else(
            enabled,
            |el| {
                el.cursor_pointer()
                    .relative()
                    .top(u(-2. * amount))
                    .on_hover(motion::track(next as usize, 160., cx))
                    .bg(motion::mix(
                        rgb(if next { 0x22291c } else { ACCENT }),
                        rgb(POPOVER),
                        amount,
                    ))
                    .border_color(motion::mix(
                        rgba(if next { 0xb8e48044 } else { INPUT }),
                        rgb(BRAND_TEXT),
                        amount,
                    ))
                    .active(|st| st.opacity(0.75))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let event = if next {
                            Navigation::Next
                        } else {
                            Navigation::Previous
                        };
                        s.dispatch(Action::Onboarding(Guide::Slide(event)), cx)
                    }))
            },
            |el| el.opacity(0.24),
        )
}
fn small(s: &Store, txt: String) -> Div {
    muted(txt)
        .text_size(u(if s.app.ui.compact { 12. } else { 13. }))
        .line_height(u(if s.app.ui.compact { 20. } else { 24. }))
}
fn label(s: &Store, i: usize, key: &str) -> Div {
    muted(format!("{i:02} / {}", t(s, &format!("labels.{key}"))))
        .text_size(u(if s.app.ui.compact { 10. } else { 11. }))
        .line_height(u(16.))
}
fn home(s: &Store, width: f32, height: f32, cx: &Context<Store>) -> Div {
    let left = width * if width <= 780. { 0.555 } else { 0.608 };
    let copy = column()
        .items_start()
        .justify_center()
        .flex_1()
        .min_w_0()
        .px(u(if s.app.ui.compact { 22. } else { 34. }))
        .gap(u(if s.app.ui.compact { 11. } else { 16. }))
        .child(label(s, 1, "home"))
        .child(heading(
            t(s, "home.title"),
            if s.app.ui.compact { 22. } else { 27. },
        ))
        .children(
            t(s, "home.description")
                .split("\n\n")
                .map(|p| small(s, p.to_owned())),
        )
        .child(link(s, "openWebsite", Link::Home, cx).mt(u(4.)));
    row()
        .size_full()
        .child(
            div()
                .relative()
                .w(u(left))
                .h_full()
                .overflow_hidden()
                .child(
                    img("onboarding/tuf-home.webp")
                        .absolute()
                        .left_0()
                        .top_0()
                        .h(u(height))
                        .object_fit(ObjectFit::Cover),
                ),
        )
        .child(copy)
}
fn topic(s: &Store, key: &str, i: usize) -> Div {
    row()
        .justify_between()
        .items_end()
        .gap(u(26.))
        .mb(u(if s.app.ui.compact { 12. } else { 20. }))
        .child(
            column()
                .flex_1()
                .gap(u(6.))
                .child(label(s, i, key))
                .child(heading(
                    t(s, &format!("{key}.title")),
                    if s.app.ui.compact { 22. } else { 28. },
                )),
        )
        .child(
            small(s, t(s, &format!("{key}.description"))).w(relative(if i == 2 {
                0.44
            } else {
                0.48
            })),
        )
}
fn levels(s: &Store) -> Div {
    column()
        .size_full()
        .px(u(if s.app.ui.compact { 28. } else { 35. }))
        .pt(u(if s.app.ui.compact { 16. } else { 28. }))
        .pb(u(if s.app.ui.compact { 23. } else { 28. }))
        .child(topic(s, "levels", 2))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .rounded(u(8.))
                .border_1()
                .border_color(rgba(BORDER))
                .bg(rgb(0x0d0a1d))
                .overflow_hidden()
                .child(
                    img("onboarding/tuf-levels.webp")
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                ),
        )
}
fn scores(s: &Store) -> Div {
    column()
        .size_full()
        .px(u(if s.app.ui.compact { 28. } else { 35. }))
        .pt(u(if s.app.ui.compact { 16. } else { 28. }))
        .pb(u(if s.app.ui.compact { 23. } else { 28. }))
        .child(topic(s, "scores", 4))
        .child(
            row()
                .flex_1()
                .min_h_0()
                .gap(u(if s.app.ui.compact { 32. } else { 40. }))
                .child(
                    column()
                        .flex_1()
                        .gap(u(if s.app.ui.compact { 10. } else { 18. }))
                        .children(["clear", "best", "ranked"].map(|k| {
                            column()
                                .gap(u(3.))
                                .child(heading(
                                    t(s, &format!("scores.{k}.title")),
                                    if s.app.ui.compact { 12. } else { 13. },
                                ))
                                .child(
                                    muted(t(s, &format!("scores.{k}.description")))
                                        .text_size(u(if s.app.ui.compact { 11. } else { 12. }))
                                        .line_height(u(if s.app.ui.compact { 17. } else { 20. })),
                                )
                        })),
                )
                .child(
                    column()
                        .w(relative(0.55))
                        .h_full()
                        .gap(u(6.))
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .bg(rgb(0x0d0c13))
                                .rounded(u(8.))
                                .overflow_hidden()
                                .child(
                                    img("onboarding/tuf-leaderboard.webp")
                                        .size_full()
                                        .object_fit(ObjectFit::Contain),
                                ),
                        )
                        .child(
                            muted(t(s, "scores.caption"))
                                .text_size(u(10.))
                                .line_height(u(14.))
                                .text_right(),
                        ),
                ),
        )
}
fn community(s: &Store, cx: &Context<Store>) -> Div {
    let resources = [
        (
            "discord",
            "ADOFAI Community Server",
            "adofai-community.png",
            Link::Community,
        ),
        (
            "resources",
            "TUF Resource Page",
            "tuf-icon.svg",
            Link::Resources,
        ),
    ];
    column()
        .size_full()
        .p(u(if s.app.ui.compact { 28. } else { 35. }))
        .justify_between()
        .child(
            column()
                .gap(u(9.))
                .child(label(s, 5, "community"))
                .child(heading(
                    t(s, "community.title"),
                    if s.app.ui.compact { 22. } else { 28. },
                ))
                .child(small(s, t(s, "community.description"))),
        )
        .child(div().flex().children(resources.into_iter().enumerate().map(
            |(i, (key, name, file, target))| {
                column()
                    .flex_1()
                    .items_start()
                    .gap(u(if s.app.ui.compact { 12. } else { 18. }))
                    .when(i == 1, |el| {
                        el.pl(u(36.)).border_l_1().border_color(rgba(BORDER))
                    })
                    .when(i == 0, |el| el.pr(u(24.)))
                    .child(
                        img(format!("onboarding/{file}"))
                            .size(u(if s.app.ui.compact { 60. } else { 80. }))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(heading(name, if s.app.ui.compact { 16. } else { 20. }))
                    .child(small(s, t(s, &format!("community.{key}.description"))).flex_grow())
                    .child(link(s, &format!("community.{key}.action"), target, cx))
            },
        )))
}
pub(super) fn render(s: &Store, a: Area, w: &Window, cx: &Context<Store>) -> AnyElement {
    let slides = &ob(s).tuf;
    let current = slides.intro.slide();
    let narrow = a.w <= 900.;
    let side = if narrow { 44. } else { 56. };
    let gap = if narrow { 8. } else { 12. };
    let width = a.w - 2. * (side + gap);
    let height = a.h - if s.app.ui.compact { 64. } else { 83. };
    let mut slide = current;
    let mut d = &slides.intro.difficulty;
    let motion = &s.view.onboarding.tuf;
    let (mut opacity, mut offset) = (1., 0.);
    if let Some((prev, old, at)) = &motion.change
        && !s.view.onboarding.reduced
    {
        let x = progress(*at, 360.) * 2.;
        let dir = if current as usize > *prev as usize {
            1.
        } else {
            -1.
        };
        if x < 1. {
            slide = *prev;
            d = old;
            opacity = 1. - ease(x);
            offset = -16. * dir * ease(x)
        } else {
            opacity = ease(x - 1.);
            offset = (1. - opacity) * 24. * dir
        }
        if x < 2. {
            w.request_animation_frame()
        }
    }
    let body = match slide {
        Slide::Home => home(s, width, height, cx),
        Slide::Levels => levels(s),
        Slide::Scores => scores(s),
        Slide::Community => community(s, cx),
        Slide::Difficulty => difficulty(s, d, width, height, w, cx),
    };
    let header = row()
        .justify_between()
        .items_end()
        .w(u(width))
        .child(
            column()
                .gap(u(3.))
                .child(
                    muted("The Universal Forums")
                        .text_size(u(11.))
                        .line_height(u(16.)),
                )
                .child(heading(t(s, "title"), a.title)),
        )
        .child(
            row()
                .gap(u(8.))
                .items_end()
                .child(heading(format!("{:02}", current as usize + 1), 24.))
                .child(muted("/ 05").text_size(u(12.))),
        );
    column()
        .size_full()
        .items_center()
        .justify_between()
        .child(header)
        .child(
            row()
                .w_full()
                .gap(u(gap))
                .child(chevron(s, current, false, side, w, cx))
                .child(
                    div()
                        .relative()
                        .overflow_hidden()
                        .w(u(width))
                        .h(u(height))
                        .bg(rgb(0x191919))
                        .border_1()
                        .border_color(rgba(BORDER))
                        .rounded(u(CARD_RADIUS))
                        .child(
                            div()
                                .image_cache(retain_all(("tuf-slide", slide as usize)))
                                .relative()
                                .size_full()
                                .opacity(opacity)
                                .left(u(offset))
                                .child(body),
                        ),
                )
                .child(chevron(s, current, true, side, w, cx)),
        )
        .into_any_element()
}

fn dt(s: &Store, key: &str) -> String {
    t(s, &format!("difficulty.{key}"))
}
fn emblem_path(name: &str) -> String {
    format!("onboarding/tuf-difficulties/{name}.svg")
}
fn emblem(name: &str, size: f32) -> impl IntoElement {
    img(emblem_path(name))
        .size(u(size))
        .object_fit(ObjectFit::Contain)
}
fn modes(s: &Store, d: &Difficulty, w: &Window, cx: &Context<Store>) -> Div {
    row().gap(u(8.)).children(
        [
            (Mode::Main, "main"),
            (Mode::Quantum, "quantum"),
            (Mode::Other, "other"),
        ]
        .into_iter()
        .map(|(mode, key)| {
            let on = d.mode() == mode;
            let amount = s.view.onboarding.tuf.modes[mode as usize].sample(
                on,
                160.,
                s.view.onboarding.reduced,
                w,
            );
            row()
                .id(key)
                .flex_1()
                .h(u(if s.app.ui.compact { 36. } else { 44. }))
                .justify_center()
                .gap(u(10.))
                .rounded(u(8.))
                .border_1()
                .border_color(motion::mix(rgba(INPUT), rgba(0xb8e48044), amount))
                .bg(motion::mix(rgb(BACKGROUND), rgb(0x22291c), amount))
                .when(on && ob(s).tuf.focus == Focus::Tabs, |el| {
                    el.border_color(rgb(RING))
                })
                .child(
                    heading(dt(s, key), if s.app.ui.compact { 12. } else { 14. })
                        .text_color(rgb(if on { BRAND_TEXT } else { FOREGROUND })),
                )
                .child(
                    muted(dt(s, &format!("{key}Label")))
                        .text_size(u(if s.app.ui.compact { 10. } else { 11. }))
                        .text_color(rgb(if on { BRAND_TEXT } else { MUTED })),
                )
                .when(!s.locked(), |e| {
                    e.cursor_pointer()
                        .hover(|st| st.border_color(rgb(RING)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            change(s, Control::Mode(mode), Focus::Tabs, cx)
                        }))
                })
        }),
    )
}
fn special(s: &Store, name: &str, cx: &Context<Store>) -> Div {
    use Special::*;
    column()
        .gap(u(4.))
        .child(
            muted(dt(s, "hint"))
                .text_size(u(10.))
                .text_center()
                .line_height(u(16.)),
        )
        .child(
            row()
                .gap(u(5.))
                .children([P0, Qq, Unranked, Censored, Impossible].map(|kind| {
                    let label = format!("{kind:?}");
                    let on = label == name;
                    column()
                        .id(("special", kind as usize))
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .h(u(if s.app.ui.compact { 64. } else { 74. }))
                        .gap(u(3.))
                        .border_1()
                        .border_color(rgba(if on { INPUT } else { 0 }))
                        .rounded(u(8.))
                        .when(on, |e| e.bg(rgb(ACCENT)))
                        .child(emblem(&label, if s.app.ui.compact { 32. } else { 40. }))
                        .child(
                            muted(label)
                                .text_size(u(if s.app.ui.compact { 9. } else { 10. }))
                                .line_height(u(13.)),
                        )
                        .when(!s.locked(), |e| {
                            e.cursor_pointer()
                                .hover(|st| st.bg(rgb(ACCENT)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    change(s, Control::Special(kind), Focus::Heading, cx)
                                }))
                        })
                })),
        )
}
fn tiers(s: &Store, d: &Difficulty, color: u32, w: &Window, cx: &Context<Store>) -> Div {
    row()
        .justify_center()
        .gap(u(4.))
        .children(d.tiers().iter().map(|&tier| {
            let label = format!("{tier:?}");
            let on = d.icon().starts_with(&label);
            let amount = s.view.onboarding.tuf.tiers[tier as usize].sample(
                on,
                180.,
                s.view.onboarding.reduced,
                w,
            );
            row()
                .id(("tier", tier as usize))
                .px(u(8.))
                .h(u(if s.app.ui.compact { 35. } else { 40. }))
                .gap(u(6.))
                .border_1()
                .rounded(u(7.))
                .border_color(motion::mix(rgba(0), rgba((color << 8) | 0x55), amount))
                .bg(motion::mix(rgba(0), rgba((color << 8) | 0x12), amount))
                .text_color(motion::mix(rgb(MUTED), rgb(color), amount))
                .text_size(u(11.))
                .child(heading(label.clone(), 15.))
                .child(dt(s, &format!("{label}.name")))
                .when(!s.locked(), |e| {
                    e.cursor_pointer()
                        .hover(|st| st.bg(rgb(ACCENT)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            change(s, Control::Tier(tier), Focus::Heading, cx)
                        }))
                })
        }))
}
fn range(s: &Store, d: &Difficulty, color: u32, width: f32, cx: &Context<Store>) -> Div {
    let (min, max) = d.slider().unwrap();
    let prefix = d
        .icon()
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .to_owned();
    let ratio = (rating(d) - min) as f32 / (max - min) as f32;
    let slider = tour::slider("difficulty-slider", cx, |s, f, cx| {
        if let Some((min, max)) = s.app.onboarding.tuf.intro.difficulty.slider() {
            change(
                s,
                Control::Value(min + (f * (max - min) as f32).round() as u8),
                Focus::Slider,
                cx,
            )
        }
    })
    .h(u(26.))
    .w_full()
    .child(
        div()
            .absolute()
            .top(u(9.))
            .w_full()
            .h(u(8.))
            .border_1()
            .border_color(rgb(0x888888))
            .rounded_full()
            .bg(rgb(0x404040))
            .child(
                div()
                    .h_full()
                    .w(relative(ratio))
                    .bg(rgb(color))
                    .rounded_full(),
            ),
    )
    .child(
        div()
            .absolute()
            .top(u(5.))
            .left(u(ratio * (width - 16.)))
            .size(u(16.))
            .rounded_full()
            .bg(rgb(color)),
    );
    column()
        .gap(u(if s.app.ui.compact { 1. } else { 4. }))
        .child(
            row()
                .justify_between()
                .child(muted(dt(s, "drag")).text_size(u(11.)))
                .child(heading(d.icon(), 13.).text_color(rgb(color))),
        )
        .child(slider)
        .child(
            row()
                .justify_between()
                .text_size(u(10.))
                .line_height(u(15.))
                .text_color(rgb(MUTED))
                .child(format!("{prefix}{min}"))
                .child(format!("{prefix}{max}")),
        )
}
fn difficulty(
    s: &Store,
    d: &Difficulty,
    width: f32,
    height: f32,
    w: &Window,
    cx: &Context<Store>,
) -> Div {
    let c = s.app.ui.compact;
    let pad = if c { 28. } else { 35. };
    let content = width - 2. * pad - 2.;
    let left = content * 0.534;
    let name = d.icon();
    let tier = &name[..1];
    let other = d.mode() == Mode::Other;
    let color = if other {
        0xc2c2c2
    } else {
        match tier {
            "P" => 0x77d8d6,
            "G" => 0xffb400,
            _ => 0xc4a2ff,
        }
    };
    let (kicker, title, description, foot) = match d.mode() {
        Mode::Other => (
            dt(s, "special"),
            s.t(&d.special_key().unwrap()),
            dt(s, &format!("{name}.description")),
            None,
        ),
        Mode::Main => (
            dt(s, &format!("{tier}.name")),
            d.range().unwrap(),
            dt(s, &format!("{tier}.description")),
            Some(dt(s, "scale")),
        ),
        Mode::Quantum => (
            dt(s, "estimate"),
            d.range().unwrap(),
            dt(s, "quantumDescription"),
            Some(dt(s, "quantumHint")),
        ),
    };
    let anim = s
        .view
        .onboarding
        .tuf
        .emblem
        .filter(|_| !s.view.onboarding.reduced)
        .map_or(1., |t| progress(t, 160.));
    if anim < 1. {
        w.request_animation_frame()
    }
    let size =
        (height - if c { 222. } else { 310. } + if other { 20. } else { 0. }).clamp(90., 256.);
    let badge = row()
        .flex_1()
        .min_h_0()
        .justify_center()
        .opacity(0.5 + 0.5 * anim)
        .child(emblem(&name, size * (0.95 + 0.05 * anim)));
    let workspace = column()
        .h_full()
        .w(u(left))
        .when(!other, |e| e.child(tiers(s, d, color, w, cx)))
        .child(badge)
        .child(if other {
            special(s, &name, cx)
        } else {
            range(s, d, color, left, cx)
        });
    let context = column()
        .flex_1()
        .min_w_0()
        .pt(u(if c { 16. } else { 28. }))
        .child(muted(kicker).text_size(u(11.)).text_color(rgb(color)))
        .child(heading(title, if c { 27. } else { 34. }).mt(u(8.)))
        .child(
            muted(description)
                .text_size(u(if c { 11. } else { 12. }))
                .line_height(u(if c { 18. } else { 20. }))
                .mt(u(6.)),
        )
        .when_some(foot, |e, txt| {
            e.child(
                muted(txt)
                    .text_size(u(10.))
                    .mt(u(if c { 14. } else { 22. }))
                    .pt(u(8.))
                    .border_t_1()
                    .border_color(rgba(BORDER)),
            )
        });
    column()
        .size_full()
        .px(u(pad))
        .pt(u(if c { 17. } else { 28. }))
        .pb(u(if c { 6. } else { 22. }))
        .child(
            row()
                .gap(u(20.))
                .mb(u(if c { 10. } else { 18. }))
                .child(heading(dt(s, "title"), if c { 22. } else { 28. }).flex_1())
                .child(
                    muted(dt(s, "description"))
                        .text_size(u(if c { 11. } else { 12. }))
                        .flex_1(),
                ),
        )
        .child(modes(s, d, w, cx))
        .child(
            row()
                .items_start()
                .flex_1()
                .min_h_0()
                .mt(u(if c { 8. } else { 20. }))
                .gap(u(if c { 24. } else { 56. }))
                .child(workspace)
                .child(context),
        )
}

#[cfg(test)]
mod tests {
    use super::{Control, Difficulty, Mode, Special, emblem_path, rating};
    use gpui::AssetSource;
    fn assert_emblem(d: &Difficulty) {
        let file = emblem_path(&d.icon());
        assert!(crate::ui::Assets.load(&file).unwrap().is_some(), "{file}");
    }
    #[test]
    fn all_ratings_resolve_to_bundled_icons_and_match_the_slider() {
        let mut d = Difficulty::default();
        for mode in [Mode::Main, Mode::Quantum] {
            d.change(Control::Mode(mode), false);
            let (min, max) = d.slider().unwrap();
            for &tier in d.tiers() {
                d.change(Control::Tier(tier), false);
                for value in min..=max {
                    d.change(Control::Value(value), false);
                    assert_eq!(rating(&d), value);
                    assert_emblem(&d);
                    assert!(d.range().is_some());
                }
                d.change(Control::Value(min), true);
                assert_eq!(rating(&d), max);
            }
        }
        d.change(Control::Mode(Mode::Other), false);
        assert!(d.slider().is_none());
        for special in [
            Special::P0,
            Special::Qq,
            Special::Unranked,
            Special::Censored,
            Special::Impossible,
        ] {
            d.change(Control::Special(special), false);
            assert_emblem(&d);
            assert!(d.range().is_none());
        }
    }
}
