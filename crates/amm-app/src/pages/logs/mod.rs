use crate::{
    platform,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_domain::mods::{GameLog, LogSource};
use gpui::{prelude::*, *};
use std::{path::Path, time::Duration};

#[derive(Default)]
pub struct State {
    source: LogSource,
    game_path: Option<String>,
    task: Option<Task<()>>,
    result: Option<Result<GameLog, String>>,
    copied: Option<Task<()>>,
    scroll: ScrollHandle,
}

impl State {
    #[cfg(debug_assertions)]
    pub(crate) fn preview(&mut self, state: &str) {
        if state == "missing" {
            return;
        }
        self.game_path = Some("/Preview/ADanceOfFireAndIce.app".into());
        if state == "umm" {
            self.source = LogSource::Umm;
        }
        match state {
            "hold" => self.task = Some(Task::ready(())),
            "error" => self.result = Some(Err("operation.failed".into())),
            _ => self.result = Some(Ok(GameLog {
                exists: state != "empty",
                path: Some("/Preview/Log.txt".into()),
                text: "[Preview] Game started\n[Preview] Unity Mod Manager loaded\n[Preview] No errors".into(),
            })),
        }
    }

    pub(crate) fn invalidate(&mut self) {
        *self = Self {
            source: self.source,
            ..Default::default()
        };
    }
}

fn selected_path(s: &Shell) -> Option<&str> {
    (s.status["detected"] == true)
        .then(|| s.status["status"]["appPath"].as_str())
        .flatten()
}

async fn read(backend: &amm_effects::Runtime, query: serde_json::Value) -> Result<GameLog, String> {
    let request = serde_json::from_value(query).map_err(|e| e.to_string())?;
    let response = amm_effects::engine_request(backend, request).await?;
    let data = amm_domain::engine::parse(response).map_err(|e| e.to_string())?;
    if !data.ok {
        return Err(data
            .error_code
            .or(data.error)
            .unwrap_or_else(|| "operation.failed".into()));
    }
    Ok(data.into())
}

fn load(s: &mut Shell, source: LogSource, cx: &mut Context<Shell>) {
    if source != s.logs.source || selected_path(s) != s.logs.game_path.as_deref() {
        s.logs.invalidate();
        s.logs.source = source;
        s.logs.game_path = selected_path(s).map(str::to_owned);
    }
    let Some((query, policy)) = source.query(s.logs.game_path.as_deref()) else {
        return;
    };
    if s.preview {
        return;
    }
    let backend = s.backend.clone();
    s.logs.task = Some(s.read_async(
        cx,
        async move {
            let mut result = read(&backend, query.clone()).await;
            for _ in 0..policy.retries {
                if result.is_ok() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                result = read(&backend, query.clone()).await;
            }
            result
        },
        |s, result, _| {
            s.logs.task = None;
            s.logs.copied = None;
            s.logs.result = Some(result);
        },
    ));
}

fn log(s: &Shell) -> Option<&GameLog> {
    s.logs
        .result
        .as_ref()?
        .as_ref()
        .ok()
        .filter(|log| log.exists)
}

fn copy(s: &mut Shell, cx: &mut Context<Shell>) {
    let Some(data) = log(s) else { return };
    cx.write_to_clipboard(ClipboardItem::new_string(data.text.clone()));
    s.logs.copied = Some(cx.spawn(async move |this, cx| {
        Timer::after(Duration::from_secs(2)).await;
        let _ = this.update(cx, |s, cx| {
            s.logs.copied = None;
            cx.notify();
        });
    }));
    cx.notify();
}

fn output(s: &Shell, data: &GameLog, cx: &mut Context<Shell>) -> AnyElement {
    let handle = s.logs.scroll.clone();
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
            let scroll = &s.logs.scroll;
            let key = &event.keystroke;
            let mut pos = scroll.offset();
            let step = u(21.6).to_pixels(w.rem_size());
            match key.key.as_str() {
                "c" if key.modifiers.platform || key.modifiers.control => return copy(s, cx),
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

pub fn render(s: &mut Shell, _: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let source = s.logs.source;
    if selected_path(s) != s.logs.game_path.as_deref() {
        load(s, source, cx);
    }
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
                            if s.logs.source != kind {
                                load(s, kind, cx);
                                cx.notify();
                            }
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
        s.compact,
    )
    .when(s.compact, |e| e.pt(u(32.)).pb(u(10.)))
    .child(picker);
    let data = log(s);
    let actions = row()
        .gap(u(8.))
        .child(button(
            "refresh-log",
            Variant::Secondary,
            ButtonSize::Small,
            Some("refresh"),
            s.t("common.refresh"),
            s.logs.task.is_none() && s.logs.game_path.is_some(),
            cx.listener(|s, _, _, cx| {
                load(s, s.logs.source, cx);
                cx.notify()
            }),
        ))
        .when(data.is_some(), |e| {
            e.child(
                icon_button(
                    "copy-log",
                    if s.logs.copied.is_some() {
                        "check"
                    } else {
                        "copy"
                    },
                    s.t(if s.logs.copied.is_some() {
                        "launch.manual.copied"
                    } else {
                        "launch.manual.copy"
                    }),
                    true,
                    cx.listener(|s, _, _, cx| copy(s, cx)),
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
            cx.listener(|s, _, _, cx| {
                if !s.preview
                    && let Some(path) = log(s).and_then(|l| l.path.as_deref())
                    && platform::reveal(cx, Path::new(path)).is_err()
                {
                    s.notify_user("operation.failed", "operation.retry", cx)
                }
            }),
        ));
    let body = if let Some(data) = data {
        output(s, data, cx)
    } else {
        let title = if s.logs.task.is_some() || (s.status.is_null() && s.status_task.is_some()) {
            "common.loading"
        } else if matches!(s.logs.result, Some(Err(_))) || s.status_error.is_some() {
            "operation.failed"
        } else if s.logs.game_path.is_none() {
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
            .child(muted(s.t(if s.status["detected"] == false {
                "error.choose_game"
            } else {
                "logs.gameHint"
            })))
            .into_any_element()
    };
    column()
        .size_full()
        .child(header)
        .child(
            page_body(s.compact)
                .pb(u(if s.compact { 16. } else { 24. }))
                .min_h_0()
                .flex_1()
                .child(
                    row()
                        .flex_shrink_0()
                        .justify_between()
                        .mb(u(16.))
                        .child(muted(s.locale.format(
                            "logs.lines",
                            &[("count", if game { "30" } else { "400" })],
                        )))
                        .child(actions),
                )
                .child(body),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::LogSource;
    use amm_effects::engine::{Action, EngineRequest};
    #[test]
    fn log_queries_require_game_and_use_both_protocol_actions() {
        for source in [LogSource::Game, LogSource::Umm] {
            assert!(source.query(None).is_none());
            let (query, policy) = source.query(Some("fixture")).unwrap();
            assert_eq!(policy.retries, 1);
            let request: EngineRequest = serde_json::from_value(query).unwrap();
            assert_eq!(request.game_path.as_deref(), Some("fixture"));
            assert!(matches!(
                (source, request.action),
                (LogSource::Game, Action::Gamelog) | (LogSource::Umm, Action::Logtail)
            ));
        }
    }
}
