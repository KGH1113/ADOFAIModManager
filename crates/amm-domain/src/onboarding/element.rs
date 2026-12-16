//! ElementNote의 초기 키 뷰어와 저장 값 병합.
use super::keys::{
    KeyViewerStyle, KeyViewerStyle::*, Layout, Placement, STYLES, SlotGuide, slot_guide,
};
use serde::{Deserialize, Deserializer};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize)]
struct Spot {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}
#[derive(Deserialize)]
struct Viewer {
    keys: Vec<String>,
    spots: Vec<Spot>,
}
#[derive(Deserialize)]
struct Data {
    names: BTreeMap<String, (String, String)>,
    viewers: BTreeMap<String, Viewer>,
}
static DATA: LazyLock<Data> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/element-note.json")).expect("ElementNote data")
});

pub fn tab(style: KeyViewerStyle) -> &'static str {
    match style {
        Key4 => "hand-4k",
        Key8 => "hand-8k",
        Key10 => "hand-10k",
        Key12 => "hand-12k",
        Key16 => "hand-16k",
    }
}
pub fn key_name(code: &str) -> Option<&'static str> {
    DATA.names.get(code).map(|n| n.0.as_str())
}
pub fn key_label(name: &str) -> &str {
    if name.is_empty() {
        return "—";
    }
    DATA.names
        .values()
        .find(|v| v.0 == name)
        .map_or(name, |v| v.1.as_str())
}
pub fn guide(style: KeyViewerStyle, slot: usize) -> Option<SlotGuide> {
    let index = if style == Key16 && slot >= 8 {
        *[12, 13, 8, 9, 10, 11, 14, 15].get(slot - 8)?
    } else {
        slot
    };
    slot_guide(style, index)
}
pub fn layout(style: KeyViewerStyle) -> Layout {
    let spots = &DATA.viewers[tab(style)].spots;
    Layout {
        width: spots.iter().map(|s| s.x + s.width).max().unwrap(),
        height: spots.iter().map(|s| s.y + s.height).max().unwrap(),
        keys: spots
            .iter()
            .enumerate()
            .map(|(slot, s)| Placement {
                slot,
                x: s.x,
                y: s.y,
                width: s.width,
                height: s.height,
            })
            .collect(),
    }
}
pub fn complete(style: KeyViewerStyle, keys: &[String]) -> bool {
    keys.len() == style as usize && keys.iter().all(|k| !k.is_empty())
}
fn nullable_tab<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(d)
}
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(remote = "Self")]
pub struct SavedKeys {
    #[serde(deserialize_with = "nullable_tab")]
    pub tab: Option<String>,
    pub layouts: BTreeMap<String, Vec<String>>,
}
crate::schema::object!(SavedKeys);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementKeys {
    pub style: KeyViewerStyle,
    pub layouts: BTreeMap<KeyViewerStyle, Vec<String>>,
}
impl SavedKeys {
    /// 처음 실행할 때만 손 10K와 발 0K로 시작한다.
    pub fn seed(&self) -> Option<(&'static str, Vec<String>, &'static str)> {
        self.tab
            .is_none()
            .then(|| (tab(Key10), DATA.viewers[tab(Key10)].keys.clone(), "foot-0k"))
    }
    pub fn merged(&self) -> ElementKeys {
        let style = STYLES
            .into_iter()
            .find(|s| Some(tab(*s)) == self.tab.as_deref())
            .unwrap_or(Key10);
        let layouts = STYLES
            .into_iter()
            .map(|s| {
                let defaults = &DATA.viewers[tab(s)].keys;
                let keys = self
                    .layouts
                    .get(tab(s))
                    .filter(|k| k.len() == defaults.len())
                    .unwrap_or(defaults);
                (s, keys.clone())
            })
            .collect();
        ElementKeys { style, layouts }
    }
}

impl super::keys::Board for ElementKeys {
    fn style(&self) -> KeyViewerStyle {
        self.style
    }
    fn select_style(&mut self, style: KeyViewerStyle) {
        self.style = style;
    }
    fn guide(&self, index: usize) -> Option<SlotGuide> {
        guide(self.style, index)
    }
    fn assign(&mut self, index: usize, code: &str, _platform: crate::Platform) -> Option<String> {
        let name = key_name(code)?;
        *self.layouts.get_mut(&self.style)?.get_mut(index)? = name.into();
        Some(key_label(name).into())
    }
}
impl super::keys::KeyEditor<ElementKeys> {
    /// 손 키만 바꿀 때 발 탭은 그대로 둔다.
    pub fn save_hand(&mut self) -> Option<(&'static str, Vec<String>)> {
        self.submit();
        let style = self.draft.style;
        let keys = self.draft.layouts.get(&style)?;
        complete(style, keys).then(|| (tab(style), keys.clone()))
    }
}
