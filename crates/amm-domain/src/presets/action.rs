use super::state::{PresetIndex, PresetMeta};

#[derive(Debug, Clone)]
pub enum Action {
    /// Load the preset index from disk.
    Load,
    Loaded(Result<PresetIndex, String>),

    /// Back up the current Mods folder as a new preset with the given name.
    Create {
        name: String,
        mods_path: String,
    },
    Created(Result<PresetMeta, String>),

    /// Replace the current Mods folder with the selected preset's backup.
    Apply {
        id: String,
        mods_path: String,
    },
    Applied {
        id: String,
        result: Result<(), String>,
    },

    /// Rename an existing preset.
    StartRename(String),
    CancelRename,
    Rename {
        id: String,
        name: String,
    },
    Renamed(Result<PresetMeta, String>),

    /// Delete a preset (with confirmation).
    AskDelete(PresetMeta),
    CancelDelete,
    Delete(String),
    Deleted(Result<String, String>),

    /// Export a preset archive to a user-chosen file path.
    Export {
        id: String,
        dest_path: String,
    },
    Exported(Result<String, String>),

    /// Import a preset archive from a user-chosen file path.
    Import {
        src_path: String,
    },
    Imported(Result<PresetMeta, String>),

    DismissError,
    DismissNotice,
}

impl Action {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Load => "Presets::Load",
            Self::Loaded(_) => "Presets::Loaded",
            Self::Create { .. } => "Presets::Create",
            Self::Created(_) => "Presets::Created",
            Self::Apply { .. } => "Presets::Apply",
            Self::Applied { .. } => "Presets::Applied",
            Self::StartRename(_) => "Presets::StartRename",
            Self::CancelRename => "Presets::CancelRename",
            Self::Rename { .. } => "Presets::Rename",
            Self::Renamed(_) => "Presets::Renamed",
            Self::AskDelete(_) => "Presets::AskDelete",
            Self::CancelDelete => "Presets::CancelDelete",
            Self::Delete(_) => "Presets::Delete",
            Self::Deleted(_) => "Presets::Deleted",
            Self::Export { .. } => "Presets::Export",
            Self::Exported(_) => "Presets::Exported",
            Self::Import { .. } => "Presets::Import",
            Self::Imported(_) => "Presets::Imported",
            Self::DismissError => "Presets::DismissError",
            Self::DismissNotice => "Presets::DismissNotice",
        }
    }
}
