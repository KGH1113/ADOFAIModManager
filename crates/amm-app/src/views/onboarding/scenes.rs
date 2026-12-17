use super::*;

pub(super) fn welcome(s: &Shell, a: Area, cx: &Context<Shell>) -> AnyElement {
    column()
        .w(u(680.))
        .items_start()
        .child(heading(
            crate::PRODUCT,
            if s.app.ui.compact { a.title } else { 42. },
        ))
        .child(description(s, "onboarding.welcome.subtitle").max_w(u(560.)))
        .child(
            advance(
                s,
                cx,
                "onboarding.continue",
                Event::Continue,
                Variant::Primary,
            )
            .mt(u(28.)),
        )
        .into_any_element()
}

pub(super) fn experience(s: &Shell, a: Area, w: &Window, cx: &Context<Shell>) -> AnyElement {
    let c = s.app.ui.compact;
    let choices = [
        ("returning", "puzzle", Event::Returning),
        ("new", "package", Event::New),
    ];
    column()
        .w(u(800.))
        .child(heading(s.t("onboarding.experience.title"), a.title))
        .child(
            muted(s.t("onboarding.experience.subtitle"))
                .text_size(u(14.))
                .mt(u(10.)),
        )
        .child(
            div()
                .flex()
                .gap(u(16.))
                .mt(u(if c { 16. } else { 28. }))
                .children(
                    choices
                        .into_iter()
                        .enumerate()
                        .map(|(index, (name, glyph, event))| {
                            let t = s.view.onboarding.hover[index].amount(
                                150.,
                                false,
                                s.view.onboarding.reduced,
                                w,
                            );
                            let label = |key: &str| s.t(&format!("onboarding.{name}.{key}"));
                            card()
                                .id(name)
                                .flex_1()
                                .min_w_0()
                                .p(u(if c { 20. } else { 24. }))
                                .child(icon(glyph, 24., MUTED))
                                .child(heading(label("title"), 20.).mt(u(if c {
                                    12.
                                } else {
                                    24.
                                })))
                                .child(
                                    muted(label("description"))
                                        .line_height(u(22.))
                                        .mt(u(10.))
                                        .flex_grow(),
                                )
                                .child(
                                    row()
                                        .mt(u(if c { 16. } else { 24. }))
                                        .pt(u(if c { 12. } else { 16. }))
                                        .border_t_1()
                                        .border_color(rgba(BORDER))
                                        .text_color(rgb(BRAND_TEXT))
                                        .text_size(u(13.))
                                        .justify_between()
                                        .child(label("action"))
                                        .child(icon("right", 18., BRAND_TEXT)),
                                )
                                .when(!s.locked(), |e| {
                                    e.cursor_pointer()
                                        .bg(motion::mix(rgb(CARD), rgb(0x22291c), t))
                                        .border_color(motion::mix(
                                            rgba(BORDER),
                                            rgba(0x7ccf0055),
                                            t,
                                        ))
                                        .on_hover(motion::track(index, 150., cx))
                                        .on_click(
                                            cx.listener(move |s, _, _, cx| send(s, event, cx)),
                                        )
                                })
                        }),
                ),
        )
        .into_any_element()
}

pub(super) fn ready(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let outdated = install::outdated(g);
    let steam = g.installed && g.launch.as_ref().is_some_and(|l| l.required);
    let variant = if outdated {
        Variant::Secondary
    } else {
        Variant::Primary
    };
    let desc = if outdated {
        "onboarding.install.outdated"
    } else {
        "onboarding.ready.returning"
    };
    column()
        .items_start()
        .w(u(680.))
        .child(div().mb(u(24.)).child(icon("ready", 32., SUCCESS)))
        .child(heading(s.t("onboarding.ready.title"), a.title))
        .child(
            description(s, desc)
                .max_w(u(560.))
                .min_h(u(if s.app.ui.compact { 44. } else { 48. })),
        )
        .when(steam, |e| {
            e.child(
                row()
                    .w_full()
                    .items_start()
                    .mt(u(24.))
                    .gap(u(12.))
                    .rounded(u(14.))
                    .bg(rgb(CARD))
                    .border_1()
                    .border_color(rgba(BORDER))
                    .px(u(16.))
                    .py(u(14.))
                    .child(icon("play", 18., BRAND_TEXT))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap(u(4.))
                            .child(
                                heading(s.t("onboarding.launch.title"), 13.5).line_height(u(20.)),
                            )
                            .child(
                                muted(s.t(if platform(s) == Platform::Linux {
                                    "onboarding.ready.steam.linux"
                                } else {
                                    "onboarding.ready.steam.macos"
                                }))
                                .text_size(u(12.5))
                                .line_height(u(20.)),
                            ),
                    ),
            )
        })
        .child(
            row()
                .gap(u(8.))
                .mt(u(28.))
                .when(outdated, |e| e.child(install::update(s, cx)))
                .child(
                    button(
                        "get-started",
                        variant,
                        ButtonSize::Normal,
                        None,
                        s.t("onboarding.getStarted"),
                        !s.locked(),
                        cx.listener(|s, _, _, cx| finish(s, cx)),
                    )
                    .child(icon(
                        "right",
                        18.,
                        if outdated { FOREGROUND } else { PRIMARY_TEXT },
                    )),
                ),
        )
        .into_any_element()
}

pub(super) fn route(
    s: &Shell,
    g: &Installation,
    a: Area,
    w: &Window,
    cx: &Context<Shell>,
) -> AnyElement {
    let unsupported = platform(s) == Platform::Linux && !present(g, Mod::Element);
    let small = a.height <= 620.;
    let width = a.w.min(860.);
    let hero = ((width - 2.) * 1.15 / 2.15_f32).min((a.h - 175.) * 16. / 9.);
    let shift =
        |i: usize| 3. * s.view.onboarding.hover[i].amount(150., true, s.view.onboarding.reduced, w);
    let tint = s.view.onboarding.hover[1].amount(150., false, s.view.onboarding.reduced, w);
    let next = if unsupported {
        button(
            "element-unsupported",
            Variant::Secondary,
            ButtonSize::Normal,
            None,
            s.t("onboarding.element.unsupported"),
            false,
            |_, _, _| {},
        )
    } else {
        button(
            "choose-element",
            Variant::Primary,
            ButtonSize::Normal,
            None,
            s.t("onboarding.route.element.next"),
            !s.locked(),
            cx.listener(|s, _, _, cx| send(s, Event::Choose(Route::Element), cx)),
        )
        .child(
            icon("right", 18., PRIMARY_TEXT)
                .relative()
                .left(u(shift(0))),
        )
        .on_hover(motion::track(0, 150., cx))
    };
    let names = Route::Jrp
        .mods()
        .iter()
        .map(|k| k.info().name)
        .collect::<Vec<_>>()
        .join(" · ");
    column()
        .w(u(width))
        .gap(u(if small { 8. } else { 12. }))
        .child(heading(s.t("onboarding.route.title"), a.title).mb(u(if small { 4. } else { 14. })))
        .child(
            div()
                .flex()
                .border_1()
                .border_color(rgba(BORDER))
                .rounded(u(CARD_RADIUS))
                .bg(rgb(CARD))
                .overflow_hidden()
                .child(
                    img("onboarding/element/route-hero.webp")
                        .w(u(hero))
                        .flex_shrink_0()
                        .rounded_l(u(CARD_RADIUS))
                        .h(u(hero * 9. / 16.))
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    column()
                        .items_start()
                        .min_w_0()
                        .w(u(width - hero - 2.))
                        .py(u(if small { 16. } else { 22. }))
                        .px(u(if small { 18. } else { 24. }))
                        .gap(u(10.))
                        .child(
                            row()
                                .gap(u(8.))
                                .child(heading(s.t("onboarding.route.element"), 22.))
                                .child(
                                    heading(s.t("onboarding.route.recommended"), 11.)
                                        .rounded_full()
                                        .bg(rgb(PRIMARY))
                                        .text_color(rgb(PRIMARY_TEXT))
                                        .px(u(8.))
                                        .py(u(3.)),
                                ),
                        )
                        .child(
                            muted(s.t("onboarding.route.element.description"))
                                .flex_1()
                                .w_full(),
                        )
                        .child(next),
                ),
        )
        .child(
            row()
                .id("choose-jrp")
                .h(u(71.))
                .px(u(18.))
                .gap(u(16.))
                .rounded(u(14.))
                .border_1()
                .border_color(rgba(BORDER))
                .child(
                    column()
                        .gap(u(2.))
                        .flex_1()
                        .child(heading(s.t("onboarding.route.jrp"), 14.))
                        .child(muted(names).text_size(u(12.)).line_height(u(18.))),
                )
                .child(
                    div()
                        .px(u(9.))
                        .relative()
                        .left(u(shift(1)))
                        .child(icon("right", 18., FOREGROUND)),
                )
                .when(!s.locked(), |e| {
                    e.cursor_pointer()
                        .bg(motion::mix(rgb(BACKGROUND), rgb(CARD), tint))
                        .on_hover(motion::track(1, 150., cx))
                        .on_click(cx.listener(|s, _, _, cx| send(s, Event::Choose(Route::Jrp), cx)))
                }),
        )
        .child(row().justify_end().child(advance(
            s,
            cx,
            "onboarding.skip",
            Event::Choose(Route::Skip),
            Variant::Ghost,
        )))
        .into_any_element()
}
