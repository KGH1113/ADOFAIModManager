//! The Logs page: renders `app.logs` and sends `Logs` actions. Opening the page, switching the
//! source and reading the log are decided in `amm_domain::logs`.
pub mod preview;
mod view_state;

use crate::{
    store::Store,
    ui::{theme::*, *},
};
use amm_domain::logs::{self, GameLog, LogSource};
use gpui::{prelude::*, *};
pub use view_state::ViewState;

fn dispatch(s: &mut Store, action: logs::Action, cx: &mut Context<Store>) {
    s.dispatch(amm_domain::Action::Logs(action), cx);
}

fn output(s: &Store, data: &GameLog, cx: &mut Context<Store>) -> AnyElement {
    let handle = s.view.logs.scroll.clone();
    let view = div()
        .id("log-output")
        .flex()
        .items_start()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_scroll()
        .track_scroll(&handle)
        .focusable()
        .tab_index(0)
        .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
            let scroll = &s.view.logs.scroll;
            let key = &event.keystroke;
            let mut pos = scroll.offset();
            let step = u(21.6).to_pixels(w.rem_size());
            match key.key.as_str() {
                "c" if key.modifiers.platform || key.modifiers.control => {
                    return dispatch(s, logs::Action::Copy, cx);
                }
                "up" => pos.y += step,
                "down" => pos.y -= step,
                "left" => pos.x += step,
                "right" => pos.x -= step,
                "pageup" => pos.y += scroll.bounds().size.height,
                "pagedown" => pos.y -= scroll.bounds().size.height,
                "home" => pos = point(px(0.), px(0.)),
                "end" => pos.y = -scroll.max_offset().height,
                _ => return,
            }
            scroll.set_offset(pos);
            cx.notify()
        }))
        .p(u(20.))
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgba(BORDER))
        .rounded(u(14.))
        .focus(|style| style.border_color(rgb(RING)))
        .font_family(if cfg!(windows) {
            "Consolas"
        } else if cfg!(target_os = "macos") {
            "Menlo"
        } else {
            "monospace"
        })
        .text_size(u(12.))
        .line_height(u(21.6))
        .whitespace_nowrap();
    // Keep the text's intrinsic width. Block rows would report only the viewport
    // width to ScrollHandle and clip long lines without a horizontal range.
    view.child(div().flex_none().child(data.text.replace("\r\n", "\n")))
        .into_any_element()
}

pub fn render(s: &mut Store, _: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    // A new log starts at the top, as a new scroll handle did before the move.
    if s.view.logs.epoch != s.app.logs.epoch {
        s.view.logs = ViewState {
            epoch: s.app.logs.epoch,
            ..Default::default()
        };
    }
    let source = s.app.logs.source;
    let game = source == LogSource::Game;
    let picker = row()
        .p(u(3.))
        .rounded(u(CONTROL_RADIUS))
        .bg(rgb(ACCENT))
        .children(
            [(LogSource::Game, "게임 로그"), (LogSource::Umm, "UMM 로그")]
                .into_iter()
                .map(|(kind, key)| {
                    row()
                        .id(key)
                        .h(u(28.))
                        .px(u(16.))
                        .rounded(u(7.))
                        .cursor_pointer()
                        .text_size(u(12.))
                        .text_color(rgb(MUTED))
                        .when(source == kind, |e| {
                            e.bg(rgb(PRIMARY)).text_color(rgb(PRIMARY_TEXT))
                        })
                        .child(s.t(key))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            dispatch(s, logs::Action::Select(kind), cx)
                        }))
                }),
        );
    let header = page_header(
        "GAME LOGS",
        s.t("로그"),
        s.t(if game {
            "게임 실행 기록"
        } else {
            "Unity Mod Manager"
        }),
        s.app.ui.compact,
    )
    .when(s.app.ui.compact, |e| e.pt(u(32.)).pb(u(10.)))
    .child(picker);
    let data = s.app.logs.log();
    let copied = s.app.logs.copied;
    let actions = row()
        .gap(u(8.))
        .child(button(
            "refresh-log",
            Variant::Secondary,
            ButtonSize::Small,
            Some("refresh"),
            s.t("common.refresh"),
            !s.app.logs.loading && s.app.logs.game_path.is_some(),
            cx.listener(|s, _, _, cx| dispatch(s, logs::Action::Refresh, cx)),
        ))
        .when(data.is_some(), |e| {
            e.child(
                icon_button(
                    "copy-log",
                    if copied { "check" } else { "copy" },
                    s.t(if copied {
                        "launch.manual.copied"
                    } else {
                        "launch.manual.copy"
                    }),
                    true,
                    cx.listener(|s, _, _, cx| dispatch(s, logs::Action::Copy, cx)),
                )
                .size(u(32.)),
            )
        })
        .child(button(
            "reveal-log",
            Variant::Secondary,
            ButtonSize::Small,
            None,
            s.t("common.showFolder"),
            data.and_then(|l| l.path.as_deref())
                .is_some_and(|p| !p.is_empty()),
            cx.listener(|s, _, _, cx| dispatch(s, logs::Action::Reveal, cx)),
        ));
    let body = if let Some(data) = data {
        output(s, data, cx)
    } else {
        let game_state = &s.app.game;
        let title = if s.app.logs.loading || (!game_state.loaded() && game_state.loading) {
            "common.loading"
        } else if matches!(s.app.logs.result, Some(Err(_))) || game_state.status_error.is_some() {
            "operation.failed"
        } else if s.app.logs.game_path.is_none() {
            "umm.failure.game_not_found.title"
        } else {
            "logs.empty"
        };
        column()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(u(12.))
            .child(div().mb(u(4.)).child(icon("file", 32., MUTED)))
            .child(heading(s.t(title), 17.).line_height(u(25.5)))
            .child(muted(s.t(
                if game_state.loaded() && !game_state.detected() {
                    "error.choose_game"
                } else {
                    "logs.gameHint"
                },
            )))
            .into_any_element()
    };
    column()
        .size_full()
        .child(header)
        .child(
            page_body(s.app.ui.compact)
                .pb(u(if s.app.ui.compact { 16. } else { 24. }))
                .min_h_0()
                .flex_1()
                .child(
                    row()
                        .flex_shrink_0()
                        .justify_between()
                        .mb(u(16.))
                        .child(muted(s.app.settings.locale.format(
                            "logs.lines",
                            &[("count", if game { "30" } else { "400" })],
                        )))
                        .child(actions),
                )
                .child(body),
        )
        .into_any_element()
}
