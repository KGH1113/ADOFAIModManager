//! State for the mod preset manager.
use serde::{Deserialize, Serialize};

/// Metadata stored in `presets.json` and embedded as `preset.json` in exported archives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetMeta {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    /// Number of top-level entries (mod folders/files) in the backed-up Mods directory.
    pub mod_count: usize,
    /// Size of the `.tar.zst` archive on disk, in bytes.
    pub compressed_size: u64,
}

/// On-disk index file (`presets.json`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetIndex {
    pub active_id: Option<String>,
    pub presets: Vec<PresetMeta>,
}

/// Transient feedback shown on the Presets page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Saved(String),
    Applied(String),
    Renamed(String),
    Deleted(String),
    Exported(String),
    Imported(String),
}

#[derive(Debug, Default, Clone)]
pub struct State {
    pub loaded: bool,
    pub loading: bool,
    /// True while a backup, restore, export, or import task is running.
    pub busy: bool,
    pub active_id: Option<String>,
    pub presets: Vec<PresetMeta>,
    pub error: Option<String>,
    pub notice: Option<Notice>,
    /// Preset currently being renamed in the inline/dialog input.
    pub renaming_id: Option<String>,
    /// Preset awaiting delete confirmation.
    pub deleting: Option<PresetMeta>,
}

impl State {
    pub fn find(&self, id: &str) -> Option<&PresetMeta> {
        self.presets.iter().find(|p| p.id == id)
    }

    pub fn active(&self) -> Option<&PresetMeta> {
        let id = self.active_id.as_deref()?;
        self.find(id)
    }
}
