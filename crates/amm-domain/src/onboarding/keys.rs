//! 물리 키에서 Unity 코드로 변환하고 키 뷰어의 표시 및 입력 상태를 계산한다.
use crate::Platform;
pub use crate::engine::{KeyBindings, KeyLayouts, KeyViewerStyle, STYLES, UmmShortcut};
use KeyViewerStyle::*;
use serde_json::{Value, json};

impl Default for KeyLayouts {
    fn default() -> Self {
        Self {
            key4: [50, 101, 112, 61],
            key8: [9, 49, 50, 101, 112, 61, 8, 92],
            key10: [9, 49, 50, 101, 112, 61, 8, 92, 32, 44],
            key12: [9, 49, 50, 101, 112, 61, 8, 92, 32, 99, 44, 46],
            key16: [
                9, 49, 50, 101, 112, 61, 8, 92, 32, 99, 44, 46, 301, 304, 13, 104,
            ],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotGuide {
    pub hand: Hand,
    /// 새끼손가락 0부터 엄지 4까지. 손날은 굽히지 않는다.
    pub finger: Option<usize>,
    pub highlight: usize,
    pub label: &'static str,
}
impl SlotGuide {
    pub fn label_key(self) -> String {
        format!("onboarding.keys.finger.{}", self.label)
    }
}

pub fn slot_guide(style: KeyViewerStyle, index: usize) -> Option<SlotGuide> {
    use Hand::*;
    if index >= style as usize {
        return None;
    }
    let i = if style == Key4 { index + 2 } else { index };
    let (hand, highlight, label) = if i < 8 {
        let labels = [
            "leftLittle",
            "leftRing",
            "leftMiddle",
            "leftIndex",
            "rightIndex",
            "rightMiddle",
            "rightRing",
            "rightLittle",
        ];
        (if i < 4 { Left } else { Right }, i.min(7 - i), labels[i])
    } else if i < 12 {
        if i < if style == Key10 { 9 } else { 10 } {
            (Left, 4, "leftThumb")
        } else {
            (Right, 4, "rightThumb")
        }
    } else if i < 14 {
        (Left, 5, "leftEdge")
    } else {
        (Right, 5, "rightEdge")
    };
    Some(SlotGuide {
        hand,
        finger: (highlight < 5).then_some(highlight),
        highlight,
        label,
    })
}

pub fn complete(style: KeyViewerStyle, keys: &[u32]) -> bool {
    keys.len() == style as usize && keys.iter().all(|&k| k > 0)
}

const NAMED: &[(&str, u32, &str)] = &[
    ("Backspace", 8, "Backspace"),
    ("Tab", 9, "Tab"),
    ("Enter", 13, "Enter"),
    ("Escape", 27, "Esc"),
    ("Space", 32, "Space"),
    ("Quote", 39, "'"),
    ("Comma", 44, ","),
    ("Minus", 45, "−"),
    ("Period", 46, "."),
    ("Slash", 47, "/"),
    ("Semicolon", 59, ";"),
    ("Equal", 61, "="),
    ("BracketLeft", 91, "["),
    ("Backslash", 92, "\\"),
    ("BracketRight", 93, "]"),
    ("Backquote", 96, "`"),
    ("NumpadDecimal", 266, "Num ."),
    ("NumpadDivide", 267, "Num /"),
    ("NumpadMultiply", 268, "Num ×"),
    ("NumpadSubtract", 269, "Num −"),
    ("NumpadAdd", 270, "Num +"),
    ("NumpadEnter", 271, "Num Enter"),
    ("NumpadEqual", 272, "Num ="),
    ("ArrowUp", 273, "↑"),
    ("ArrowDown", 274, "↓"),
    ("ArrowRight", 275, "→"),
    ("ArrowLeft", 276, "←"),
    ("Insert", 277, "Insert"),
    ("Delete", 127, "Delete"),
    ("Home", 278, "Home"),
    ("End", 279, "End"),
    ("PageUp", 280, "Page Up"),
    ("PageDown", 281, "Page Down"),
    ("NumLock", 300, "Num Lock"),
    ("CapsLock", 301, "Caps Lock"),
    ("ScrollLock", 302, "Scroll Lock"),
    ("ShiftRight", 303, "R Shift"),
    ("ShiftLeft", 304, "L Shift"),
    ("ControlRight", 305, "R Ctrl"),
    ("ControlLeft", 306, "L Ctrl"),
    ("AltRight", 307, "R Alt"),
    ("AltLeft", 308, "L Alt"),
    ("PrintScreen", 316, "Print Screen"),
    ("Pause", 19, "Pause"),
    ("ContextMenu", 319, "Menu"),
];
fn suffix(code: &str, prefix: &str) -> Option<u8> {
    let s = code.strip_prefix(prefix)?;
    (s.len() == 1).then(|| s.as_bytes()[0])
}
fn function_key(code: &str, max: u32) -> Option<u32> {
    let n = code.strip_prefix('F')?;
    if !n.bytes().all(|b| b.is_ascii_digit()) || n.starts_with('0') {
        return None;
    }
    n.parse::<u32>().ok().filter(|i| *i <= max)
}
/// 각 플랫폼의 키 이벤트를 물리 위치 코드(예: KeyQ)로 바꾼 뒤 호출한다.
pub fn to_unity_key(code: &str, platform: Platform) -> Option<u32> {
    if let Some(c) = suffix(code, "Key").filter(u8::is_ascii_uppercase) {
        return Some(c.to_ascii_lowercase() as u32);
    }
    if let Some(c) = suffix(code, "Digit").filter(u8::is_ascii_digit) {
        return Some(c as u32);
    }
    if let Some(c) = suffix(code, "Numpad").filter(u8::is_ascii_digit) {
        return Some(256 + (c - b'0') as u32);
    }
    if let Some(n) = function_key(code, 15) {
        return Some(281 + n);
    }
    match code {
        "MetaLeft" => Some(if platform == Platform::Macos {
            310
        } else {
            311
        }),
        "MetaRight" => Some(if platform == Platform::Macos {
            309
        } else {
            312
        }),
        _ => NAMED.iter().find(|k| k.0 == code).map(|k| k.1),
    }
}
pub fn key_label(key: u32) -> String {
    match key {
        0 => "—",
        97..=122 | 48..=57 => return (key as u8 as char).to_ascii_uppercase().to_string(),
        256..=265 => return format!("Num {}", key - 256),
        282..=296 => return format!("F{}", key - 281),
        310 => "L ⌘",
        309 => "R ⌘",
        311 => "L Win",
        312 => "R Win",
        _ => {
            return NAMED
                .iter()
                .find(|k| k.1 == key)
                .map_or_else(|| format!("Key {key}"), |k| k.2.to_owned());
        }
    }
    .into()
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}
impl Default for UmmShortcut {
    fn default() -> Self {
        Self {
            key_code: "F10".into(),
            modifiers: 1,
        }
    }
}
impl UmmShortcut {
    pub fn capture(code: &str, m: Modifiers) -> Option<Self> {
        if m.meta {
            return None;
        }
        let key_code = if let Some(c) = suffix(code, "Key").filter(u8::is_ascii_uppercase) {
            (c as char).to_string()
        } else if let Some(c) = suffix(code, "Digit").filter(u8::is_ascii_digit) {
            format!("Alpha{}", c as char)
        } else if function_key(code, 12).is_some() {
            code.into()
        } else {
            match code {
                "Enter" => "Return",
                "Space" => "Space",
                "Tab" => "Tab",
                "Backspace" => "Backspace",
                "Delete" => "Delete",
                "Insert" => "Insert",
                "Home" => "Home",
                "End" => "End",
                "PageUp" => "PageUp",
                "PageDown" => "PageDown",
                "ArrowUp" => "UpArrow",
                "ArrowDown" => "DownArrow",
                "ArrowLeft" => "LeftArrow",
                "ArrowRight" => "RightArrow",
                "Backquote" => "BackQuote",
                "Minus" => "Minus",
                "Equal" => "Equals",
                "BracketLeft" => "LeftBracket",
                "BracketRight" => "RightBracket",
                "Semicolon" => "Semicolon",
                "Quote" => "Quote",
                "Backslash" => "Backslash",
                "Comma" => "Comma",
                "Period" => "Period",
                "Slash" => "Slash",
                _ => return None,
            }
            .to_owned()
        };
        Some(Self {
            key_code,
            modifiers: m.ctrl as u8 | ((m.shift as u8) << 1) | ((m.alt as u8) << 2),
        })
    }
    pub fn labels(&self) -> Vec<&str> {
        let mut labels: Vec<_> = [(1, "Ctrl"), (2, "Shift"), (4, "Alt")]
            .into_iter()
            .filter_map(|(bit, s)| (self.modifiers & bit != 0).then_some(s))
            .collect();
        labels.push(match self.key_code.as_str() {
            "Return" => "Enter",
            "UpArrow" => "↑",
            "DownArrow" => "↓",
            "LeftArrow" => "←",
            "RightArrow" => "→",
            "BackQuote" => "`",
            "Minus" => "−",
            "Equals" => "=",
            "LeftBracket" => "[",
            "RightBracket" => "]",
            "Semicolon" => ";",
            "Quote" => "'",
            "Backslash" => "\\",
            "Comma" => ",",
            "Period" => ".",
            "Slash" => "/",
            key => key.strip_prefix("Alpha").unwrap_or(key),
        });
        labels
    }
    pub fn save_request(&self, path: &str) -> Value {
        json!({"gamePath":path,"action":"saveummshortcut","shortcutKey":self.key_code,"shortcutModifiers":self.modifiers})
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Placement {
    pub slot: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Layout {
    pub width: usize,
    pub height: usize,
    pub keys: Vec<Placement>,
}
pub fn layout(style: KeyViewerStyle) -> Layout {
    let mut keys: Vec<_> = (0..(style as usize).min(8))
        .map(|slot| Placement {
            slot,
            x: 54 * slot + if style == Key4 { 108 } else { 0 },
            y: 0,
            width: 50,
            height: 50,
        })
        .collect();
    let bottom: &[(usize, usize, usize)] = match style {
        Key4 | Key8 => &[],
        Key10 => &[(8, 81, 131), (9, 216, 131)],
        Key12 => &[(9, 81, 50), (8, 135, 77), (10, 216, 77), (11, 297, 50)],
        Key16 => &[
            (12, 0, 50),
            (13, 54, 50),
            (9, 108, 50),
            (8, 162, 50),
            (10, 216, 50),
            (11, 270, 50),
            (14, 324, 50),
            (15, 378, 50),
        ],
    };
    keys.extend(bottom.iter().map(|&(slot, x, width)| Placement {
        slot,
        x,
        y: 54,
        width,
        height: 50,
    }));
    Layout {
        width: 428,
        height: if bottom.is_empty() { 50 } else { 104 },
        keys,
    }
}

/// JRP와 ElementNote가 공유하는 물리 키 입력 및 손가락 안내.
pub trait Board: Clone + PartialEq {
    fn style(&self) -> KeyViewerStyle;
    fn select_style(&mut self, style: KeyViewerStyle);
    fn guide(&self, index: usize) -> Option<SlotGuide>;
    fn assign(&mut self, index: usize, code: &str, platform: Platform) -> Option<String>;
}
impl Board for KeyBindings {
    fn style(&self) -> KeyViewerStyle {
        self.style
    }
    fn select_style(&mut self, style: KeyViewerStyle) {
        self.style = style;
    }
    fn guide(&self, index: usize) -> Option<SlotGuide> {
        slot_guide(self.style, index)
    }
    fn assign(&mut self, index: usize, code: &str, platform: Platform) -> Option<String> {
        let key = to_unity_key(code, platform)?;
        *self.layouts[self.style].get_mut(index)? = key;
        Some(key_label(key))
    }
}

/// 화면을 나갔다 돌아올 때 저장된 키가 바뀌지 않은 경우에만 초안을 재사용한다.
#[derive(Clone, Debug)]
pub struct KeyEditor<B = KeyBindings> {
    base: B,
    pub draft: B,
    active: Option<usize>,
    pub hovered: Option<usize>,
    pub message: Option<(&'static str, Option<String>)>,
    pub save_failed: bool,
}
impl<B: Board> KeyEditor<B> {
    pub fn open(initial: B, previous: Option<&Self>) -> Self {
        let draft = previous
            .filter(|p| p.base == initial)
            .map_or_else(|| initial.clone(), |p| p.draft.clone());
        Self {
            base: initial,
            draft,
            active: None,
            hovered: None,
            message: None,
            save_failed: false,
        }
    }
    pub fn style(&mut self, style: KeyViewerStyle) {
        self.draft.select_style(style);
        self.cancel();
        self.hovered = None;
        self.save_failed = false;
    }
    pub fn select(&mut self, slot: usize) {
        self.active = (slot < self.draft.style() as usize).then_some(slot);
        self.message = None;
    }
    pub fn active(&self) -> Option<SlotGuide> {
        self.draft.guide(self.active?)
    }
    pub fn highlight(&self) -> Option<SlotGuide> {
        self.draft.guide(self.hovered?)
    }
    pub fn cancel(&mut self) {
        self.active = None;
        self.message = None;
    }
    pub fn capture(&mut self, code: &str, repeat: bool, platform: Platform) {
        let Some(slot) = self.active else { return };
        if repeat {
            return;
        }
        if code == "Escape" {
            self.cancel();
            return;
        }
        let Some(label) = self.draft.assign(slot, code, platform) else {
            self.message = Some(("onboarding.keys.unsupported", None));
            return;
        };
        self.active = None;
        self.message = Some(("onboarding.keys.assigned", Some(label)));
        self.save_failed = false;
    }
    pub(super) fn submit(&mut self) {
        self.active = None;
        self.save_failed = false;
    }
}
impl KeyEditor<KeyBindings> {
    /// The style and keys to write, if every slot has a key. Submitting clears the selection.
    pub fn save_keys(&mut self) -> Option<(KeyViewerStyle, Vec<u32>)> {
        self.submit();
        let style = self.draft.style;
        let keys = &self.draft.layouts[style];
        complete(style, keys).then(|| (style, keys.to_vec()))
    }
    pub fn save_request(&mut self, path: &str) -> Option<Value> {
        self.save_keys().map(|(style, keys)| {
            json!({
                "action": "savejrpkeys",
                "gamePath": path,
                "keyBindings": keys,
                "keyViewerStyle": style
            })
        })
    }
}

/// 단축키 미리보기의 60fps 기준 누름 구간. 입력 대기 중에는 모두 해제한다.
pub fn shortcut_pressed(seconds: f64, listening: bool, modifier: bool) -> bool {
    let start = if modifier { 160. } else { 177. };
    !listening && (start / 60. ..201. / 60.).contains(&seconds)
}
