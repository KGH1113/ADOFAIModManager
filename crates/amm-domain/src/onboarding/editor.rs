//! The key editor of the guide: the shortcut that opens UMM, the JRP key bindings and the
//! ElementNote keys, with what is selected and what the person is capturing.
use super::{
    Step,
    element::{self, ElementKeys},
    keys::{
        self as binding, Board, KeyBindings, KeyEditor, KeyViewerStyle as Style, SlotGuide,
        UmmShortcut,
    },
};
use crate::Platform;

#[derive(Debug, Default, Clone)]
pub struct Editor {
    /// A read of the saved keys is in flight.
    pub loading: bool,
    pub failed: bool,
    pub jrp: Option<KeyEditor>,
    pub note: Option<KeyEditor<ElementKeys>>,
    pub shortcut: Option<UmmShortcut>,
    /// The shortcut cap waits for a key combination.
    pub recording: bool,
    pub notice: Option<&'static str>,
    /// The slot that waits for a key.
    pub selected: Option<usize>,
    /// The game the loaded keys belong to.
    pub path: Option<String>,
    /// Counts the reads. An answer for an older read is dropped.
    pub seq: u32,
}

/// What a read of the saved keys found.
#[derive(Debug, Clone)]
pub enum Data {
    Shortcut(UmmShortcut),
    Jrp(KeyBindings),
    Note(ElementKeys),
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
    pub fn choose(&mut self, step: Step, style: Style) {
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
        self.selected = Some(slot);
        if step == Step::KeyBindings {
            if let Some(j) = &mut self.jrp {
                j.select(slot)
            }
        } else if let Some(n) = &mut self.note {
            n.select(slot)
        }
    }
    /// The pointer entered or left a key. A key that is left only clears its own highlight.
    pub fn hover(&mut self, step: Step, slot: usize, inside: bool) {
        let hovered = if step == Step::KeyBindings {
            self.jrp.as_mut().map(|j| &mut j.hovered)
        } else {
            self.note.as_mut().map(|n| &mut n.hovered)
        };
        if let Some(value) = hovered
            && (inside || *value == Some(slot))
        {
            *value = inside.then_some(slot)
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
    /// A preview scene has no engine to ask: both editors open on their defaults.
    pub fn open_preview(&mut self, step: Step) {
        match step {
            Step::ElementKeys => {
                self.note = Some(KeyEditor::open(
                    element::SavedKeys::default().merged(),
                    self.note.as_ref(),
                ))
            }
            Step::KeyBindings => {
                self.jrp = Some(KeyEditor::open(
                    KeyBindings {
                        style: Style::Key10,
                        layouts: Default::default(),
                    },
                    self.jrp.as_ref(),
                ))
            }
            _ => {
                self.shortcut.get_or_insert_default();
            }
        }
    }
    /// The board the step edits, ready to draw. `None` while it loads or failed to load.
    pub fn board(&self, note: bool) -> Option<BoardView> {
        BoardView::new(self, note)
    }
}

/// Render data shared between Unity's numeric key codes and ElementNote's named keys. The
/// editors keep the original types until the save boundary.
#[derive(Debug)]
pub struct BoardView {
    pub style: Style,
    pub layout: binding::Layout,
    pub labels: Vec<String>,
    pub complete: bool,
    pub active: Option<SlotGuide>,
    pub hover: Option<SlotGuide>,
    pub hovered: Option<usize>,
    pub message: Option<(&'static str, Option<String>)>,
    pub failed: bool,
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
    pub fn new(e: &Editor, note: bool) -> Option<Self> {
        if e.failed || e.loading {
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

/// GPUI uses lowercase key names, the shared model expects DOM physical codes.
pub fn code(key: &str) -> String {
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

/// The DOM code of an ANSI key position, from a macOS virtual key code (HIToolbox/Events.h).
pub fn physical_key(vk: u16) -> Option<String> {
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
