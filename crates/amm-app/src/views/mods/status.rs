//! What the Mods feature shows in the workspace status row: the move toast and the success notice.
use super::*;
use amm_domain::{Platform, mods::app_mods::Phase};

/// Mount under the page body only if the UMM/launch status slot is free.
pub(crate) fn workspace_status(s: &mut Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    if s.app.onboarding.open {
        return None;
    }
    let toast = toast(s, cx);
    let success = toast.is_none() && s.app.mods.notice.is_some();
    if toast.is_none() && !success {
        return None;
    }
    Some(
        column()
            .items_center()
            .flex_shrink_0()
            .px(u(16.))
            .pt(u(4.))
            .pb(u(if s.app.ui.compact { 12. } else { 22. }))
            .gap(u(6.))
            .children(toast)
            .when(success, |e| {
                e.child(
                    row()
                        .gap(u(9.))
                        .px(u(18.))
                        .py(u(8.))
                        .rounded(u(14.))
                        .shadow_md()
                        .bg(rgb(POPOVER))
                        .border_1()
                        .border_color(rgba(BORDER))
                        .text_size(u(13.))
                        .child(icon("check", 16., SUCCESS))
                        .child(s.t("operation.complete")),
                )
            })
            .into_any_element(),
    )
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

fn toast(s: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let game = &s.app.mods.game;
    let moves = &s.app.mods.moves;
    let n = game.app_mods.len();
    let running = game.running;
    let view = match moves.phase {
        Phase::Idle => {
            if moves.dismissed || s.app.ui.page == Page::Mods || n == 0 {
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
                            s.dispatch(Action::Mods(mods::Action::MoveLater), cx)
                        }),
                    ))
                    .child(button(
                        "offer-move",
                        Variant::Primary,
                        ButtonSize::Small,
                        None,
                        s.t("appMods.toast.move"),
                        !s.locked() && !running,
                        cx.listener(|s, _, _, cx| {
                            s.dispatch(Action::Mods(mods::Action::AskMove), cx)
                        }),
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
                                s.dispatch(Action::Mods(mods::Action::OpenGuide), cx)
                            }),
                        ))
                        .child(icon_button(
                            "move-dismiss",
                            "close",
                            s.t("umm.update.close"),
                            true,
                            cx.listener(|s, _, _, cx| {
                                s.dispatch(Action::Mods(mods::Action::DismissMove), cx)
                            }),
                        )),
                )
        }
    };
    Some(view.into_any_element())
}
