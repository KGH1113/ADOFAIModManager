use super::*;
use amm_domain::{Platform, installation::Code, mods::app_mods::Phase};

pub(super) fn open(s: &mut Shell, cx: &mut Context<Shell>) {
    if !s.locked() {
        s.mods.moves.confirm_open = true;
        cx.notify()
    }
}

pub(super) fn run(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview || !can_change(s) {
        return;
    }
    let mut manager = s.mods.manager();
    let Some(args) = s.mods.moves.begin(&mut manager) else {
        return;
    };
    s.mods.list_task = None;
    s.mods.move_timer = None;
    s.mods.notice = None;
    s.mods.copied = false;
    s.mods.details = false;
    s.operate(
        "appMods.moving",
        cx,
        actions::request(s.backend.clone(), args),
        move |s, result, cx| {
            match actions::checked("moveappmods", result) {
                Ok(data) => {
                    let list = data.clone();
                    s.mods.moves.moved(&mut manager, data.into());
                    actions::apply_list(s, list);
                    s.dispatch(
                        amm_domain::Action::Logs(amm_domain::logs::Action::Invalidate),
                        cx,
                    );
                    s.refresh(cx);
                }
                Err(failure) => {
                    let running = failure.code == Code::GameRunning;
                    s.mods.moves.failed(&mut manager, *failure);
                    if running {
                        s.app.game.set_game_running(true);
                        s.installation.manager.set_running(true);
                    } else {
                        // The engine preserves successful moves on partial failure.
                        s.refresh(cx);
                    }
                }
            }
        },
    );
}

fn plain(glyph: &str, tint: u32, title: String, hint: String) -> Div {
    row()
        .max_w_full()
        .gap(u(10.))
        .text_size(u(13.))
        .line_height(u(19.5))
        .min_h(u(34.))
        .pl(u(16.))
        .pr(u(18.))
        .py(u(8.))
        .border_1()
        .border_color(rgba(BORDER))
        .bg(rgb(POPOVER))
        .rounded(u(14.))
        .shadow_lg()
        .when_else(
            glyph == "loading",
            |e| e.child(spinner("moving-mods", tint)),
            |e| e.child(icon(glyph, 17., tint)),
        )
        .child(
            div()
                .whitespace_nowrap()
                .flex_shrink_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().min_w_0().text_color(rgb(MUTED)).child(hint))
}

pub(super) fn toast(s: &mut Shell, w: &Window, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let game = s.mods.game.as_ref()?;
    let moves = &s.mods.moves;
    let n = game.app_mods.len();
    let running = game.game_running;
    let view = match moves.phase {
        Phase::Idle => {
            if moves.dismissed || s.page == Page::Mods || n == 0 {
                return None;
            }
            plain(
                "folderMove",
                BRAND_TEXT,
                count(s, "appMods.toast.title", n),
                if running {
                    String::new()
                } else {
                    s.t("appMods.toast.hint")
                },
            )
            .pr(u(8.))
            .when(running, |e| {
                e.child(
                    div()
                        .text_color(rgb(WARNING))
                        .child(s.t("appMods.closeGame")),
                )
            })
            .child(
                row()
                    .ml(u(8.))
                    .gap(u(6.))
                    .flex_shrink_0()
                    .child(button(
                        "move-later",
                        Variant::Ghost,
                        ButtonSize::Small,
                        None,
                        s.t("umm.update.later"),
                        true,
                        cx.listener(|s, _, _, cx| {
                            s.mods.moves.dismissed = true;
                            cx.notify()
                        }),
                    ))
                    .child(button(
                        "offer-move",
                        Variant::Primary,
                        ButtonSize::Small,
                        None,
                        s.t("appMods.toast.move"),
                        !s.locked() && !running,
                        cx.listener(|s, _, _, cx| open(s, cx)),
                    )),
            )
        }
        Phase::Moving => plain(
            "loading",
            BRAND_TEXT,
            s.t("appMods.moving"),
            s.t("appMods.movingHint"),
        ),
        Phase::Done => {
            let (title, hint) = moves.done_keys()?;
            let result = moves.result.as_ref()?;
            if s.mods.move_timer.is_none() && w.is_window_active() && !s.preview {
                s.mods.move_timer = Some(cx.spawn(async move |this, cx| {
                    Timer::after(Duration::from_millis(4500)).await;
                    let _ = this.update(cx, |s, cx| {
                        if s.mods.moves.phase == Phase::Done {
                            s.mods.moves.finish();
                        }
                        s.mods.move_timer = None;
                        cx.notify();
                    });
                }));
            }
            plain(
                "check",
                SUCCESS,
                count(s, title, result.moved),
                count(s, hint, result.kept),
            )
        }
        Phase::Failed => {
            let hint = if n > 0 {
                count(s, "appMods.failedLeft", n)
            } else {
                let guide = moves.failure.as_ref()?.guide(Platform::Macos);
                super::guide::translate(s, &format!("{}.toast", guide.key))
            };
            plain("alert", WARNING, s.t("appMods.failed"), hint)
                .border_color(rgba(0xf6bb564d))
                .pr(u(8.))
                .child(
                    row()
                        .gap(u(6.))
                        .ml(u(8.))
                        .flex_shrink_0()
                        .child(button(
                            "move-solution",
                            Variant::Primary,
                            ButtonSize::Small,
                            None,
                            s.t("umm.update.solution"),
                            true,
                            cx.listener(|s, _, _, cx| {
                                s.mods.moves.details_open = true;
                                cx.notify()
                            }),
                        ))
                        .child(icon_button(
                            "move-dismiss",
                            "close",
                            s.t("umm.update.close"),
                            true,
                            cx.listener(|s, _, _, cx| {
                                s.mods.moves.dismiss();
                                cx.notify()
                            }),
                        )),
                )
        }
    };
    Some(view.into_any_element())
}
