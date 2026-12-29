#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    LoadIndex,
    CreatePreset {
        name: String,
        mods_path: String,
    },
    ApplyPreset {
        id: String,
        mods_path: String,
    },
    RenamePreset {
        id: String,
        name: String,
    },
    DeletePreset {
        id: String,
    },
    ExportPreset {
        id: String,
        dest_path: String,
    },
    ImportPreset {
        src_path: String,
    },
    /// Refresh the Mods list after applying a preset.
    RefreshMods,
}

impl Effect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::LoadIndex => "Presets::LoadIndex",
            Self::CreatePreset { .. } => "Presets::CreatePreset",
            Self::ApplyPreset { .. } => "Presets::ApplyPreset",
            Self::RenamePreset { .. } => "Presets::RenamePreset",
            Self::DeletePreset { .. } => "Presets::DeletePreset",
            Self::ExportPreset { .. } => "Presets::ExportPreset",
            Self::ImportPreset { .. } => "Presets::ImportPreset",
            Self::RefreshMods => "Presets::RefreshMods",
        }
    }
}
