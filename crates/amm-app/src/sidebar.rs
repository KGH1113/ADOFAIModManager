use crate::{
    pages::Page,
    shell::Shell,
    ui::{theme::*, *},
};
use gpui::{prelude::*, *};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Launch {
    pub popover: bool,
    pub confirm: bool,
    hovered: bool,
}
impl Launch {
    pub fn dismiss(&mut self) {
        self.popover = false;
        self.confirm = false;
    }
}

impl Shell {
    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let mut bar = column()
            .flex_shrink_0()
            .w(u(SIDEBAR_WIDTH))
            .h_full()
            .pt(u(if self.compact { 42. } else { 52. }))
            .pb(u(22.))
            .px(u(12.))
            .gap(u(4.))
            .bg(rgb(SIDEBAR))
            .border_r_1()
            .border_color(rgba(BORDER));
        for (idx, (page, label, glyph)) in Page::ALL.into_iter().enumerate() {
            let selected = page == self.page;
            let fg = if selected { PRIMARY_TEXT } else { MUTED };
            bar = bar.child(
                row()
                    .id(("nav", idx))
                    .cursor_pointer()
                    .h(u(40.))
                    .gap(u(10.))
                    .px(u(12.))
                    .rounded(u(CONTROL_RADIUS))
                    .text_color(rgb(fg))
                    .when_else(
                        selected,
                        |e| e.bg(rgb(PRIMARY)).font_weight(FontWeight::SEMIBOLD),
                        |e| {
                            e.hover(|s| s.bg(rgb(ACCENT)).text_color(rgb(FOREGROUND)))
                                .font_weight(FontWeight::MEDIUM)
                        },
                    )
                    .child(icon(glyph, 19., fg))
                    .child(self.t(label))
                    .on_click(cx.listener(move |s, _, _, cx| s.navigate(page, cx))),
            );
        }
        bar = bar.child(div().flex_1());
        if self
            .installation
            .manager
            .launch_button(self.locked())
            .visible
        {
            bar = bar.child(self.launch_button(cx));
        }
        bar.child(div().ml(u(8.)).mt(u(8.)).child(icon_button(
            "app-settings",
            "settings",
            self.t("settings.title"),
            true,
            cx.listener(|s, _, _, cx| {
                s.settings_open = true;
                cx.notify();
            }),
        )))
    }
    fn launch_button(&self, cx: &mut Context<Self>) -> Div {
        let status = self.launch_status();
        let ready = status == "ready";
        let running = status == "running";
        let locked = matches!(status, "busy" | "locked");
        let mut container = column().gap(u(8.));
        if ready && self.option_warning() {
            let title = self.t(if self.unknown() {
                "launch.button.note.unknownTitle"
            } else {
                "launch.button.note.noOptionTitle"
            });
            container = container.child(
                row()
                    .id("launch-warning")
                    .p(u(4.))
                    .cursor_pointer()
                    .gap(u(7.))
                    .rounded(u(8.))
                    .text_size(u(12.))
                    .line_height(u(18.))
                    .text_color(rgb(WARNING))
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(|s| s.bg(rgba(0xf6bb5614)))
                    .child(icon("alert", 16., WARNING))
                    .child(div().flex_1().child(title))
                    .child(icon("right", 16., WARNING))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.launch.popover = !s.launch.popover;
                        cx.notify()
                    })),
            );
        }
        let glyph = if running {
            "rhythm"
        } else if locked {
            "clock"
        } else if !ready {
            "loading"
        } else {
            "play"
        };
        let mut circle = row()
            .relative()
            .flex_shrink_0()
            .justify_center()
            .size(u(30.))
            .rounded_full()
            .bg(rgb(if locked { MUTED } else { PRIMARY }))
            .when_else(
                glyph == "loading",
                |e| {
                    e.child(crate::pages::installation::spinner(
                        "game-start",
                        18.,
                        PRIMARY_TEXT,
                    ))
                },
                |e| e.child(icon(glyph, 18., PRIMARY_TEXT)),
            );
        if self.launch.hovered && ready {
            circle = circle.child(
                div()
                    .absolute()
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(PRIMARY))
                    .with_animation(
                        "beat",
                        Animation::new(Duration::from_millis(1200)).repeat(),
                        |e, t| {
                            let t = (t / 0.7).min(1.);
                            e.inset(u(-10.5 * t)).opacity(0.6 * (1. - t))
                        },
                    ),
            );
        }
        let title = self.t(if running {
            "launch.button.running"
        } else {
            "launch.button.title"
        });
        let subtitle = self.t(&format!("launch.button.sub.{status}"));
        container.child(
            row()
                .id("launch")
                .min_h(u(59.))
                .gap(u(8.))
                .px(u(9.))
                .py(u(9.))
                .rounded(u(12.))
                .border_1()
                .border_color(if locked {
                    rgba(BORDER)
                } else {
                    rgba(0x7ccf003d)
                })
                .bg(rgb(if locked { CARD } else { 0x20241e }))
                .child(circle)
                .child(
                    column()
                        .min_w_0()
                        .flex_1()
                        .child(heading(title, 14.))
                        .child(
                            muted(subtitle)
                                .text_size(u(12.))
                                .line_height(u(16.8))
                                .when(running, |e| e.text_color(rgb(BRAND_TEXT))),
                        ),
                )
                .when(ready, |e| {
                    e.cursor_pointer()
                        .hover(|s| s.bg(rgb(0x272d23)))
                        .on_hover(cx.listener(|s, over, _, cx| {
                            s.launch.hovered = *over;
                            cx.notify()
                        }))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.launch.popover = false;
                            if s.option_warning() {
                                s.launch.confirm = true;
                                cx.notify()
                            } else {
                                s.start_launch(cx)
                            }
                        }))
                }),
        )
    }
    pub(crate) fn launch_note(&self, cx: &mut Context<Self>) -> Div {
        let (title, body) = if self.unknown() {
            (
                "launch.button.note.unknownTitle",
                "launch.button.note.unknownBody",
            )
        } else {
            (
                "launch.button.note.noOptionTitle",
                "launch.button.note.noOptionBody",
            )
        };
        popover()
            .absolute()
            .left(u(214.))
            .bottom(u(137.))
            .w(u(260.))
            .gap(u(4.))
            .child(heading(self.t(title), 13.).text_color(rgb(WARNING)))
            .child(muted(self.t(body)).text_size(u(12.5)))
            .on_mouse_down_out(cx.listener(|s, event: &MouseDownEvent, window, cx| {
                let scale = window.rem_size() / 16.;
                let from_bottom = window.viewport_size().height - event.position.y;
                if event.position.x > scale * SIDEBAR_WIDTH
                    || from_bottom < scale * 134.
                    || from_bottom > scale * 166.
                {
                    s.launch.popover = false;
                    cx.notify();
                }
            }))
    }
}
