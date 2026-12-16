use super::*;
use model::recommendations::ElementAction;

pub(super) fn status(s: &Shell, g: &Installation, cx: &Context<Shell>) -> Div {
    let flow = &s.onboarding.batch.flow;
    let mut line = row()
        .justify_between()
        .gap(u(8.))
        .text_size(u(12.))
        .text_color(rgb(MUTED));
    if let Some(active) = flow.active {
        line = line
            .child(s.locale.format(
                "onboarding.recommend.installingNamed",
                &[("name", active.name)],
            ))
            .child(button(
                "cancel-download",
                Variant::Ghost,
                ButtonSize::Small,
                None,
                s.t("common.cancel"),
                true,
                cx.listener(|s, _, _, cx| batch::cancel(s, cx)),
            ));
    } else if let Some(key) = if g.game_running {
        Some("onboarding.umm.quitGame")
    } else if flow.failed.is_some() {
        Some("onboarding.recommend.retryHint")
    } else {
        None
    } {
        line = line.text_color(rgb(WARNING)).child(s.t(key));
    }
    line
}
pub(super) fn element_button(s: &Shell, g: &Installation, cx: &Context<Shell>) -> Stateful<Div> {
    let flow = &s.onboarding.batch.flow;
    let (action, enabled) = flow.element_action(g, platform(s), s.locked());
    let ready = action == ElementAction::Continue;
    let glyph = if flow.active.is_some() {
        Some("loading")
    } else if ready || action == ElementAction::Unsupported {
        None
    } else {
        Some("download")
    };
    button(
        "element-continue",
        Variant::Primary,
        ButtonSize::Normal,
        glyph,
        s.t(action.key()),
        enabled,
        cx.listener(move |s, _, _, cx| {
            if ready {
                keys::seed(s, cx)
            } else {
                batch::start(s, &[Mod::Element], false, cx)
            }
        }),
    )
    .min_w(u(180.))
    .when(ready, |e| e.child(icon("right", 16., PRIMARY_TEXT)))
}
fn install(s: &Shell, g: &Installation, k: Mod, cx: &Context<Shell>) -> Stateful<Div> {
    let flow = &s.onboarding.batch.flow;
    let b = flow.buttons(g, k, s.locked());
    let done = present(g, k) && flow.failed != Some(k);
    let glyph = match flow.active {
        Some(a) if a.key == k => Some("loading"),
        Some(_) => None,
        None if done => Some("check"),
        None => Some("download"),
    };
    button(
        ("recommend-install", k as usize),
        if done {
            Variant::Secondary
        } else {
            Variant::Primary
        },
        ButtonSize::Normal,
        glyph,
        s.t(b.install_key),
        !b.install_disabled,
        cx.listener(move |s, _, _, cx| batch::start(s, &[k], false, cx)),
    )
}
fn actions(s: &Shell, g: &Installation, keys: &'static [Mod], cx: &Context<Shell>) -> Div {
    let flow = &s.onboarding.batch.flow;
    let done = flow.complete(g, keys);
    row()
        .gap(u(12.))
        .justify_end()
        .flex_shrink_0()
        .mt(u(16.))
        .child(button(
            "install-all",
            Variant::Secondary,
            ButtonSize::Normal,
            Some(if flow.batch {
                "loading"
            } else if done {
                "check"
            } else {
                "download"
            }),
            s.t(if done {
                "onboarding.recommend.allInstalled"
            } else {
                "onboarding.recommend.installAll"
            }),
            !s.locked() && g.installed && !g.game_running && !done,
            cx.listener(move |s, _, _, cx| batch::start(s, keys, true, cx)),
        ))
        .child(advance(
            s,
            cx,
            "onboarding.continue",
            Event::Next,
            Variant::Primary,
        ))
}
fn single(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    k: Mod,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let c = s.compact;
    let width = a.w.min(1120.);
    let narrow = width <= 844.;
    let gap = if narrow { 20. } else { 28. };
    let media_w = ((width - gap) * if narrow { 1.3 / 2.3 } else { 1.6 / 2.45 }).min(a.h * 16. / 9.);
    let key = match k {
        Mod::Jrp => "jrp",
        Mod::Chatter => "chatter",
        _ => "effects",
    };
    let media = if k == Mod::Effects {
        tour::comparison(s, media_w, media_w * 9. / 16., cx)
    } else {
        media::panel(media_w, media_w * 9. / 16.)
            .child(media::clip(s, key, w, cx).0)
            .into_any_element()
    };
    let b = s.onboarding.batch.flow.buttons(g, k, s.locked());
    let nav = if present(g, k) {
        Variant::Primary
    } else {
        Variant::Ghost
    };
    let sidebar = column()
        .flex_1()
        .min_w_0()
        .gap(u(if c { 14. } else { 20. }))
        .child(
            column()
                .child(heading(k.info().name, if c { 26. } else { 28. }))
                .child(
                    muted(s.t(&format!("onboarding.recommend.{key}.description")))
                        .mt(u(if c { 8. } else { 12. }))
                        .line_height(u(22.)),
                ),
        )
        .when(k == Mod::Jrp, |e| {
            e.child(muted(s.t("onboarding.recommend.jrp.note")))
        })
        .child(status(s, g, cx).min_h(u(40.)))
        .child(
            row()
                .gap(u(8.))
                .border_t_1()
                .border_color(rgba(BORDER))
                .pt(u(if c { 10. } else { 16. }))
                .child(install(s, g, k, cx).flex_1())
                .child(advance(s, cx, b.navigation_key, Event::Next, nav).flex_1()),
        );
    row()
        .w(u(width))
        .gap(u(gap))
        .child(sidebar)
        .child(media)
        .into_any_element()
}
fn info(s: &Shell, cx: &Context<Shell>) -> impl IntoElement {
    let hint = s.locale.format(
        "onboarding.recommend.setupDetails",
        &[("name", Mod::Tuf.info().name)],
    );
    let trigger = icon_button(
        "tuf-info",
        "info",
        hint,
        true,
        cx.listener(|s, _, _, cx| {
            s.onboarding.details = !s.onboarding.details;
            cx.notify()
        }),
    )
    .size(u(28.))
    .relative();
    let mut group = div().relative().size(u(28.)).child(trigger);
    if s.onboarding.details {
        let panel = popover()
            .w(u(340.))
            .p(u(16.))
            .text_size(u(13.))
            .text_color(rgb(FOREGROUND))
            .whitespace_normal()
            .font_weight(FontWeight::NORMAL)
            .child(div().w_full().child(s.t("onboarding.recommend.tuf.note")));
        group = group.child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .pt(u(35.))
                .w(u(340.))
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.onboarding.details = false;
                    cx.notify()
                }))
                .child(deferred(panel).with_priority(2)),
        );
    }
    group
}
fn tuf(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let c = s.compact;
    let width = a.w.min(1080.);
    let gap = if c { 24. } else { 28. };
    let col = (width - gap) / 2.;
    let height = a.h.min(col * 9. / 16. + if c { 224. } else { 276. });
    let busy = s.onboarding.batch.flow.active.is_some()
        || s.onboarding.batch.flow.failed.is_some()
        || g.game_running;
    let media_w =
        col.min((height - if c { 215. } else { 248. } - if busy { 32. } else { 0. }) * 16. / 9.);
    let mut options = div().flex().gap(u(gap)).flex_1().min_h_0();
    for (k, key) in [(Mod::Tuf, "tuf"), (Mod::TufLite, "tufLite")] {
        let preview = media::clip(s, key, w, cx).0;
        let t = if s.onboarding.reduced {
            1.
        } else {
            s.onboarding
                .transition
                .as_ref()
                .map_or(1., |old| ease(progress(old.at, 200.)))
        };
        options = options.child(
            column()
                .relative()
                .left(u(8. * (1. - t)))
                .opacity(t)
                .w(u(col))
                .gap(u(if c { 10. } else { 12. }))
                .child(
                    row()
                        .justify_between()
                        .child(
                            row()
                                .gap(u(6.))
                                .child(heading(k.info().name, 22.))
                                .when(k == Mod::Tuf, |e| e.child(info(s, cx))),
                        )
                        .child(install(s, g, k, cx).px(u(12.)).text_size(u(12.))),
                )
                .child(
                    row().justify_center().flex_1().min_h_0().child(
                        media::panel(media_w, media_w * 9. / 16.)
                            .rounded(u(10.))
                            .shadow_md()
                            .child(preview),
                    ),
                )
                .child(
                    muted(s.t(&format!("onboarding.recommend.{key}.description")))
                        .text_color(rgb(0xdcdcdc))
                        .text_size(u(if c { 13. } else { 14. }))
                        .line_height(u(if c { 19.5 } else { 22. }))
                        .h(u(if c { 40. } else { 46. })),
                ),
        );
    }
    column()
        .w(u(width))
        .h(u(height))
        .child(
            heading(s.t("onboarding.recommend.tuf.title"), a.title).line_height(u(a.title * 1.2)),
        )
        .child(
            muted(s.t("onboarding.recommend.tuf.subtitle"))
                .mt(u(7.))
                .mb(u(if c { 12. } else { 18. })),
        )
        .child(options)
        .child(status(s, g, cx))
        .child(actions(s, g, &Mod::TUF, cx))
        .into_any_element()
}
fn more(s: &Shell, g: &Installation, a: Area, cx: &Context<Shell>) -> AnyElement {
    let enabled = g
        .mods
        .iter()
        .any(|m| m.enabled && m.id.eq_ignore_ascii_case("element"));
    let mods = s.onboarding.flow.route().more(enabled);
    let handle = &s.onboarding.batch.scroll;
    let list = column()
        .id("more-mods-list")
        .track_scroll(handle)
        .min_h_0()
        .overflow_y_scroll()
        .gap(u(12.))
        .children(
            mods.chunks(if mods.len() == 3 { 3 } else { 2 })
                .map(|chunk| {
                    div()
                        .flex()
                        .flex_shrink_0()
                        .gap(u(12.))
                        .children(chunk.iter().map(|&k| {
                            let name = match k {
                                Mod::Countdown => "countdown",
                                Mod::Calibration => "calibration",
                                Mod::Youtube => "youtube",
                                _ => "effects",
                            };
                            card()
                                .flex_1()
                                .min_w_0()
                                .rounded(u(14.))
                                .gap(u(8.))
                                .px(u(18.))
                                .pt(u(16.))
                                .pb(u(18.))
                                .child(
                                    row()
                                        .gap(u(12.))
                                        .justify_between()
                                        .child(heading(k.info().name, 15.).flex_1().min_w_0())
                                        .child(
                                            install(s, g, k, cx)
                                                .min_w(u(92.))
                                                .h(u(34.))
                                                .text_size(u(12.)),
                                        ),
                                )
                                .child(
                                    muted(s.t(&format!("onboarding.recommend.{name}.description")))
                                        .text_color(rgb(0xd1d1d1))
                                        .line_height(u(21.5)),
                                )
                                .when(matches!(k, Mod::Calibration | Mod::Countdown), |e| {
                                    e.child(
                                        muted(s.t(if k == Mod::Countdown {
                                            "onboarding.recommend.countdown.note"
                                        } else {
                                            "onboarding.recommend.dependency"
                                        }))
                                        .text_size(u(12.))
                                        .line_height(u(19.)),
                                    )
                                })
                        }))
                }),
        );
    let hint = handle.max_offset().height + handle.offset().y > px(2.);
    column()
        .w(u(a.w.min(1080.)))
        .max_h_full()
        .child(heading(s.t("onboarding.recommend.more.title"), a.title))
        .child(
            muted(s.t("onboarding.recommend.more.subtitle"))
                .text_size(u(14.))
                .mt(u(10.))
                .mb(u(if s.compact { 12. } else { 20. })),
        )
        .child(column().min_h_0().relative().child(list).when(hint, |e| {
            e.child(
                row()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .justify_center()
                    .h(u(28.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgba(0x12121200), 0.),
                        linear_color_stop(rgb(BACKGROUND), 1.),
                    ))
                    .child(icon("down", 18., MUTED)),
            )
        }))
        .child(status(s, g, cx))
        .child(actions(s, g, mods, cx).py(u(4.)))
        .into_any_element()
}
pub(super) fn render(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    match s.onboarding.flow.step {
        Step::Tuf => tuf(s, g, a, w, cx),
        Step::More => more(s, g, a, cx),
        step => single(
            s,
            g,
            a,
            match step {
                Step::Jrp => Mod::Jrp,
                Step::Chatter => Mod::Chatter,
                _ => Mod::Effects,
            },
            w,
            cx,
        ),
    }
}
