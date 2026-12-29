//! On-disk storage for mod folder presets: `presets.json` + `<id>.tar.zst` archives.
use amm_domain::{
    presets::state::{PresetIndex, PresetMeta},
    settings::ID,
};
use std::{
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const INDEX_FILE: &str = "presets.json";
const MANIFEST_ENTRY: &str = "preset.json";
const MODS_PREFIX: &str = "mods";
const UMM_PARAMS_ENTRY: &str = "umm/Params.xml";
const ZSTD_LEVEL: i32 = 1;

/// Find UMM's `Params.xml` under `<game_root>/*_Data/Managed/UnityModManager/Params.xml`.
fn find_umm_params(mods_path: &Path) -> Option<PathBuf> {
    let game_root = mods_path.parent()?;
    for entry in fs::read_dir(game_root).ok()?.filter_map(Result::ok) {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with("_Data") {
            let candidate = entry
                .path()
                .join("Managed")
                .join("UnityModManager")
                .join("Params.xml");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn default_dir() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(ID).join("presets"))
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join(INDEX_FILE)
}

fn archive_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.tar.zst"))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_index(dir: &Path) -> Result<PresetIndex, String> {
    let path = index_path(dir);
    if !path.exists() {
        return Ok(PresetIndex::default());
    }
    let data = fs::read(&path).map_err(|e| format!("read_index_failed: {e}"))?;
    serde_json::from_slice(&data).map_err(|e| format!("parse_index_failed: {e}"))
}

pub fn save_index(dir: &Path, index: &PresetIndex) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("create_dir_failed: {e}"))?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut tmp, index).map_err(|e| e.to_string())?;
    tmp.persist(index_path(dir))
        .map_err(|e| format!("persist_index_failed: {e}"))?;
    Ok(())
}

/// Create a new `.tar.zst` backup of `mods_path` (or an empty preset when `mods_path` is empty)
/// and register it in `presets.json`.
pub fn create_preset(dir: &Path, name: &str, mods_path: &Path) -> Result<PresetMeta, String> {
    let empty_temp;
    let source_dir = if mods_path.as_os_str().is_empty() {
        empty_temp = tempfile::tempdir().map_err(|e| format!("create_temp_failed: {e}"))?;
        empty_temp.path()
    } else if mods_path.is_dir() {
        mods_path
    } else {
        return Err(format!(
            "mods_dir_not_found: {}",
            mods_path.to_string_lossy()
        ));
    };
    fs::create_dir_all(dir).map_err(|e| format!("create_dir_failed: {e}"))?;

    let id = Uuid::new_v4().to_string();
    let ts = now_secs();
    let mod_count = fs::read_dir(source_dir)
        .map_err(|e| format!("read_mods_dir_failed: {e}"))?
        .filter_map(Result::ok)
        .count();

    let mut meta = PresetMeta {
        id: id.clone(),
        name: name.to_string(),
        created_at: ts,
        updated_at: ts,
        mod_count,
        compressed_size: 0,
    };

    let dest = archive_path(dir, &id);
    write_archive(&dest, &meta, source_dir)?;
    meta.compressed_size = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

    let mut index = load_index(dir)?;
    index.presets.push(meta.clone());
    save_index(dir, &index)?;
    Ok(meta)
}

fn write_archive(dest: &Path, meta: &PresetMeta, mods_path: &Path) -> Result<(), String> {
    let file = File::create(dest).map_err(|e| format!("create_archive_failed: {e}"))?;
    let encoder =
        zstd::Encoder::new(file, ZSTD_LEVEL).map_err(|e| format!("zstd_init_failed: {e}"))?;
    let mut tar = tar::Builder::new(encoder);

    // Embed preset.json metadata so exported files are self-describing.
    let manifest_bytes = serde_json::to_vec_pretty(meta).map_err(|e| e.to_string())?;
    let mut header = tar::Header::new_gnu();
    header.set_size(manifest_bytes.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append_data(&mut header, MANIFEST_ENTRY, manifest_bytes.as_slice())
        .map_err(|e| format!("append_manifest_failed: {e}"))?;

    tar.append_dir_all(MODS_PREFIX, mods_path)
        .map_err(|e| format!("append_mods_failed: {e}"))?;

    if let Some(params_path) = find_umm_params(mods_path) {
        if let Ok(bytes) = fs::read(&params_path) {
            let mut h = tar::Header::new_gnu();
            h.set_size(bytes.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            let _ = tar.append_data(&mut h, UMM_PARAMS_ENTRY, bytes.as_slice());
        }
    }

    let encoder = tar
        .into_inner()
        .map_err(|e| format!("tar_finish_failed: {e}"))?;
    encoder
        .finish()
        .map_err(|e| format!("zstd_finish_failed: {e}"))?;
    Ok(())
}

/// Reject any tar entry path that escapes the extraction root.
fn is_safe_path(path: &Path) -> bool {
    !path.is_absolute()
        && path.components().all(|c| {
            !matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
}

/// Safely switch to preset `id`:
/// 1. If another preset is currently active, re-compress the live `mods_path` into it first.
/// 2. Extract the target preset into a staging directory and swap it with `mods_path`.
pub fn apply_preset(dir: &Path, id: &str, mods_path: &Path) -> Result<(), String> {
    let archive = archive_path(dir, id);
    if !archive.is_file() {
        return Err(format!("preset_archive_missing: {id}"));
    }

    let mut index = load_index(dir)?;

    // Auto-backup the currently active preset before switching away.
    if let Some(active_id) = index.active_id.clone() {
        if active_id != id && mods_path.is_dir() {
            if let Some(active_meta) = index.presets.iter_mut().find(|p| p.id == active_id) {
                let mod_count = fs::read_dir(mods_path)
                    .map_err(|e| format!("read_mods_dir_failed: {e}"))?
                    .filter_map(Result::ok)
                    .count();
                active_meta.mod_count = mod_count;
                active_meta.updated_at = now_secs();
                let active_dest = archive_path(dir, &active_id);
                write_archive(&active_dest, active_meta, mods_path)?;
                active_meta.compressed_size =
                    fs::metadata(&active_dest).map(|m| m.len()).unwrap_or(0);
            }
        }
    }

    let parent = mods_path
        .parent()
        .ok_or_else(|| "invalid_mods_path".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("create_parent_failed: {e}"))?;

    let staging = tempfile::tempdir_in(parent).map_err(|e| format!("staging_dir_failed: {e}"))?;
    extract_mods_from_archive(&archive, staging.path())?;

    let staged_mods = staging.path().join(MODS_PREFIX);
    if !staged_mods.is_dir() {
        fs::create_dir_all(&staged_mods).map_err(|e| format!("staged_mods_missing: {e}"))?;
    }

    // Move existing Mods folder aside before moving the new one in, so a failure
    // can roll back without losing the user's current mods.
    let backup_path = parent.join(format!(".amm-mods-backup-{}", Uuid::new_v4()));
    let had_existing = mods_path.exists();
    if had_existing {
        fs::rename(mods_path, &backup_path).map_err(|e| format!("backup_current_failed: {e}"))?;
    }

    if let Err(e) = fs::rename(&staged_mods, mods_path) {
        if had_existing {
            let _ = fs::rename(&backup_path, mods_path);
        }
        return Err(format!("swap_mods_failed: {e}"));
    }

    if had_existing {
        let _ = fs::remove_dir_all(&backup_path);
    }

    // Restore UMM Params.xml if the archive contains one and the target path exists.
    let staged_params = staging.path().join(UMM_PARAMS_ENTRY);
    if staged_params.is_file() {
        if let Some(target_params) = find_umm_params(mods_path) {
            let _ = fs::copy(&staged_params, target_params);
        }
    }

    index.active_id = Some(id.to_string());
    save_index(dir, &index)?;
    Ok(())
}

fn extract_mods_from_archive(archive: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| format!("open_archive_failed: {e}"))?;
    let decoder = zstd::Decoder::new(file).map_err(|e| format!("zstd_decode_failed: {e}"))?;
    let mut tar = tar::Archive::new(decoder);

    for entry in tar
        .entries()
        .map_err(|e| format!("read_tar_entries_failed: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("read_tar_entry_failed: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("invalid_entry_path: {e}"))?
            .into_owned();
        if !is_safe_path(&path) {
            return Err("unsafe_archive_path".to_string());
        }
        if path.starts_with(MODS_PREFIX) || path == Path::new(UMM_PARAMS_ENTRY) {
            entry
                .unpack_in(dest)
                .map_err(|e| format!("unpack_entry_failed: {e}"))?;
        }
    }
    Ok(())
}

pub fn rename_preset(dir: &Path, id: &str, new_name: &str) -> Result<PresetMeta, String> {
    let mut index = load_index(dir)?;
    let meta = index
        .presets
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("preset_not_found: {id}"))?;
    meta.name = new_name.to_string();
    meta.updated_at = now_secs();
    let updated = meta.clone();
    save_index(dir, &index)?;
    Ok(updated)
}

pub fn delete_preset(dir: &Path, id: &str) -> Result<String, String> {
    let mut index = load_index(dir)?;
    let before = index.presets.len();
    index.presets.retain(|p| p.id != id);
    if index.presets.len() == before {
        return Err(format!("preset_not_found: {id}"));
    }
    if index.active_id.as_deref() == Some(id) {
        index.active_id = None;
    }
    let archive = archive_path(dir, id);
    if archive.exists() {
        fs::remove_file(&archive).map_err(|e| format!("remove_archive_failed: {e}"))?;
    }
    save_index(dir, &index)?;
    Ok(id.to_string())
}

pub fn export_preset(dir: &Path, id: &str, dest_path: &Path) -> Result<String, String> {
    let src = archive_path(dir, id);
    if !src.is_file() {
        return Err(format!("preset_archive_missing: {id}"));
    }
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create_export_dir_failed: {e}"))?;
    }
    fs::copy(&src, dest_path).map_err(|e| format!("export_copy_failed: {e}"))?;
    Ok(dest_path.to_string_lossy().into_owned())
}

pub fn import_preset(dir: &Path, src_path: &Path) -> Result<PresetMeta, String> {
    if !src_path.is_file() {
        return Err("import_file_not_found".to_string());
    }
    let meta_in = read_and_validate_manifest(src_path)?;
    fs::create_dir_all(dir).map_err(|e| format!("create_dir_failed: {e}"))?;

    let new_id = Uuid::new_v4().to_string();
    let dest = archive_path(dir, &new_id);
    fs::copy(src_path, &dest).map_err(|e| format!("import_copy_failed: {e}"))?;

    let ts = now_secs();
    let meta = PresetMeta {
        id: new_id,
        name: meta_in.name,
        created_at: ts,
        updated_at: ts,
        mod_count: meta_in.mod_count,
        compressed_size: fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
    };

    let mut index = load_index(dir)?;
    index.presets.push(meta.clone());
    save_index(dir, &index)?;
    Ok(meta)
}

fn read_and_validate_manifest(archive: &Path) -> Result<PresetMeta, String> {
    let file = File::open(archive).map_err(|e| format!("open_archive_failed: {e}"))?;
    let decoder = zstd::Decoder::new(file).map_err(|e| format!("zstd_decode_failed: {e}"))?;
    let mut tar = tar::Archive::new(decoder);

    let mut manifest: Option<PresetMeta> = None;
    for entry in tar
        .entries()
        .map_err(|e| format!("read_tar_entries_failed: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("read_tar_entry_failed: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("invalid_entry_path: {e}"))?
            .into_owned();
        if !is_safe_path(&path) {
            return Err("unsafe_archive_path".to_string());
        }
        if path == Path::new(MANIFEST_ENTRY) {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("read_manifest_failed: {e}"))?;
            manifest = Some(
                serde_json::from_slice(&buf).map_err(|e| format!("parse_manifest_failed: {e}"))?,
            );
        }
    }
    manifest.ok_or_else(|| "missing_preset_manifest".to_string())
}

/// List top-level mod folder/file names inside a preset's `.tar.zst` archive.
pub fn list_preset_mods(dir: &Path, id: &str) -> Result<Vec<String>, String> {
    let archive = archive_path(dir, id);
    if !archive.is_file() {
        return Err(format!("preset_archive_missing: {id}"));
    }
    let file = File::open(&archive).map_err(|e| format!("open_archive_failed: {e}"))?;
    let decoder = zstd::Decoder::new(file).map_err(|e| format!("zstd_decode_failed: {e}"))?;
    let mut tar = tar::Archive::new(decoder);

    let mut names = std::collections::BTreeSet::new();
    for entry in tar
        .entries()
        .map_err(|e| format!("read_tar_entries_failed: {e}"))?
    {
        let entry = entry.map_err(|e| format!("read_tar_entry_failed: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("invalid_entry_path: {e}"))?
            .into_owned();
        if let Ok(rel) = path.strip_prefix(MODS_PREFIX) {
            if let Some(first) = rel.components().next() {
                names.insert(first.as_os_str().to_string_lossy().into_owned());
            }
        }
    }
    Ok(names.into_iter().collect())
}

/// Remove a top-level mod folder/file from a preset's `.tar.zst` archive and update `presets.json`.
pub fn remove_mod_from_preset(dir: &Path, id: &str, mod_name: &str) -> Result<PresetMeta, String> {
    let archive = archive_path(dir, id);
    if !archive.is_file() {
        return Err(format!("preset_archive_missing: {id}"));
    }
    let staging = tempfile::tempdir().map_err(|e| format!("staging_dir_failed: {e}"))?;
    extract_mods_from_archive(&archive, staging.path())?;

    let target = staging.path().join(MODS_PREFIX).join(mod_name);
    if target.is_dir() {
        fs::remove_dir_all(&target).map_err(|e| format!("remove_mod_failed: {e}"))?;
    } else if target.is_file() {
        fs::remove_file(&target).map_err(|e| format!("remove_mod_failed: {e}"))?;
    }

    let staged_mods = staging.path().join(MODS_PREFIX);
    if !staged_mods.is_dir() {
        fs::create_dir_all(&staged_mods).map_err(|e| format!("staged_mods_missing: {e}"))?;
    }
    let mod_count = fs::read_dir(&staged_mods)
        .map_err(|e| format!("read_mods_dir_failed: {e}"))?
        .filter_map(Result::ok)
        .count();

    let mut index = load_index(dir)?;
    let meta = index
        .presets
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("preset_not_found: {id}"))?;
    meta.mod_count = mod_count;
    meta.updated_at = now_secs();
    write_archive(&archive, meta, &staged_mods)?;
    meta.compressed_size = fs::metadata(&archive).map(|m| m.len()).unwrap_or(0);
    let updated = meta.clone();
    save_index(dir, &index)?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_restore_export_import_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let presets_dir = tmp.path().join("presets");
        let mods_dir = tmp.path().join("Mods");
        fs::create_dir_all(mods_dir.join("CoolMod"))?;
        fs::write(mods_dir.join("CoolMod/Info.json"), r#"{"Id":"CoolMod"}"#)?;

        let created = create_preset(&presets_dir, "Test Preset", &mods_dir)?;
        assert_eq!(created.name, "Test Preset");
        assert_eq!(created.mod_count, 1);
        assert!(created.compressed_size > 0);

        // Modify Mods folder, then restore preset
        fs::remove_dir_all(mods_dir.join("CoolMod"))?;
        fs::write(mods_dir.join("OtherMod.txt"), "temp")?;

        apply_preset(&presets_dir, &created.id, &mods_dir)?;
        assert!(mods_dir.join("CoolMod/Info.json").is_file());
        assert!(!mods_dir.join("OtherMod.txt").exists());

        // Rename
        let renamed = rename_preset(&presets_dir, &created.id, "Renamed")?;
        assert_eq!(renamed.name, "Renamed");

        // Export & import
        let exported_file = tmp.path().join("export.tar.zst");
        export_preset(&presets_dir, &created.id, &exported_file)?;
        assert!(exported_file.is_file());

        let imported = import_preset(&presets_dir, &exported_file)?;
        assert_ne!(imported.id, created.id);
        assert_eq!(imported.mod_count, 1);

        // Delete
        delete_preset(&presets_dir, &created.id)?;
        let index = load_index(&presets_dir)?;
        assert_eq!(index.presets.len(), 1);
        assert_eq!(index.presets[0].id, imported.id);
        Ok(())
    }
}
