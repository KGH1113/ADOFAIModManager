//! The 28px strip every page leaves above its toolbar.
use crate::{
    platform::window::WINDOWS_TITLEBAR,
    store::Store,
    ui::{icon, row, theme::*},
    views::{app_update, onboarding},
};
use gpui::{prelude::*, *};

pub(super) fn render(s: &Store, cx: &Context<Store>) -> Div {
    let blocking = app_update::holds_window(s);
    let actions = !blocking && !s.modal_open() && !onboarding::error_open(s);
    let mut bar = row()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(u(28.))
        .justify_end();

    if WINDOWS_TITLEBAR {
        bar = bar.child(drag_region());
    } else {
        if s.app.onboarding.open && !blocking {
            bar = bar.right(u(84.));
        }
        #[cfg(target_os = "macos")]
        if actions || blocking {
            bar = bar.child(
                div()
                    .flex_1()
                    .h_full()
                    .on_mouse_down(MouseButton::Left, |_, w, _| {
                        crate::platform::window::move_window(w)
                    }),
            );
        }
    }
    if actions {
        bar = bar.children(app_update::banner(s, cx));
    }
    if WINDOWS_TITLEBAR {
        if actions && s.app.onboarding.open {
            bar = bar
                .child(div().mx(u(6.)).child(onboarding::language(s, cx)))
                .child(div().h(u(14.)).w(px(1.)).bg(rgba(BORDER)));
        }
        bar = bar
            .child(
                control(WindowControlArea::Min, ACCENT)
                    .child(div().w(u(10.)).h(px(1.)).bg(rgb(FOREGROUND))),
            )
            .child(
                control(WindowControlArea::Close, 0xc42b1c).child(icon("close", 20., FOREGROUND)),
            );
    }
    bar
}

fn drag_region() -> Div {
    // Keep the top edge available for resizing. Only this region reports HTCAPTION,
    // so dragging never competes with the update action or the window buttons.
    div().flex_1().h_full().pt(px(4.)).child(
        div()
            .size_full()
            .occlude()
            .window_control_area(WindowControlArea::Drag),
    )
}

fn control(area: WindowControlArea, hover: u32) -> Div {
    // GPUI maps these to the Windows non-client buttons and handles release.
    row()
        .flex_shrink_0()
        .w(u(46.))
        .h_full()
        .justify_center()
        .occlude()
        .window_control_area(area)
        .hover(move |style| style.bg(rgb(hover)))
}
