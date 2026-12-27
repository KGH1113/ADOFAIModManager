use crate::storage::presets;
use amm_domain::presets::{Action, Effect};
use std::path::PathBuf;

pub async fn run(effect: Effect) -> Option<Action> {
    let dir = match presets::default_dir() {
        Some(d) => d,
        None => return None,
    };
    match effect {
        Effect::LoadIndex => {
            let result = tokio::task::spawn_blocking(move || presets::load_index(&dir))
                .await
                .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Loaded(result))
        }
        Effect::CreatePreset { name, mods_path } => {
            let result = tokio::task::spawn_blocking(move || {
                presets::create_preset(&dir, &name, &PathBuf::from(mods_path))
            })
            .await
            .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Created(result))
        }
        Effect::ApplyPreset { id, mods_path } => {
            let id_ret = id.clone();
            let result = tokio::task::spawn_blocking(move || {
                presets::apply_preset(&dir, &id, &PathBuf::from(mods_path))
            })
            .await
            .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Applied { id: id_ret, result })
        }
        Effect::RenamePreset { id, name } => {
            let result =
                tokio::task::spawn_blocking(move || presets::rename_preset(&dir, &id, &name))
                    .await
                    .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Renamed(result))
        }
        Effect::DeletePreset { id } => {
            let result = tokio::task::spawn_blocking(move || presets::delete_preset(&dir, &id))
                .await
                .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Deleted(result))
        }
        Effect::ExportPreset { id, dest_path } => {
            let result = tokio::task::spawn_blocking(move || {
                presets::export_preset(&dir, &id, &PathBuf::from(dest_path))
            })
            .await
            .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Exported(result))
        }
        Effect::ImportPreset { src_path } => {
            let result = tokio::task::spawn_blocking(move || {
                presets::import_preset(&dir, &PathBuf::from(src_path))
            })
            .await
            .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
            Some(Action::Imported(result))
        }
        // Handled by the caller/store (triggers Mods list refresh).
        Effect::RefreshMods => None,
    }
}
