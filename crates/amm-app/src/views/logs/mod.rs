//! The Logs page. The domain owns the current tail, filters and copy payload.
//! Only editor focus, wrapping and reading positions live in the window.
mod controls;
mod output;
mod view_state;

use crate::{
    store::Store,
    ui::{theme::*, *},
};
use amm_domain::logs::{self, GameLog, LogSource};
use gpui::{prelude::*, *};
pub use view_state::ViewState;
pub(super) use view_state::key_down;

fn dispatch(s: &mut Store, action: logs::Action, cx: &mut Context<Store>) {
    s.dispatch(amm_domain::Action::Logs(action), cx);
}

fn empty(s: &Store, cx: &Context<Store>) -> AnyElement {
    let game = &s.app.game;
    let logs = &s.app.logs;
    let loading = logs.loading || (!game.loaded() && game.loading);
    let filtered = logs.rows.total > 0 && logs.filter().active();
    let failed = !loading
        && logs.log().is_none()
        && (matches!(logs.result, Some(Err(_))) || game.status_error.is_some());
    let (title, hint) = if loading {
        ("common.loading", None)
    } else if filtered {
        ("logs.none", None)
    } else if logs.log().is_some() {
        ("logs.blank", Some("logs.gameHint"))
    } else if failed {
        let title = match logs.source {
            LogSource::Game => "게임 로그를 읽지 못했습니다.",
            LogSource::Umm => "UMM 로그를 읽지 못했습니다.",
        };
        (title, None)
    } else if logs.game_path.is_none() {
        (
            "umm.failure.game_not_found.title",
            Some("error.choose_game"),
        )
    } else {
        ("logs.empty", Some("logs.gameHint"))
    };
    column()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(u(10.))
        .child(if failed {
            icon("alert", 29., WARNING)
        } else {
            icon(if filtered { "search" } else { "file" }, 29., MUTED)
        })
        .child(heading(s.t(title), 16.))
        .when_some(hint, |e, hint| e.child(muted(s.t(hint))))
        .when(failed, |e| {
            e.child(button(
                "log-retry",
                Variant::Secondary,
                ButtonSize::Small,
                Some("refresh"),
                s.t("operation.retry"),
                true,
                cx.listener(|s, _, _, cx| {
                    if s.app.logs.game_path.is_some() {
                        dispatch(s, logs::Action::Refresh, cx);
                    } else {
                        s.refresh(cx);
                    }
                }),
            ))
        })
        .when(filtered, |e| {
            e.child(button(
                "log-reset",
                Variant::Secondary,
                ButtonSize::Small,
                None,
                s.t("logs.clear"),
                true,
                cx.listener(|s, _, _, cx| {
                    view_state::change_filter(s, logs::Filter::default(), cx)
                }),
            ))
        })
        .into_any_element()
}

pub fn render(s: &mut Store, w: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    view_state::sync(s, cx);
    let center = s.view.logs.center.take();
    let body = if let Some(data) = s
        .app
        .logs
        .log()
        .filter(|_| !s.app.logs.rows.lines.is_empty())
    {
        output::render(s, data, cx)
    } else {
        empty(s, cx)
    };
    let compact = s.app.ui.compact;
    let has_log = s.app.logs.rows.total > 0;
    let viewer = column()
        .min_h_0()
        .flex_1()
        .rounded(u(13.))
        .overflow_hidden()
        .border_1()
        .border_color(rgba(BORDER))
        .bg(rgb(CARD))
        .when(has_log, |e| e.child(controls::toolbar(s, w, cx)))
        .child(
            column()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .bg(rgb(BACKGROUND))
                .py(u(if compact { 8. } else { 11. }))
                .when_some(center, |e, index| {
                    let scroll = s.view.logs.scroll(&s.app.logs).clone();
                    e.on_children_prepainted(move |_, window, cx| {
                        if let Some(bounds) = scroll.bounds_for_item(index) {
                            let step = output::line_height(compact).to_pixels(window.rem_size());
                            let ideal = scroll.bounds().center().y - bounds.center().y;
                            let y = ((ideal / step).round() * step)
                                .max(scroll.bounds().top() - bounds.top());
                            scroll.set_offset(point(
                                px(0.),
                                y.clamp(-scroll.max_offset().height, px(0.)),
                            ));
                            window.defer(cx, |window, _| window.refresh());
                        }
                    })
                })
                .child(body),
        )
        .when(has_log, |e| e.child(controls::footer(s, cx)));
    page_body(compact)
        .size_full()
        .pt(u(if compact { 32. } else { 36. }))
        .pb(u(if compact { 16. } else { 24. }))
        .capture_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
            // Escape reaches the search editor before the window's bubbling shortcuts.
            if event.keystroke.key == "escape" && !s.modal_open() && key_down(s, event, w, cx) {
                cx.stop_propagation();
            }
        }))
        .child(controls::header(s, cx))
        .child(viewer)
        .into_any_element()
}
