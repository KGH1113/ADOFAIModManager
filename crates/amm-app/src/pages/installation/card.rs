use crate::{
    platform,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_models::installation::{
    Action, Installation,
    failure::short_version,
    overview::RowAction,
    umm::{Kind, Phase, Source, Step},
};
use gpui::{prelude::*, *};

fn detail(glyph: &str, color: u32, label: String, value: impl IntoElement) -> Div {
    row().gap(u(14.)).child(icon(glyph, 25., color)).child(
        column()
            .min_w_0()
            .flex_1()
            .gap(u(3.))
            .child(
                div()
                    .text_size(u(13.))
                    .line_height(u(21.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(value),
    )
}
fn description(text: String) -> Div {
    muted(text).text_size(u(12.)).line_height(u(18.))
}

fn manager_row(s: &Shell, game: Option<&Installation>, cx: &mut Context<Shell>) -> Div {
    let update = &s.installation.manager.update;
    let installed = game.is_some_and(|g| g.installed);
    let outdated = game.is_some_and(|g| g.update_available);
    let mut text = s.t(game.map_or("install.notInstalled", Installation::summary_key));
    let mut highlights = Vec::new();
    let mut append = |part: String, color: u32| {
        let start = text.len();
        text.push_str(" · ");
        text.push_str(&part);
        highlights.push((
            start..text.len(),
            HighlightStyle {
                color: Some(rgb(color).into()),
                ..Default::default()
            },
        ));
    };
    if let Some(g) = game.filter(|g| g.installed) {
        let version = short_version(g.version.as_deref());
        let next = short_version(g.bundled_version.as_deref());
        if !version.is_empty() {
            append(version.to_owned(), MUTED);
        }
        if outdated && !next.is_empty() && next != version {
            append(
                s.locale
                    .format("umm.update.newVersion", &[("version", next)]),
                BRAND_TEXT,
            );
        }
    }
    let why = game.and_then(|g| g.warning_key(update));
    if let Some(key) = why {
        append(
            s.t(match key {
                "launch.restore.body" => "launch.restore.row",
                "install.bothMethods" => "install.bothMethods.row",
                _ => "install.configRepair.row",
            }),
            WARNING,
        );
    }
    let summary = div()
        .id("umm-summary")
        .text_size(u(12.))
        .line_height(u(18.))
        .text_color(rgb(MUTED))
        .truncate()
        .child(StyledText::new(text).with_highlights(highlights))
        .when_some(why, |el, key| el.tooltip(tooltip(s.t(key))));
    detail(
        "puzzle",
        if outdated {
            WARNING
        } else if installed {
            SUCCESS
        } else {
            MUTED
        },
        "Unity Mod Manager".into(),
        summary,
    )
    .when(why == Some("launch.restore.body"), |el| {
        el.child(
            button(
                "verify-game",
                Variant::Secondary,
                ButtonSize::Small,
                None,
                s.t("launch.restore.verify"),
                !s.locked(),
                cx.listener(|s, _, _, cx| {
                    if !s.preview {
                        let _ = platform::open_system(cx, "steam_verify", s.game_path());
                    }
                    s.installation.manager.update.restore_inexact = false;
                    cx.notify();
                }),
            )
            .child(icon("external", 16., FOREGROUND))
            .tooltip(tooltip(s.t("launch.restore.body"))),
        )
    })
}

fn rows(s: &Shell, window: &mut Window, cx: &mut Context<Shell>) -> Div {
    let m = &s.installation.manager;
    let game = m.game.as_ref();
    let detected = game.is_some_and(|g| g.detected);
    let running = game.is_some_and(|g| g.game_running);
    let path = if s.status_task.is_some() {
        s.t("common.loading")
    } else if detected {
        s.game_path().unwrap_or_default().into()
    } else {
        s.t("onboarding.game.missing")
    };
    let value = if running && s.status_task.is_none() {
        description(s.t("setup.gameRunning"))
            .text_color(rgb(WARNING))
            .truncate()
            .into_any_element()
    } else {
        sliding_text("game-path", path, window, cx).into_any_element()
    };
    let choose = button(
        "choose-game",
        Variant::Secondary,
        ButtonSize::Small,
        Some("folder"),
        s.t(if detected {
            "setup.changeFolder"
        } else {
            "onboarding.game.choose"
        }),
        !s.installation_locked(),
        cx.listener(|s, _, _, cx| s.choose_game(cx)),
    );
    let mut list = column()
        .gap(u(if s.compact { 14. } else { 20. }))
        .pt(u(if s.compact { 16. } else { 24. }))
        .border_t_1()
        .border_color(rgba(BORDER))
        .child(
            detail(
                "folder",
                if running { WARNING } else { MUTED },
                s.t("얼불춤"),
                div()
                    .id("path-hint")
                    .child(value)
                    .when_some(s.game_path(), |el, path| {
                        el.tooltip(tooltip(path.to_owned()))
                    }),
            )
            .child(choose),
        )
        .child(manager_row(s, game, cx));
    if let Some(info) = game.and_then(|g| g.launch_row(m.update.phase)) {
        let text = s.t(info.text);
        let steam = detail(
            "sliders",
            if info.text == "launch.row.set" {
                SUCCESS
            } else {
                WARNING
            },
            s.t("launch.row.title"),
            description(text.clone())
                .id("launch-row")
                .truncate()
                .tooltip(tooltip(text)),
        )
        .when_some(info.action, |el, action| {
            el.child(button(
                "row-add-option",
                Variant::Secondary,
                ButtonSize::Small,
                None,
                s.t(match action {
                    RowAction::Account => "launch.account.choose",
                    RowAction::HowTo => "launch.row.howTo",
                    RowAction::Add => "launch.row.add",
                }),
                !s.installation_locked() && (!running || action == RowAction::HowTo),
                cx.listener(move |s, _, _, cx| {
                    if action == RowAction::HowTo {
                        s.manual_guide(cx);
                    } else {
                        s.start_umm(Source::Page, Kind::Option, false, cx);
                    }
                }),
            ))
        });
        list = list.child(steam);
    }
    list
}

pub(super) fn steps(s: &Shell, step: Step) -> Div {
    let mid = if s.installation.manager.update.kind == Kind::Option {
        "launch.steps.option"
    } else if s.installation.previous_patch {
        "launch.steps.install"
    } else {
        "launch.steps.installFresh"
    };
    let current = match step {
        Step::Quit => 0,
        Step::Install => 1,
        Step::Relaunch => 2,
    };
    column()
        .gap(u(12.))
        .border_t_1()
        .border_color(rgba(BORDER))
        .pt(u(23.))
        .children(
            ["launch.steps.quit", mid, "launch.steps.relaunch"]
                .into_iter()
                .enumerate()
                .map(|(i, key)| {
                    let (state, glyph) = if i < current {
                        ("done", icon("ready", 20., SUCCESS).into_any_element())
                    } else if i == current {
                        (
                            "active",
                            super::spinner("step-spinner", 20., BRAND_TEXT).into_any_element(),
                        )
                    } else {
                        (
                            "pending",
                            div()
                                .size(u(16.))
                                .m(u(2.))
                                .border_1()
                                .border_color(rgba(0xffffff44))
                                .rounded_full()
                                .into_any_element(),
                        )
                    };
                    row().items_start().gap(u(14.)).child(glyph).child(
                        column()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(u(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .when(i > current, |e| e.text_color(rgb(MUTED)))
                                    .child(s.t(key)),
                            )
                            .child(description(s.t(&format!("{key}.{state}")))),
                    )
                }),
        )
}

fn more(s: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let game = s.installation.manager.game.as_ref();
    let running = game.is_some_and(|g| g.game_running);
    let enabled = !s.installation_locked() && game.is_some_and(|g| g.detected);
    let mut trigger = button(
        "setup-more",
        Variant::Ghost,
        ButtonSize::Small,
        Some("more"),
        s.t("더 보기"),
        enabled,
        cx.listener(|s, _, _, cx| {
            s.installation.menu = !s.installation.menu;
            cx.notify();
        }),
    )
    .relative();
    if enabled && s.installation.menu {
        let panel = popover().w(u(190.)).p(u(6.)).children(
            [
                (Action::Repair, "settings", "설치 문제 해결", true),
                (
                    Action::Remove,
                    "trash",
                    "UMM 제거",
                    game.is_some_and(|g| g.installed),
                ),
                (
                    Action::Restore,
                    "refresh",
                    "원본 복원",
                    game.is_some_and(|g| g.has_backup),
                ),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (action, glyph, label, allowed))| {
                button(
                    ("umm-action", i),
                    Variant::Ghost,
                    ButtonSize::Small,
                    None,
                    "",
                    allowed && !running,
                    cx.listener(move |s, _, _, cx| {
                        cx.stop_propagation();
                        s.installation.menu = false;
                        if action == Action::Repair {
                            s.start_umm(Source::Page, Kind::Repair, false, cx);
                        } else {
                            s.installation.confirm = Some(action);
                            cx.notify();
                        }
                    }),
                )
                .h(u(35.))
                .px(u(9.))
                .justify_start()
                .text_color(rgb(FOREGROUND))
                .child(icon(glyph, 18., FOREGROUND))
                .child(s.t(label))
            }),
        );
        let corner = if s.compact {
            Corner::BottomRight
        } else {
            Corner::TopRight
        };
        // The deferred panel is outside the trigger's hitbox. Dismiss from the
        // panel and exclude the trigger so a second press toggles exactly once.
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::default()));
        let target = bounds.clone();
        let panel =
            panel.on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                if !target.get().contains(&event.position) {
                    s.installation.menu = false;
                    cx.notify();
                }
            }));
        trigger = trigger
            .child(
                canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .when_else(s.compact, |el| el.bottom(u(40.)), |el| el.top(u(40.)))
                    .child(
                        deferred(anchored().anchor(corner).snap_to_window().child(panel))
                            .with_priority(2),
                    ),
            );
    }
    trigger
}

fn primary(s: &Shell, kind: Kind, cx: &mut Context<Shell>) -> Stateful<Div> {
    let m = &s.installation.manager;
    let game = m.game.as_ref();
    let enabled = !s.installation_locked() && game.is_some_and(|g| g.detected && !g.game_running);
    let pending = m.update.phase == Phase::Updating;
    let (key, glyph) = match kind {
        Kind::Update => (
            if pending {
                "umm.update.running"
            } else {
                "umm.update.action"
            },
            "download",
        ),
        Kind::Install => ("onboarding.umm.install", "download"),
        Kind::Repair => ("다시 설치", "refresh"),
        Kind::Option => {
            let launch = game.and_then(|g| g.launch.as_ref());
            (
                if pending {
                    "launch.running"
                } else if launch.is_some_and(|l| l.account_ambiguous) {
                    "launch.account.choose"
                } else if launch.is_some_and(|l| l.writable()) {
                    "launch.action.add"
                } else {
                    "launch.action.howTo"
                },
                "sliders",
            )
        }
    };
    button(
        "install-primary",
        Variant::Primary,
        ButtonSize::Normal,
        (!pending).then_some(glyph),
        s.t(key),
        enabled,
        cx.listener(move |s, _, _, cx| s.start_umm(Source::Page, kind, false, cx)),
    )
    .when(pending, |el| {
        el.flex_row_reverse()
            .child(super::spinner("operation-spinner", 18., PRIMARY_TEXT))
    })
}
pub fn update_button(s: &mut Shell, cx: &mut Context<Shell>) -> AnyElement {
    primary(s, Kind::Update, cx).into_any_element()
}
fn actions(s: &Shell, cx: &mut Context<Shell>) -> Div {
    let game = s.installation.manager.game.as_ref();
    let kind = game.map_or(Kind::Install, |g| {
        g.welcome_action().unwrap_or(Kind::Repair)
    });
    row()
        .gap(u(8.))
        .mt(u(if s.compact { 16. } else { 20. }))
        .child(primary(s, kind, cx).min_w(u(160.)))
        .child(more(s, cx))
}

pub fn compact_card(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    setup_card(s, true, window, cx).into_any_element()
}

fn setup_card(s: &Shell, welcome: bool, window: &mut Window, cx: &mut Context<Shell>) -> Div {
    let m = &s.installation.manager;
    let outdated = m.game.as_ref().is_some_and(|g| g.update_available);
    let loading = s.status_task.is_some();
    let (title, subtitle) = match m.update.step {
        Some(Step::Quit) => ("launch.progress.quitTitle", "launch.progress.quitBody"),
        Some(_) => ("launch.progress.workTitle", "launch.progress.workBody"),
        None => m
            .game
            .as_ref()
            .map_or(("manager.connect.title", "manager.connect.subtitle"), |g| {
                g.overview(&m.update, s.installation.platform())
            }),
    };
    let header = row()
        .justify_between()
        .child(
            row()
                .gap(u(8.))
                .child(if outdated {
                    icon("updateAvailable", 16., WARNING)
                } else {
                    icon("ready", 16., MUTED)
                })
                .child(description(s.t("install.status")).font_weight(FontWeight::MEDIUM)),
        )
        .child(icon_button(
            "refresh",
            if loading { "loading" } else { "refresh" },
            s.t("common.refresh"),
            !s.installation_locked(),
            cx.listener(|s, _, _, cx| s.refresh(cx)),
        ));
    let overview = column()
        .pt(u(if s.compact { 8. } else { 20. }))
        .pb(u(if s.compact { 16. } else { 24. }))
        .gap(u(if s.compact { 8. } else { 10. }))
        .child(heading(s.t(title), 24.))
        .child(muted(s.t(subtitle)).max_w(u(560.)));
    let details = match m.update.step {
        Some(step) => steps(s, step),
        None => rows(s, window, cx),
    };

    card()
        .when(s.compact && !welcome, |e| {
            e.px(u(22.)).pt(u(16.)).pb(u(20.))
        })
        .when(s.compact && welcome, |e| e.px(u(16.)).py(u(12.)))
        .child(header)
        .when(!welcome, |e| e.child(overview))
        .child(details.when(welcome, |e| {
            e.border_t_0()
                .pt(u(16.))
                .when(s.compact, |e| e.gap(u(10.)).pt(u(10.)))
        }))
}
pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let setup = setup_card(s, false, window, cx);
    let loading = s.status_task.is_some();
    let m = &s.installation.manager;
    let retry = s.status_error.is_some() || (m.game.is_none() && !loading && !s.status.is_null());
    let header = page_header(
        "SETUP",
        s.t("manager.install.title"),
        s.t("얼불춤에 UMM을 설치하고 모드를 관리합니다."),
        s.compact,
    )
    .when(s.compact, |el| el.pt(u(30.)).pb(u(7.)));
    scroll_area("installation")
        .child(header)
        .child(
            page_body(s.compact)
                .child(setup)
                .when(retry, |body| {
                    body.child(
                        row()
                            .gap(u(8.))
                            .mt(u(8.))
                            .text_color(rgb(WARNING))
                            .child(s.t("operation.failed"))
                            .child(button(
                                "retry-status",
                                Variant::Ghost,
                                ButtonSize::Small,
                                None,
                                s.t("operation.retry"),
                                !s.installation_locked(),
                                cx.listener(|s, _, _, cx| s.refresh(cx)),
                            )),
                    )
                })
                .child(actions(s, cx)),
        )
        .into_any_element()
}
