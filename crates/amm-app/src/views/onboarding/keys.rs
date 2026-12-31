use super::*;
#[cfg(target_os = "macos")]
use model::editor::physical_key;
use model::{
    editor::{BoardView, code},
    keys::{self as binding, STYLES, SlotGuide},
};

#[path = "hands.rs"]
mod hands;

/// What only the window needs for the key editor: the hands and the keycaps' tweens.
#[derive(Default)]
pub(super) struct Motion {
    hands: hands::Motion,
    shortcut_caps: [motion::Tween; 4],
    hover_caps: [motion::Tween; 16],
    selected_caps: [motion::Tween; 16],
    /// When a key was last selected: its marker pulses.
    pub(super) pulse: Option<Instant>,
}

impl Motion {
    pub(super) fn release_images(&mut self, window: &mut Window) {
        self.hands.release(window);
    }
}

// GPUI normalizes modifier sides and keyboard layouts. Read only the
// currently dispatched key event, and only while a binding is armed.
#[cfg(target_os = "macos")]
fn virtual_key() -> Option<u16> {
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_app_kit::{NSEvent, NSEventType};
    // SAFETY: GPUI dispatches on the main thread. AppKit owns the singleton
    // and its current event for the duration of the synchronous callback.
    let event = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let event: *const NSEvent = msg_send![app, currentEvent];
        event.as_ref()?
    };
    matches!(
        event.r#type(),
        NSEventType::KeyDown | NSEventType::FlagsChanged
    )
    .then(|| event.keyCode())
}

/// The physical key of a key press as a DOM code. On macOS it comes from the key's position, so
/// the layout does not matter.
pub(super) fn physical(key: &str) -> String {
    #[cfg(target_os = "macos")]
    return virtual_key()
        .and_then(physical_key)
        .unwrap_or_else(|| code(key));
    #[cfg(not(target_os = "macos"))]
    code(key)
}

/// A modifier key went down. While a slot waits for a key, the modifier is the key.
pub(crate) fn modifiers(
    s: &mut Store,
    e: &ModifiersChangedEvent,
    _: &mut Window,
    cx: &mut Context<Store>,
) {
    if !s.app.onboarding.open || s.app.onboarding.keys.selected.is_none() {
        return;
    }
    let m = e.modifiers;
    #[cfg(target_os = "macos")]
    let name = match virtual_key() {
        Some(0x36) if m.platform => "MetaRight",
        Some(0x37) if m.platform => "MetaLeft",
        Some(0x38) if m.shift => "ShiftLeft",
        Some(0x39) => "CapsLock",
        Some(0x3a) if m.alt => "AltLeft",
        Some(0x3b) if m.control => "ControlLeft",
        Some(0x3c) if m.shift => "ShiftRight",
        Some(0x3d) if m.alt => "AltRight",
        Some(0x3e) if m.control => "ControlRight",
        _ => return,
    };
    #[cfg(not(target_os = "macos"))]
    let name = if m.shift {
        "ShiftLeft"
    } else if m.control {
        "ControlLeft"
    } else if m.alt {
        "AltLeft"
    } else if m.platform {
        "MetaLeft"
    } else if e.capslock.on {
        "CapsLock"
    } else {
        return;
    };
    s.dispatch(Action::Onboarding(Guide::Modifier(name)), cx)
}
fn retry(s: &Store, cx: &Context<Store>) -> impl IntoElement {
    button(
        "key-retry",
        Variant::Secondary,
        ButtonSize::Small,
        None,
        s.t("onboarding.keys.retry"),
        !s.locked(),
        cx.listener(|s, _, _, cx| s.dispatch(Action::Onboarding(Guide::LoadKeys), cx)),
    )
}

pub(super) fn shortcut(
    s: &mut Store,
    g: &Installation,
    a: Area,
    w: &mut Window,
    cx: &mut Context<Store>,
) -> AnyElement {
    let width = a.w.min(1120.);
    let left = (width - 36.) * 0.625;
    let (video, time) = media::clip(s, "modSettings", w, cx);
    let ed = &ob(s).keys;
    let editing = !s.locked() && !g.game_running && ed.shortcut.is_some() && !ed.failed;
    let listening = ed.recording;
    let current = ed.shortcut.clone().unwrap_or_default();
    let labels = current.labels();
    let mut caps =
        row()
            .id("shortcut")
            .group("shortcut")
            .p(u(4.))
            .gap(u(if labels.len() > 3 { 7. } else { 14. }))
            .justify_center()
            .h(u(67.))
            .flex_shrink_0()
            .when(editing, |el| {
                el.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                    s.dispatch(Action::Onboarding(Guide::ToggleRecording), cx)
                }))
            })
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                if s.app.onboarding.keys.recording {
                    s.dispatch(Action::Onboarding(Guide::StopRecording), cx)
                }
            }));
    for (i, &label) in labels.iter().enumerate() {
        let pressed = binding::shortcut_pressed(time, listening, i + 1 < labels.len());
        let tint = s.view.onboarding.keys.shortcut_caps[i].sample(
            pressed,
            100.,
            s.view.onboarding.reduced,
            w,
        );
        if i > 0 {
            caps = caps.child(muted("+").text_size(u(18.)))
        }
        caps = caps.child(
            row()
                .relative()
                .px(u(if labels.len() > 3 { 9. } else { 18. }))
                .h(u(59.))
                .rounded(u(10.))
                .border_1()
                .border_b(u(5.))
                .border_color(rgba(BORDER))
                .bg(rgb(CARD))
                .text_size(u(if labels.len() > 3 { 17. } else { 22. }))
                .line_height(u(32.))
                .when(editing, |el| {
                    el.group_hover("shortcut", |st| st.border_color(rgb(PRIMARY)))
                })
                .when(listening || pressed, |el| el.border_color(rgb(PRIMARY)))
                .bg(motion::mix(rgb(CARD), rgb(PRIMARY), tint))
                .text_color(motion::mix(rgb(FOREGROUND), rgb(PRIMARY_TEXT), tint))
                .when(pressed, |el| el.top(u(4.)))
                .child(label.to_owned()),
        );
    }
    let key = if g.game_running {
        "onboarding.umm.quitGame"
    } else if ed.failed {
        "onboarding.shortcut.loadFailed"
    } else if ed.loading {
        "onboarding.shortcut.loading"
    } else if listening {
        ed.notice.unwrap_or("onboarding.shortcut.listening")
    } else {
        ed.notice.unwrap_or("onboarding.shortcut.hint")
    };
    let max_h = if s.app.ui.compact {
        a.height - 280.
    } else {
        a.h - 125.
    } - if ed.failed { 36. } else { 0. };
    let movie_h = (left * 9. / 16.).min(max_h);
    let demo = column()
        .w(u(left))
        .flex_shrink_0()
        .h(u(movie_h + 119. + if ed.failed { 36. } else { 0. }))
        .items_center()
        .child(media::panel(left, movie_h).flex_shrink_0().child(video))
        .child(caps.mt(u(20.)))
        .child(
            muted(s.t(key))
                .w_full()
                .line_height(u(18.))
                .text_center()
                .text_size(u(12.))
                .mt(u(14.)),
        )
        .when(ed.failed, |el| el.child(retry(s, cx)));
    // Balance the shorter Korean words as a group when the title wraps.
    let mut title = s.t("onboarding.modSettings.title");
    let title_size = a.title.min(32.);
    if s.app.settings.locale.language() == "ko" && width - left - 36. < title_size * 11.7 {
        let midpoint = title.chars().count() / 2;
        if let Some((_, index)) = title
            .char_indices()
            .enumerate()
            .filter(|(_, (_, ch))| *ch == ' ')
            .map(|(position, (index, _))| (position.abs_diff(midpoint), index))
            .min()
        {
            title.replace_range(index..index + 1, "\n");
        }
    }
    let copy = column()
        .w(u(width - left - 36.))
        .min_w_0()
        .gap(u(if s.app.ui.compact { 14. } else { 24. }))
        .child(
            column()
                .child(eyebrow(s.t("onboarding.modSettings.eyebrow")))
                .child(heading(title, title_size).mt(u(8.)))
                .child(
                    muted(s.app.settings.locale.format(
                        "onboarding.modSettings.description",
                        &[("shortcut", &labels.join(" + "))],
                    ))
                    .mt(u(8.))
                    .line_height(u(22.)),
                ),
        )
        .child(
            muted(s.t("onboarding.modSettings.configure"))
                .text_size(u(14.))
                .line_height(u(24.)),
        )
        .child(advance(
            s,
            cx,
            "onboarding.modSettings.understand",
            Event::Next,
            Variant::Primary,
        ));
    row()
        .w(u(width))
        .gap(u(36.))
        .child(demo)
        .child(copy)
        .into_any_element()
}

fn hand_area(h: f32) -> f32 {
    if h <= 700. {
        (h - 420.).clamp(140., 190.)
    } else if h <= 740. {
        190.
    } else {
        220.
    }
}
fn key_size(width: f32, height: f32, room: f32, layout: &binding::Layout) -> f32 {
    let board_width = (width - if height <= 700. { 144. } else { 264. }).min(720.);
    let unit = layout.keys[0].height as f32;
    (width * 0.06)
        .min(height * 0.085)
        .clamp(52., 72.)
        .min(board_width * unit / layout.width as f32)
        .min(room * unit / layout.height as f32)
}
fn styles(
    s: &Store,
    b: &BoardView,
    a: Area,
    note: bool,
    disabled: bool,
    cx: &Context<Store>,
) -> Div {
    let c = s.app.ui.compact;
    let top = (a.h - if c { 258. } else { 288. }) / 2.;
    column()
        .absolute()
        .left_0()
        .top(u(top))
        .w(u(if c { 76. } else { 84. }))
        .gap(u(8.))
        .child(
            muted(s.t("onboarding.keys.style"))
                .text_center()
                .text_size(u(11.))
                .line_height(u(17.)),
        )
        .child(
            column()
                .p(u(4.))
                .gap(u(6.))
                .rounded(u(12.))
                .border_1()
                .border_color(rgba(INPUT))
                .bg(rgb(CARD))
                .children(STYLES.into_iter().map(|style| {
                    let active = b.style == style;
                    let n = style as u8;
                    row()
                        .id(("key-style", n as usize))
                        .h(u(if c { 40. } else { 46. }))
                        .justify_center()
                        .text_size(u(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if active { BRAND_TEXT } else { MUTED }))
                        .rounded(u(8.))
                        .border_1()
                        .border_color(rgba(if active { 0xb8e48044 } else { 0 }))
                        .when(active, |el| el.bg(rgb(0x22291c)))
                        .when_else(
                            !disabled,
                            |el| {
                                el.cursor_pointer().hover(|st| st.bg(rgb(ACCENT))).on_click(
                                    cx.listener(move |s, _, _, cx| {
                                        s.dispatch(
                                            Action::Onboarding(Guide::ChooseStyle(style)),
                                            cx,
                                        )
                                    }),
                                )
                            },
                            |el| el.opacity(0.55),
                        )
                        .child(if note {
                            format!("{n}K")
                        } else {
                            format!("Key{n}")
                        })
                })),
        )
}
fn board(
    s: &Store,
    b: &BoardView,
    unit: f32,
    disabled: bool,
    w: &Window,
    cx: &Context<Store>,
) -> Div {
    let layout = &b.layout;
    let scale = unit / layout.keys[0].height as f32;
    let width = scale * layout.width as f32;
    let pulse = if let Some(at) = s.view.onboarding.keys.pulse
        && b.active.is_some()
        && !s.view.onboarding.reduced
    {
        w.request_animation_frame();
        0.725 - 0.275 * (at.elapsed().as_secs_f32() * std::f32::consts::PI / 0.95).cos()
    } else {
        1.
    };
    div()
        .relative()
        .w(u(width))
        .h(u(scale * layout.height as f32))
        .children(layout.keys.iter().map(|key| {
            let slot = key.slot;
            let selected = ob(s).keys.selected == Some(slot);
            let hover = b.hovered == Some(slot);
            let label = b.labels[slot].clone();
            let font = if label.len() > 7 {
                (width * 0.02).clamp(9., 12.)
            } else {
                (width * 0.03).clamp(13., 18.)
            };
            let reduced = s.view.onboarding.reduced;
            let caps = &s.view.onboarding.keys;
            let raised = caps.hover_caps[slot].sample(hover && !selected, 150., reduced, w);
            let lowered = caps.selected_caps[slot].sample(selected, 150., reduced, w);
            let delta = if reduced { 0. } else { 2. * (lowered - raised) };
            let border = motion::mix(rgba(INPUT), rgba(0xb8e48066), raised);
            let background = motion::mix(rgb(CARD), rgb(ACCENT), raised);
            row()
                .id(("key-slot", slot))
                .absolute()
                .justify_center()
                .left(u(key.x as f32 * scale))
                .top(u(key.y as f32 * scale + delta))
                .w(u(key.width as f32 * scale))
                .h(u(key.height as f32 * scale))
                .rounded(u((width * 0.014).clamp(6., 9.)))
                .border_1()
                .border_b(u(3.))
                .border_color(motion::mix(border, rgb(PRIMARY), lowered))
                .bg(motion::mix(background, rgb(0x22291c), lowered))
                .text_size(u(font))
                .line_height(u(font * 1.15))
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().text_center().max_w_full().child(label))
                .when(selected, |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(u((width * 0.012).clamp(4., 8.)))
                            .left(u(key.width as f32 * scale / 2. - 3.))
                            .rounded_full()
                            .size(u(4.))
                            .bg(rgb(PRIMARY))
                            .opacity(pulse),
                    )
                })
                .when_else(
                    !disabled,
                    |el| {
                        el.cursor_pointer()
                            .on_hover(cx.listener(move |s, inside: &bool, _, cx| {
                                let inside = *inside;
                                s.dispatch(Action::Onboarding(Guide::HoverKey { slot, inside }), cx)
                            }))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.view.onboarding.keys.pulse = Some(Instant::now());
                                s.dispatch(Action::Onboarding(Guide::SelectKey(slot)), cx)
                            }))
                            .when(selected, |el| {
                                el.on_mouse_down_out(cx.listener(|s, _, _, cx| {
                                    s.dispatch(Action::Onboarding(Guide::BlurKeys), cx)
                                }))
                            })
                    },
                    |el| el.opacity(0.55),
                )
        }))
}
fn actions(s: &Store, g: &Installation, b: &BoardView, cx: &Context<Store>) -> Div {
    let msg = if g.game_running {
        s.t("onboarding.umm.quitGame")
    } else if b.failed {
        s.t("onboarding.keys.saveFailed")
    } else if let Some((key, ref value)) = b.message {
        s.app
            .settings
            .locale
            .format(key, &[("name", value.as_deref().unwrap_or_default())])
    } else if let Some(slot) = b.active {
        s.app.settings.locale.format(
            "onboarding.keys.listening",
            &[("finger", &s.t(&slot.label_key()))],
        )
    } else {
        String::new()
    };
    row()
        .gap(u(9.))
        .flex_shrink_0()
        .pt(u(if s.app.ui.compact { 0. } else { 6. }))
        .child(
            row()
                .flex_1()
                .gap(u(8.))
                .child(muted(msg).text_color(rgb(if g.game_running || b.failed {
                    WARNING
                } else {
                    MUTED
                })))
                .when(b.active.is_some(), |el| {
                    el.child(
                        button(
                            "cancel-key",
                            Variant::Ghost,
                            ButtonSize::Small,
                            None,
                            s.t("common.cancel"),
                            true,
                            cx.listener(|s, _, _, cx| {
                                s.dispatch(Action::Onboarding(Guide::BlurKeys), cx)
                            }),
                        )
                        .child(muted("Esc").text_size(u(10.))),
                    )
                }),
        )
        .child(button(
            "skip-bind",
            Variant::Ghost,
            ButtonSize::Normal,
            None,
            s.t("onboarding.skip"),
            !s.locked(),
            cx.listener(|s, _, _, cx| send(s, Event::Next, cx)),
        ))
        .child(
            button(
                "save-bind",
                Variant::Primary,
                ButtonSize::Normal,
                s.locked().then_some("loading"),
                s.t("onboarding.keys.save"),
                !s.locked() && !g.game_running && b.complete,
                cx.listener(|s, _, _, cx| s.dispatch(Action::Onboarding(Guide::SaveKeys), cx)),
            )
            .child(icon("right", 18., PRIMARY_TEXT)),
        )
}
pub(super) fn render(
    s: &mut Store,
    g: &Installation,
    a: Area,
    w: &Window,
    cx: &mut Context<Store>,
) -> AnyElement {
    let note = ob(s).flow.step == Step::ElementKeys;
    let c = s.app.ui.compact;
    let disabled = g.game_running || s.locked();
    let ed = &ob(s).keys;
    let title = row()
        .justify_center()
        .gap(u(6.))
        .when(note, |e| {
            e.child(img("onboarding/element/note-icon.png").size(u(16.)))
        })
        .child(eyebrow(if note {
            "ElementNote"
        } else {
            Mod::Jrp.info().name
        }));
    let view = column()
        .relative()
        .size_full()
        .pl(u(if c { 88. } else { 96. }))
        .pr(u(if c { 0. } else { 96. }))
        .child(title)
        .child(
            heading(s.t("onboarding.keys.title"), a.title)
                .mt(u(3.))
                .mb(u(6.))
                .text_center(),
        )
        .child(
            muted(s.t("onboarding.keys.description"))
                .text_size(u(14.))
                .text_center()
                .mb(u(if c { 8. } else { 14. })),
        );
    let Some(b) = ed.board(note) else {
        let label = if !ed.failed {
            "onboarding.keys.loading"
        } else if note {
            "onboarding.keys.noteLoadFailed"
        } else {
            "onboarding.keys.loadFailed"
        };
        return view
            .child(
                column()
                    .items_center()
                    .justify_center()
                    .h(u(330.))
                    .gap(u(18.))
                    .child(icon(
                        if ed.failed { "keyboard" } else { "loading" },
                        24.,
                        MUTED,
                    ))
                    .child(muted(s.t(label)))
                    .when(ed.failed, |el| el.child(retry(s, cx)))
                    .child(button(
                        "skip-unavailable",
                        Variant::Ghost,
                        ButtonSize::Normal,
                        None,
                        s.t("onboarding.skip"),
                        !s.locked(),
                        cx.listener(|s, _, _, cx| send(s, Event::Next, cx)),
                    )),
            )
            .into_any_element();
    };
    let hand_h = hand_area(a.height);
    let room = a.h - hand_h - if c { 145. } else { 170. };
    let size = key_size(
        a.w + if c || a.w <= 844. { 56. } else { 72. },
        a.height,
        room,
        &b.layout,
    );
    view.child(styles(s, &b, a, note, disabled, cx))
        .child(
            row()
                .justify_center()
                .flex_1()
                .min_h_0()
                .child(board(s, &b, size, disabled, w, cx)),
        )
        .child(hands::render(s, hand_h, b.active, b.hover, w))
        .child(actions(s, g, &b, cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{binding::STYLES, hand_area, key_size};
    use amm_domain::onboarding::element;
    use amm_domain::onboarding::keys as binding;

    #[test]
    fn key_sizes_respect_window_and_hand_bounds() {
        assert_eq!(hand_area(560.), 140.);
        for style in STYLES {
            for layout in [binding::layout(style), element::layout(style)] {
                let size = key_size(900., 560., 149., &layout);
                assert!((52.0..=72.).contains(&size));
                assert!(key_size(900., 560., 36., &layout) <= 36.);
                assert!(key_size(1800., 1200., 400., &layout) <= 72.);
            }
        }
    }
}
