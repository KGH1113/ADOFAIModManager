//! NSIS outlives AMM. Windows can keep its image locked even after /R has
//! launched the replacement app. Only collect installers handed off to NSIS,
//! never a deferred download or an unrelated file.
use gpui_updater::Version;
use std::fs;
use std::io;
use std::path::Path;

const PREFIX: &str = "amm-nsis-";
const INSTALLER: &str = "AMM-setup.exe";

pub(super) fn stage_in(root: &Path) -> io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(PREFIX)
        .rand_bytes(16)
        .tempdir_in(root)
}

pub(super) fn handoff(
    root: &Path,
    download: &Path,
    launch: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    // Publish the cleanup name only on install. A spawn failure must leave
    // the verified download available for the Retry button.
    let installer = root.join(INSTALLER);
    fs::rename(download, &installer)?;
    if let Err(error) = launch(&installer) {
        fs::rename(&installer, download)?;
        return Err(error);
    }
    Ok(())
}

fn random(s: &str, length: usize) -> bool {
    s.len() == length && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn installer_name(directory: &str) -> Option<String> {
    if let Some(suffix) = directory.strip_prefix(PREFIX) {
        return random(suffix, 16).then(|| INSTALLER.to_owned());
    }
    // Tauri 2.12 keeps its installer in a product- and version-specific
    // directory. Require matching stable versions in both names.
    let (version, suffix) = directory
        .strip_prefix("ADOFAI Mod Manager-")?
        .split_once("-updater-")?;
    let parsed = Version::parse(version).ok()?;
    (random(suffix, 6) && parsed.pre.is_empty() && parsed.build.is_empty())
        .then(|| format!("ADOFAI Mod Manager-{version}-installer.exe"))
}

fn plain_dir(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reject junctions as well as symbolic links.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    meta.is_dir()
}

fn remove_leftovers(root: &Path, running: &Version) -> bool {
    let Ok(entries) = fs::read_dir(root) else {
        return false;
    };
    let mut locked = false;
    for entry in entries.flatten() {
        let dir = entry.path();
        let basename = entry.file_name();
        let Some(directory) = basename.to_str() else {
            continue;
        };
        let installer = if let Some(name) = installer_name(directory) {
            if !plain_dir(&dir) {
                continue;
            }
            dir.join(name)
        } else if directory.strip_prefix(".tmp").is_some_and(|s| random(s, 6)) {
            // Pre-fix GPUI used generic .tmpXXXXXX directories. Limit cleanup
            // to the exact installer name of the version already running.
            let download = dir.join("download");
            if !plain_dir(&dir) || !plain_dir(&download) {
                continue;
            }
            download.join(format!("ADOFAI.Mod.Manager_{running}_x64-setup.exe"))
        } else {
            continue;
        };
        if !fs::symlink_metadata(&installer).is_ok_and(|m| m.is_file()) {
            continue;
        }
        if fs::remove_file(installer).is_err() {
            locked = true;
            continue;
        }
        // Non-recursive only: preserve unexpected files and subdirectories.
        if (directory.starts_with(PREFIX) || directory.starts_with(".tmp"))
            && plain_dir(&dir.join("download"))
        {
            let _ = fs::remove_dir(dir.join("download"));
        }
        let _ = fs::remove_dir(&dir);
    }
    locked
}

#[cfg(windows)]
pub(super) async fn cleanup(running: Version) {
    let root = std::env::temp_dir();
    for delay in [0, 1, 2, 4] {
        if delay > 0 {
            gpui::Timer::after(std::time::Duration::from_secs(delay)).await;
        }
        if !remove_leftovers(&root, &running) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_handed_off_images_are_collected_and_failed_spawn_can_retry() {
        let temp = tempfile::tempdir().unwrap();
        let stage = stage_in(temp.path()).unwrap();
        let download = stage.path().join("download");
        fs::create_dir(&download).unwrap();
        let file = download.join("test-setup.exe");
        fs::write(&file, b"verified").unwrap();
        remove_leftovers(temp.path(), &Version::new(0, 4, 1));
        assert!(file.is_file());
        assert!(
            handoff(stage.path(), &file, |_| Err(
                io::ErrorKind::PermissionDenied.into()
            ))
            .is_err()
        );
        assert_eq!(fs::read(&file).unwrap(), b"verified");
        handoff(stage.path(), &file, |path| {
            assert_eq!(fs::read(path)?, b"verified");
            Ok(())
        })
        .unwrap();
        let abandoned = stage.keep();
        assert!(!remove_leftovers(temp.path(), &Version::new(0, 4, 1)));
        assert!(!abandoned.exists());
    }

    #[test]
    fn legacy_cleanup_preserves_mismatched_versions_unrelated_files_and_links() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let legacy = root.join("ADOFAI Mod Manager-0.4.0-updater-06MrJs");
        fs::create_dir(&legacy).unwrap();
        let installer = legacy.join("ADOFAI Mod Manager-0.4.0-installer.exe");
        let other = legacy.join("ADOFAI Mod Manager-0.4.1-installer.exe");
        let generic = root.join(".tmpHDq3uJ");
        fs::create_dir_all(generic.join("download")).unwrap();
        let previous = generic.join("download/ADOFAI.Mod.Manager_0.4.1_x64-setup.exe");
        let deferred = generic.join("download/ADOFAI.Mod.Manager_0.4.2_x64-setup.exe");
        fs::write(&previous, []).unwrap();
        fs::write(&deferred, []).unwrap();
        for file in [installer.clone(), other.clone(), generic.join(INSTALLER)] {
            fs::write(file, []).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&generic, root.join("amm-nsis-0123456789abcdef")).unwrap();
        assert!(!remove_leftovers(root, &Version::new(0, 4, 1)));
        assert!(!installer.exists());
        assert!(!previous.exists());
        assert!(deferred.is_file());
        assert!(other.is_file());
        assert!(generic.join(INSTALLER).is_file());
    }

    #[cfg(windows)]
    #[test]
    fn running_installer_is_retried_after_unlock() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = tempfile::tempdir().unwrap();
        let dir = stage_in(root.path()).unwrap().keep();
        let path = dir.join(INSTALLER);
        fs::write(&path, []).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        assert!(remove_leftovers(root.path(), &Version::new(0, 4, 1)));
        assert!(path.exists());
        drop(lock);
        assert!(!remove_leftovers(root.path(), &Version::new(0, 4, 1)));
        assert!(!dir.exists());
    }
}
