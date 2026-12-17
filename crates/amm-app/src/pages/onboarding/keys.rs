use super::*;
use amm_effects::engine::{Action, EngineRequest};
use model::{
    element::{self, ElementKeys},
    keys::{
        self as binding, Board, KeyBindings, KeyEditor, KeyViewerStyle as Style, STYLES, SlotGuide,
        UmmShortcut,
    },
};
use std::sync::Arc;

#[path = "hands.rs"]
mod hands;

#[derive(Default)]
pub(super) struct Editor {
    pub read: Option<Task<()>>,
    pub failed: bool,
    pub jrp: Option<KeyEditor>,
    pub note: Option<KeyEditor<ElementKeys>>,
    pub shortcut: Option<UmmShortcut>,
    pub recording: bool,
    pub notice: Option<&'static str>,
    pub selected: Option<usize>,
    path: Option<String>,
    hands: hands::Motion,
    shortcut_caps: [motion::Tween; 4],
    hover_caps: [motion::Tween; 16],
    selected_caps: [motion::Tween; 16],
    pulse: Option<Instant>,
}
impl Editor {
    pub fn blur(&mut self) {
        self.recording = false;
        self.selected = None;
        if let Some(j) = &mut self.jrp {
            j.cancel();
            j.hovered = None
        }
        if let Some(n) = &mut self.note {
            n.cancel();
            n.hovered = None
        }
    }
    fn choose(&mut self, step: Step, style: Style) {
        self.selected = None;
        if step == Step::KeyBindings {
            if let Some(j) = &mut self.jrp {
                j.style(style)
            }
        } else if let Some(n) = &mut self.note {
            n.style(style)
        }
    }
    pub fn select(&mut self, step: Step, slot: usize) {
        self.pulse = Some(Instant::now());
        self.selected = Some(slot);
        if step == Step::KeyBindings {
            if let Some(j) = &mut self.jrp {
                j.select(slot)
            }
        } else if let Some(n) = &mut self.note {
            n.select(slot)
        }
    }
    pub fn bind(&mut self, step: Step, code: &str, platform: Platform) {
        let active = if step == Step::KeyBindings {
            let Some(j) = &mut self.jrp else { return };
            j.capture(code, false, platform);
            j.active()
        } else {
            let Some(n) = &mut self.note else { return };
            n.capture(code, false, platform);
            n.active()
        };
        if active.is_none() {
            self.selected = None
        }
    }
}

enum Data {
    Shortcut(UmmShortcut),
    Jrp(KeyBindings),
    Note(ElementKeys),
}
fn read_note() -> Result<element::SavedKeys, String> {
    let keys = amm_effects::storage::element_note::element_note_keys()?;
    Ok(element::SavedKeys {
        tab: keys.tab,
        layouts: keys.layouts,
    })
}
async fn read(
    runtime: Arc<amm_effects::Runtime>,
    step: Step,
    path: Option<String>,
) -> Result<Data, String> {
    if step == Step::ElementKeys {
        return read_note().map(|v| Data::Note(v.merged()));
    }
    let mut req = EngineRequest::only(if step == Step::KeyBindings {
        Action::Jrpkeys
    } else {
        Action::Ummshortcut
    });
    req.game_path = Some(path.ok_or("choose_game")?);
    let reply = batch::engine(&runtime, req).await?;
    if step == Step::KeyBindings {
        reply
            .key_bindings
            .map(Data::Jrp)
            .ok_or_else(|| "engine_invalid_response".into())
    } else {
        reply
            .umm_shortcut
            .map(Data::Shortcut)
            .ok_or_else(|| "engine_invalid_response".into())
    }
}
pub(super) fn load(s: &mut Shell, cx: &mut Context<Shell>) {
    let step = s.onboarding.flow.step;
    let path = s.game_path().map(str::to_owned);
    let editor = &mut s.onboarding.keys;
    editor.notice = None;
    editor.failed = false;
    if editor.path != path {
        editor.jrp = None;
        editor.shortcut = None
    }
    editor.path = path.clone();
    #[cfg(debug_assertions)]
    if s.preview {
        preview::open_keys(editor, step);
        cx.notify();
        return;
    }
    s.onboarding.keys.read = Some(s.read_async(
        cx,
        read(s.backend.clone(), step, path),
        move |s, result, _| {
            let editor = &mut s.onboarding.keys;
            editor.read = None;
            editor.failed = result.is_err();
            match result {
                Ok(Data::Shortcut(k)) => editor.shortcut = Some(k),
                Ok(Data::Jrp(k)) => editor.jrp = Some(KeyEditor::open(k, editor.jrp.as_ref())),
                Ok(Data::Note(k)) => editor.note = Some(KeyEditor::open(k, editor.note.as_ref())),
                Err(e) => eprintln!("Onboarding keys: {e}"),
            }
        },
    ));
    cx.notify()
}
pub(super) fn seed(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview {
        send(s, Event::Next, cx);
        return;
    }
    s.operate(
        "onboarding.keys.saving",
        cx,
        async {
            if let Some((tab, keys, foot)) = read_note()?.seed() {
                amm_effects::storage::element_note::save_element_note_keys(
                    tab.into(),
                    keys,
                    Some(foot.into()),
                )?;
            }
            Ok(())
        },
        |s, result, cx| {
            if let Err(e) = result {
                eprintln!("ElementNote initial viewer: {e}")
            }
            send(s, Event::Next, cx)
        },
    );
}

fn save(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.locked() || s.app.game.game_running() {
        return;
    }
    let step = s.onboarding.flow.step;
    let path = s.game_path().map(str::to_owned);
    let ed = &mut s.onboarding.keys;
    ed.selected = None;
    if s.preview {
        send(s, Event::Next, cx);
        return;
    }
    if step == Step::ElementKeys {
        let Some((tab, keys)) = ed.note.as_mut().and_then(KeyEditor::save_hand) else {
            return;
        };
        s.operate(
            "onboarding.keys.saving",
            cx,
            async move {
                amm_effects::storage::element_note::save_element_note_keys(tab.into(), keys, None)
            },
            |s, result, cx| {
                if result.is_ok() {
                    s.onboarding.keys.note = None;
                    send(s, Event::Next, cx)
                } else if let Some(ed) = &mut s.onboarding.keys.note {
                    ed.save_failed = true
                }
            },
        );
    } else {
        let Some(path) = path.filter(|p| Some(p) == ed.path.as_ref()) else {
            return;
        };
        let Some(req) = ed.jrp.as_mut().and_then(|j| j.save_request(&path)) else {
            return;
        };
        let runtime = s.backend.clone();
        s.operate(
            "onboarding.keys.saving",
            cx,
            async move {
                batch::engine(
                    &runtime,
                    serde_json::from_value(req).map_err(|e| e.to_string())?,
                )
                .await
            },
            |s, result, cx| {
                if result.is_ok() {
                    s.onboarding.keys.jrp = None;
                    send(s, Event::Next, cx)
                } else if let Some(ed) = &mut s.onboarding.keys.jrp {
                    ed.save_failed = true
                }
            },
        );
    }
}
fn save_shortcut(s: &mut Shell, k: UmmShortcut, cx: &mut Context<Shell>) {
    s.onboarding.keys.recording = false;
    s.onboarding.keys.notice = None;
    if s.preview {
        s.onboarding.keys.shortcut = Some(k);
        s.onboarding.keys.notice = Some("onboarding.shortcut.saved");
        return;
    }
    let Some(path) = s
        .game_path()
        .filter(|p| Some(*p) == s.onboarding.keys.path.as_deref())
    else {
        return;
    };
    let req = k.save_request(path);
    let runtime = s.backend.clone();
    s.operate(
        "onboarding.shortcut.saving",
        cx,
        async move {
            batch::engine(
                &runtime,
                serde_json::from_value(req).map_err(|e| e.to_string())?,
            )
            .await
        },
        |s, result, _| {
            s.onboarding.keys.notice = Some(if let Ok(reply) = result {
                s.onboarding.keys.shortcut = reply.umm_shortcut;
                "onboarding.shortcut.saved"
            } else {
                "onboarding.shortcut.failed"
            });
        },
    );
}

/// GPUI uses lowercase key names, the shared model expects DOM physical codes.
fn code(key: &str) -> String {
    if key.len() == 1 {
        let ch = key.as_bytes()[0];
        if ch.is_ascii_alphabetic() {
            return format!("Key{}", (ch as char).to_ascii_uppercase());
        }
        if ch.is_ascii_digit() {
            return format!("Digit{key}");
        }
        if let Some(d) = ")!@#$%^&*(".find(key) {
            return format!("Digit{d}");
        }
    }
    if let Some(n) = key.strip_prefix('f').filter(|n| n.parse::<u8>().is_ok()) {
        return format!("F{n}");
    }
    if let Some(n) = key.strip_prefix("numpad") {
        return format!("Numpad{n}");
    }
    match key {
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "escape" => "Escape",
        "enter" | "return" => "Enter",
        "tab" => "Tab",
        "space" | " " => "Space",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "insert" => "Insert",
        "pause" => "Pause",
        "capslock" => "CapsLock",
        "scrolllock" => "ScrollLock",
        "numlock" => "NumLock",
        "printscreen" => "PrintScreen",
        "contextmenu" => "ContextMenu",
        "-" | "_" => "Minus",
        "=" | "+" => "Equal",
        "[" | "{" => "BracketLeft",
        "]" | "}" => "BracketRight",
        ";" | ":" => "Semicolon",
        "'" | "\"" => "Quote",
        "\\" | "|" => "Backslash",
        "/" | "?" => "Slash",
        "," | "<" => "Comma",
        "." | ">" => "Period",
        "~" => "Backquote",
        _ if key.as_bytes() == [96] => "Backquote",
        _ => key,
    }
    .into()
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

#[cfg(target_os = "macos")]
fn physical_key(vk: u16) -> Option<String> {
    // ANSI key positions from HIToolbox/Events.h, in virtual-key order.
    let row = match vk {
        0x00..=0x23 => "asdfhgzxcv bqweryt123465=97-80]ou[ip",
        0x25..=0x2f => "lj'k;\\,/nm.",
        0x32 => return Some("Backquote".into()),
        0x41 => return Some("NumpadDecimal".into()),
        0x43 => return Some("NumpadMultiply".into()),
        0x45 => return Some("NumpadAdd".into()),
        0x47 => return Some("NumLock".into()),
        0x4b => return Some("NumpadDivide".into()),
        0x4c => return Some("NumpadEnter".into()),
        0x4e => return Some("NumpadSubtract".into()),
        0x51 => return Some("NumpadEqual".into()),
        0x52..=0x59 => return Some(format!("Numpad{}", vk - 0x52)),
        0x5b..=0x5c => return Some(format!("Numpad{}", vk - 0x53)),
        _ => return None,
    };
    let pos = vk.saturating_sub(if vk < 0x25 { 0 } else { 0x25 }) as usize;
    let key = row.get(pos..pos + 1)?;
    (key != " ").then(|| code(key))
}

pub(crate) fn modifiers(
    s: &mut Shell,
    e: &ModifiersChangedEvent,
    _: &mut Window,
    cx: &mut Context<Shell>,
) {
    if !s.onboarding_open
        || s.modal_open()
        || crate::views::app_update::holds_window(s)
        || s.locked()
        || s.onboarding.keys.selected.is_none()
        || s.app.game.game_running()
    {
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
    let p = platform(s);
    s.onboarding.keys.bind(s.onboarding.flow.step, name, p);
    cx.notify()
}
pub(super) fn capture(s: &mut Shell, e: &KeyDownEvent, cx: &mut Context<Shell>) -> bool {
    let ed = &s.onboarding.keys;
    if (!ed.recording && ed.selected.is_none()) || s.locked() || s.app.game.game_running() {
        return false;
    }
    if e.is_held {
        return true;
    }
    #[cfg(target_os = "macos")]
    let key = virtual_key()
        .and_then(physical_key)
        .unwrap_or_else(|| code(&e.keystroke.key));
    #[cfg(not(target_os = "macos"))]
    let key = code(&e.keystroke.key);
    if key == "Escape" {
        s.onboarding.keys.blur();
        s.onboarding.keys.notice = None;
    } else if ed.recording {
        let m = e.keystroke.modifiers;
        if let Some(k) = UmmShortcut::capture(
            &key,
            binding::Modifiers {
                ctrl: m.control,
                alt: m.alt,
                shift: m.shift,
                meta: m.platform,
            },
        ) {
            save_shortcut(s, k, cx)
        } else {
            s.onboarding.keys.notice = Some("onboarding.shortcut.unsupported")
        }
    } else {
        let p = platform(s);
        s.onboarding.keys.bind(s.onboarding.flow.step, &key, p)
    }
    cx.notify();
    true
}
fn retry(s: &Shell, cx: &Context<Shell>) -> impl IntoElement {
    button(
        "key-retry",
        Variant::Secondary,
        ButtonSize::Small,
        None,
        s.t("onboarding.keys.retry"),
        !s.locked(),
        cx.listener(|s, _, _, cx| load(s, cx)),
    )
}

pub(super) fn shortcut(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let width = a.w.min(1120.);
    let left = (width - 36.) * 0.625;
    let (video, time) = media::clip(s, "modSettings", w, cx);
    let editing = !s.locked()
        && !g.game_running
        && s.onboarding.keys.shortcut.is_some()
        && !s.onboarding.keys.failed;
    if !editing {
        s.onboarding.keys.recording = false
    }
    let ed = &s.onboarding.keys;
    let listening = ed.recording;
    let current = ed.shortcut.clone().unwrap_or_default();
    let labels = current.labels();
    let mut caps = row()
        .id("shortcut")
        .group("shortcut")
        .p(u(4.))
        .gap(u(if labels.len() > 3 { 7. } else { 14. }))
        .justify_center()
        .h(u(67.))
        .flex_shrink_0()
        .when(editing, |el| {
            el.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                s.onboarding.keys.recording = !s.onboarding.keys.recording;
                s.onboarding.keys.notice = None;
                cx.notify()
            }))
        })
        .on_mouse_down_out(cx.listener(|s, _, _, cx| {
            if s.onboarding.keys.recording {
                s.onboarding.keys.recording = false;
                s.onboarding.keys.notice = None;
                cx.notify()
            }
        }));
    for (i, &label) in labels.iter().enumerate() {
        let pressed = binding::shortcut_pressed(time, listening, i + 1 < labels.len());
        let tint = ed.shortcut_caps[i].sample(pressed, 100., s.onboarding.reduced, w);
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
    } else if ed.read.is_some() {
        "onboarding.shortcut.loading"
    } else if listening {
        ed.notice.unwrap_or("onboarding.shortcut.listening")
    } else {
        ed.notice.unwrap_or("onboarding.shortcut.hint")
    };
    let max_h = if s.compact {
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
    if s.locale.language() == "ko" && width - left - 36. < title_size * 11.7 {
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
        .gap(u(if s.compact { 14. } else { 24. }))
        .child(
            column()
                .child(eyebrow(s.t("onboarding.modSettings.eyebrow")))
                .child(heading(title, title_size).mt(u(8.)))
                .child(
                    muted(s.locale.format(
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

// Render data shared between Unity's numeric key codes and ElementNote's
// named keys. The model retains the original types until the save boundary.
struct BoardView {
    style: Style,
    layout: binding::Layout,
    labels: Vec<String>,
    complete: bool,
    active: Option<SlotGuide>,
    hover: Option<SlotGuide>,
    hovered: Option<usize>,
    message: Option<(&'static str, Option<String>)>,
    failed: bool,
}
impl BoardView {
    fn from_editor<B: Board>(
        ed: &KeyEditor<B>,
        layout: binding::Layout,
        labels: Vec<String>,
        complete: bool,
    ) -> Self {
        Self {
            style: ed.draft.style(),
            layout,
            labels,
            complete,
            active: ed.active(),
            hover: ed.highlight(),
            hovered: ed.hovered,
            message: ed.message.clone(),
            failed: ed.save_failed,
        }
    }
    fn new(e: &Editor, note: bool) -> Option<Self> {
        if e.failed || e.read.is_some() {
            return None;
        }
        Some(if note {
            let ed = e.note.as_ref()?;
            let style = ed.draft.style;
            let keys = &ed.draft.layouts[&style];
            Self::from_editor(
                ed,
                element::layout(style),
                keys.iter()
                    .map(|k| element::key_label(k).to_owned())
                    .collect(),
                element::complete(style, keys),
            )
        } else {
            let ed = e.jrp.as_ref()?;
            let style = ed.draft.style;
            let keys = &ed.draft.layouts[style];
            Self::from_editor(
                ed,
                binding::layout(style),
                keys.iter().copied().map(binding::key_label).collect(),
                binding::complete(style, keys),
            )
        })
    }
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
    s: &Shell,
    b: &BoardView,
    a: Area,
    note: bool,
    disabled: bool,
    cx: &Context<Shell>,
) -> Div {
    let c = s.compact;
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
                                        s.onboarding.keys.choose(s.onboarding.flow.step, style);
                                        cx.notify();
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
    s: &Shell,
    b: &BoardView,
    unit: f32,
    disabled: bool,
    w: &Window,
    cx: &Context<Shell>,
) -> Div {
    let step = s.onboarding.flow.step;
    let layout = &b.layout;
    let scale = unit / layout.keys[0].height as f32;
    let width = scale * layout.width as f32;
    let pulse = if let Some(at) = s.onboarding.keys.pulse
        && b.active.is_some()
        && !s.onboarding.reduced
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
            let selected = s.onboarding.keys.selected == Some(slot);
            let hover = b.hovered == Some(slot);
            let label = b.labels[slot].clone();
            let font = if label.len() > 7 {
                (width * 0.02).clamp(9., 12.)
            } else {
                (width * 0.03).clamp(13., 18.)
            };
            let ed = &s.onboarding.keys;
            let raised =
                ed.hover_caps[slot].sample(hover && !selected, 150., s.onboarding.reduced, w);
            let lowered = ed.selected_caps[slot].sample(selected, 150., s.onboarding.reduced, w);
            let delta = if s.onboarding.reduced {
                0.
            } else {
                2. * (lowered - raised)
            };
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
                                let ed = &mut s.onboarding.keys;
                                let hovered = if step == Step::KeyBindings {
                                    ed.jrp.as_mut().map(|j| &mut j.hovered)
                                } else {
                                    ed.note.as_mut().map(|n| &mut n.hovered)
                                };
                                if let Some(value) = hovered
                                    && (*inside || *value == Some(slot))
                                {
                                    *value = inside.then_some(slot);
                                    cx.notify()
                                }
                            }))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.onboarding.keys.select(step, slot);
                                cx.notify()
                            }))
                            .when(selected, |el| {
                                el.on_mouse_down_out(cx.listener(|s, _, _, cx| {
                                    s.onboarding.keys.blur();
                                    cx.notify()
                                }))
                            })
                    },
                    |el| el.opacity(0.55),
                )
        }))
}
fn actions(s: &Shell, g: &Installation, b: &BoardView, cx: &Context<Shell>) -> Div {
    let msg = if g.game_running {
        s.t("onboarding.umm.quitGame")
    } else if b.failed {
        s.t("onboarding.keys.saveFailed")
    } else if let Some((key, ref value)) = b.message {
        s.locale
            .format(key, &[("name", value.as_deref().unwrap_or_default())])
    } else if let Some(slot) = b.active {
        s.locale.format(
            "onboarding.keys.listening",
            &[("finger", &s.t(&slot.label_key()))],
        )
    } else {
        String::new()
    };
    row()
        .gap(u(9.))
        .flex_shrink_0()
        .pt(u(if s.compact { 0. } else { 6. }))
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
                                s.onboarding.keys.blur();
                                cx.notify()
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
                cx.listener(|s, _, _, cx| save(s, cx)),
            )
            .child(icon("right", 18., PRIMARY_TEXT)),
        )
}
pub(super) fn render(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    w: &Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let note = s.onboarding.flow.step == Step::ElementKeys;
    let c = s.compact;
    let disabled = g.game_running || s.locked();
    if disabled {
        s.onboarding.keys.blur()
    }
    let ed = &s.onboarding.keys;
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
    let Some(b) = BoardView::new(ed, note) else {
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
    #[cfg(target_os = "macos")]
    use super::physical_key;
    use super::{
        Action, BoardView, Editor, EngineRequest, KeyBindings, KeyEditor, Platform, STYLES, Step,
        Style, UmmShortcut, binding, code, element, hand_area, key_size,
    };
    const JRP: Step = Step::KeyBindings;
    fn editor() -> Editor {
        Editor {
            jrp: Some(KeyEditor::open(
                KeyBindings {
                    style: Style::Key10,
                    layouts: Default::default(),
                },
                None,
            )),
            note: Some(KeyEditor::open(
                element::SavedKeys::default().merged(),
                None,
            )),
            ..Default::default()
        }
    }

    #[test]
    fn highlight_is_independent_of_capture_and_blur_cancels_both() {
        let mut e = editor();
        e.jrp.as_mut().unwrap().hovered = Some(6);
        e.select(JRP, 0);
        let view = BoardView::new(&e, false).unwrap();
        assert_eq!(view.hover, binding::slot_guide(Style::Key10, 6));
        assert_eq!(view.active, binding::slot_guide(Style::Key10, 0));
        e.select(JRP, 3);
        e.bind(JRP, "F19", Platform::Macos);
        assert_eq!(e.selected, Some(3));
        assert_eq!(
            BoardView::new(&e, false).unwrap().message,
            Some(("onboarding.keys.unsupported", None))
        );
        e.bind(JRP, "Escape", Platform::Macos);
        assert!(e.selected.is_none());
        e.select(JRP, 2);
        e.blur();
        let view = BoardView::new(&e, false).unwrap();
        assert!(view.hover.is_none() && view.active.is_none() && e.selected.is_none());
    }

    #[test]
    fn styles_keep_drafts_and_retry_duplicate_key_assignments() {
        let mut e = editor();
        assert_eq!(STYLES.map(|s| s as u8), [4, 8, 10, 12, 16]);
        e.choose(JRP, Style::Key4);
        e.select(JRP, 0);
        e.bind(JRP, &code("e"), Platform::Macos);
        e.select(JRP, 1);
        e.choose(JRP, Style::Key8);
        assert!(e.selected.is_none());
        e.choose(JRP, Style::Key4);
        let j = e.jrp.as_mut().unwrap();
        let first = j.save_request("/fixture").unwrap();
        assert_eq!(first["keyViewerStyle"], 4);
        assert_eq!(first["keyBindings"], serde_json::json!([101, 101, 112, 61]));
        j.save_failed = true;
        assert!(BoardView::new(&e, false).unwrap().failed);
        let next = e.jrp.as_mut().unwrap().save_request("/fixture").unwrap();
        assert_eq!(first, next);
        let request: EngineRequest = serde_json::from_value(next).unwrap();
        assert!(matches!(request.action, Action::Savejrpkeys));
        assert_eq!(request.key_viewer_style, Some(4));
    }

    #[test]
    fn element_note_keeps_native_names_and_uses_its_own_finger_order() {
        let mut e = editor();
        e.choose(Step::ElementKeys, Style::Key16);
        e.select(Step::ElementKeys, 8);
        assert_eq!(
            BoardView::new(&e, true).unwrap().active,
            binding::slot_guide(Style::Key16, 12)
        );
        e.bind(Step::ElementKeys, &code("a"), Platform::Windows);
        let (tab, names) = e.note.as_mut().unwrap().save_hand().unwrap();
        assert_eq!(tab, "hand-16k");
        assert_eq!(names[8], element::key_name("KeyA").unwrap());
        assert_eq!(e.jrp.unwrap().draft.layouts, Default::default());
    }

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

    #[test]
    fn gpui_names_and_shortcut_requests_round_trip() {
        for (input, expected) in [
            ("f10", "F10"),
            ("1", "Digit1"),
            ("!", "Digit1"),
            ("a", "KeyA"),
            ("right", "ArrowRight"),
            ("?", "Slash"),
            ("numpad3", "Numpad3"),
        ] {
            assert_eq!(code(input), expected);
        }
        let modifiers = binding::Modifiers {
            ctrl: true,
            shift: true,
            alt: false,
            meta: false,
        };
        let k = UmmShortcut::capture(&code("k"), modifiers).unwrap();
        let request: EngineRequest = serde_json::from_value(k.save_request("/fixture")).unwrap();
        assert_eq!(request.shortcut_modifiers, Some(3));
        assert_eq!(request.shortcut_key.as_deref(), Some("K"));
        assert!(matches!(request.action, Action::Saveummshortcut));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn appkit_positions_are_layout_independent() {
        for (vk, expected) in [
            (0, "KeyA"),
            (0x1e, "BracketRight"),
            (0x28, "KeyK"),
            (0x2a, "Backslash"),
            (0x4c, "NumpadEnter"),
            (0x5c, "Numpad9"),
        ] {
            assert_eq!(physical_key(vk).as_deref(), Some(expected));
        }
        assert_eq!(physical_key(0x35), None);
    }
}
