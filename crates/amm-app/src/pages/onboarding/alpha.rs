use super::*;
use model::alpha::{self, ACCESS_CODE, ASPECT, STEPS, Screen};

#[derive(Default)]
pub(super) struct Guide {
    pub active: usize,
    pub copied: bool,
    previous: Option<(usize, Instant)>,
    scroll: ScrollHandle,
    pub(super) poll: Option<Task<()>>,
}
pub(super) fn check(s: &mut Shell, cx: &mut Context<Shell>) {
    if !s.preview && !s.locked() && !s.app.game.loading {
        s.refresh(cx)
    }
}
pub(super) fn watch(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview {
        return;
    }
    check(s, cx);
    s.onboarding.alpha.poll = Some(cx.spawn(async move |this, cx| {
        loop {
            Timer::after(Duration::from_millis(
                amm_domain::installation::ALPHA_POLL_MS,
            ))
            .await;
            if this.update(cx, check).is_err() {
                break;
            }
        }
    }));
}
fn select(s: &mut Shell, i: usize, cx: &mut Context<Shell>) {
    let guide = &mut s.onboarding.alpha;
    if guide.active == i {
        return;
    }
    guide.previous = Some((guide.active, Instant::now()));
    guide.active = i;
    guide.copied = false;
    cx.spawn(async move |this, cx| {
        Timer::after(Duration::from_millis(260)).await;
        let _ = this.update(cx, |s, cx| {
            if s.onboarding.flow.step == Step::Alpha && s.onboarding.alpha.active == i {
                s.onboarding.alpha.scroll.scroll_to_item(i);
                cx.notify()
            }
        });
    })
    .detach();
    cx.notify();
}
fn spotlight(index: usize, from: usize, amount: f32, width: f32) -> Div {
    let scene = STEPS[index].screen;
    let (file, (iw, ih)) = (
        match scene {
            Screen::Properties => "steam-properties.png",
            Screen::Versions => "steam-versions.webp",
            Screen::Library => "steam-update.webp",
        },
        scene.size(),
    );
    let height = width / ASPECT as f32;
    let old = STEPS[scene.scene_step(from)].view(ASPECT);
    let view = STEPS[index].view(ASPECT);
    let mix = |x: f64, y: f64| (x + (y - x) * amount as f64) as f32;
    let x = width * mix(old.target.x, view.target.x) / 100.;
    let y = height * mix(old.target.y, view.target.y) / 100.;
    let w = width * mix(old.target.width, view.target.width) / 100.;
    let h = height * mix(old.target.height, view.target.height) / 100.;
    let iw_ratio = (ih / iw) as f32;
    let displayed = width * mix(old.scale, view.scale);
    let dim = |x, y, w, h| {
        div()
            .absolute()
            .left(u(x))
            .top(u(y))
            .w(u(w))
            .h(u(h))
            .bg(rgba(0x0808088c))
    };
    div()
        .absolute()
        .inset_0()
        .child(
            img(format!("onboarding/{file}"))
                .absolute()
                .left(u(width * mix(old.x, view.x) / 100.))
                .top(u(width * iw_ratio * mix(old.y, view.y) / 100.))
                .w(u(displayed))
                .h(u(displayed * iw_ratio)),
        )
        .child(dim(0., 0., width, y))
        .child(dim(0., y + h, width, height - y - h))
        .child(dim(0., y, x, h))
        .child(dim(x + w, y, width - x - w, h))
        .child(
            div()
                .absolute()
                .left(u(x - 2.))
                .top(u(y - 2.))
                .w(u(w + 4.))
                .h(u(h + 4.))
                .rounded(u(8.))
                .border_2()
                .border_color(rgb(PRIMARY)),
        )
}
fn code(s: &Shell, cx: &Context<Shell>) -> impl IntoElement {
    let copied = s.onboarding.alpha.copied;
    row()
        .w_full()
        .justify_between()
        .mt(u(7.))
        .px(u(10.))
        .h(u(42.))
        .rounded(u(8.))
        .border_1()
        .border_color(rgba(INPUT))
        .bg(rgb(BACKGROUND))
        .child(
            div()
                .font_family(if cfg!(windows) { "Consolas" } else { "Menlo" })
                .text_size(u(13.))
                .child(ACCESS_CODE),
        )
        .child(
            icon_button(
                "alpha-copy",
                if copied { "check" } else { "copy" },
                s.t(if copied {
                    "setup.copied"
                } else {
                    "onboarding.alpha.code.copy"
                }),
                true,
                cx.listener(|s, _, _, cx| {
                    cx.stop_propagation();
                    cx.write_to_clipboard(ClipboardItem::new_string(ACCESS_CODE.to_owned()));
                    s.onboarding.alpha.copied = true;
                    cx.notify()
                }),
            )
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                if s.onboarding.alpha.copied {
                    s.onboarding.alpha.copied = false;
                    cx.notify()
                }
            })),
        )
}
pub(super) fn render(
    s: &Shell,
    g: &Installation,
    a: Area,
    w: &Window,
    cx: &Context<Shell>,
) -> AnyElement {
    let guide = &s.onboarding.alpha;
    let c = s.compact;
    let active = guide.active;
    let ready = alpha::ready(Some(g), s.app.game.status_error.is_some());
    let (prev, fade, travel, expand) = guide.previous.filter(|_| !s.onboarding.reduced).map_or(
        (active, 1., 1., 1.),
        |(prev, time)| {
            let t = progress(time, 620.);
            if t < 1. {
                w.request_animation_frame()
            }
            (
                prev,
                ease(progress(time, 280.)),
                bezier(t, [0.22, 1., 0.36, 1.]),
                bezier(progress(time, 240.), [0.25, 0.1, 0.25, 1.]),
            )
        },
    );
    let width = a.w.min(1048.);
    let image_w =
        (width - 360. - if c { 24. } else { 32. }).min((a.h - if c { 153. } else { 203. }) * 1.6);
    let steps = column()
        .id("alpha-steps")
        .h_full()
        .w(u(360.))
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&guide.scroll)
        .gap(u(if c { 0. } else { 2. }))
        .children(STEPS.iter().enumerate().map(|(i, step)| {
            let on = i == active;
            let t = if on {
                expand
            } else if i == prev {
                1. - expand
            } else {
                0.
            };
            let text = |suffix: &str| s.t(&format!("onboarding.alpha.{}.{suffix}", step.key));
            row()
                .id(("alpha", i))
                .items_start()
                .rounded(u(10.))
                .border_1()
                .border_color(if on { rgba(BORDER) } else { rgba(0) })
                .when(on, |e| e.bg(rgb(CARD)))
                .when(!on, |e| e.hover(|st| st.bg(rgb(ACCENT))))
                .cursor_pointer()
                .flex_shrink_0()
                .px(u(11.))
                .py(u(if c { 4. } else { 9. }))
                .gap(u(12.))
                .child(
                    row()
                        .justify_center()
                        .size(u(24.))
                        .flex_shrink_0()
                        .rounded_full()
                        .border_1()
                        .border_color(rgba(INPUT))
                        .text_size(u(12.))
                        .text_color(rgb(MUTED))
                        .when(on, |e| e.bg(rgb(PRIMARY)).text_color(rgb(PRIMARY_TEXT)))
                        .child((i + 1).to_string()),
                )
                .child(
                    column()
                        .w(u(300.))
                        .min_w_0()
                        .pt(u(2.))
                        .child(
                            heading(text("title"), 14.)
                                .line_height(u(20.))
                                .text_color(rgb(if on { FOREGROUND } else { MUTED })),
                        )
                        .when(t > 0., |e| {
                            e.child(
                                column()
                                    .overflow_hidden()
                                    .opacity(t)
                                    .when(t < 1., |el| {
                                        el.max_h(u(if i == 2 { 115. } else { 65. } * t))
                                    })
                                    .child(
                                        muted(text("description"))
                                            .w_full()
                                            .mt(u(4.))
                                            .text_size(u(12.))
                                            .line_height(u(if c { 18. } else { 19. })),
                                    )
                                    .when(i == 2, |el| el.child(code(s, cx))),
                            )
                        }),
                )
                .on_click(cx.listener(move |s, _, _, cx| select(s, i, cx)))
        }));
    let image = div()
        .relative()
        .w(u(image_w))
        .h(u(image_w / 1.6))
        .rounded(u(12.))
        .overflow_hidden()
        .bg(rgb(0x101318))
        .shadow_lg()
        .when(
            fade < 1. && STEPS[prev].screen != STEPS[active].screen,
            |e| e.child(spotlight(prev, prev, 1., image_w).opacity(1. - fade)),
        )
        .child(spotlight(active, prev, travel, image_w).opacity(
            if STEPS[prev].screen == STEPS[active].screen {
                1.
            } else {
                fade
            },
        ));
    let status = if g.detected {
        row()
            .gap(u(10.))
            .flex_1()
            .child(icon(
                if ready { "ready" } else { "loading" },
                16.,
                if ready { SUCCESS } else { MUTED },
            ))
            .child(
                heading(
                    s.t(if ready {
                        "onboarding.alpha.installed"
                    } else {
                        "onboarding.alpha.waiting"
                    }),
                    13.,
                )
                .text_color(rgb(if ready { SUCCESS } else { FOREGROUND })),
            )
            .when(!ready, |e| {
                e.child(muted(s.t("onboarding.alpha.waitingHint")).text_size(u(12.)))
            })
    } else {
        row()
            .gap(u(10.))
            .flex_1()
            .child(
                muted(s.t("onboarding.game.chooseHint"))
                    .flex_1()
                    .text_size(u(12.)),
            )
            .child(button(
                "alpha-choose",
                Variant::Secondary,
                ButtonSize::Small,
                Some("folder"),
                s.t("onboarding.game.choose"),
                !s.locked(),
                cx.listener(|s, _, _, cx| s.choose_game(cx)),
            ))
            .child(icon_button(
                "alpha-refresh",
                "refresh",
                s.t("common.refresh"),
                !s.locked() && !s.app.game.loading,
                cx.listener(|s, _, _, cx| check(s, cx)),
            ))
    };
    column()
        .w(u(width))
        .h_full()
        .max_h(u(680.))
        .child(eyebrow(s.t("onboarding.alpha.eyebrow")))
        .child(heading(s.t("onboarding.alpha.title"), a.title).mt(u(8.)))
        .child(
            description(s, "onboarding.alpha.description")
                .mt(u(if c { 8. } else { 10. }))
                .max_w(u(640.)),
        )
        .child(
            row()
                .flex_1()
                .min_h_0()
                .justify_between()
                .items_start()
                .mt(u(if c { 10. } else { 22. }))
                .child(steps)
                .child(image),
        )
        .child(
            row()
                .gap(u(12.))
                .mt(u(if c { 12. } else { 20. }))
                .child(status)
                .child(advance(
                    s,
                    cx,
                    if ready {
                        "onboarding.alpha.continue"
                    } else {
                        "onboarding.alpha.skip"
                    },
                    Event::Next,
                    Variant::Primary,
                )),
        )
        .into_any_element()
}
