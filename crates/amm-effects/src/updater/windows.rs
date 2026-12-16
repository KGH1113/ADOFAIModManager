//! NSIS outlives AMM. Windows can keep its image locked even after /R has
//! launched the replacement app. Keep partial, verified, and handed-off
//! files distinct so neither a startup sweep nor uninstall removes consent-pending updates.
use gpui_updater::Version;
use std::fs;
use std::io;
use std::path::Path;

const PREFIX: &str = "amm-nsis-";
const INSTALLER: &str = "AMM-setup.exe";
const VERIFIED: &str = "verified-setup.exe";
const LOCK: &str = "download.lock";

pub(super) fn stage_in(root: &Path) -> io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(PREFIX)
        .rand_bytes(16)
        .tempdir_in(root)
}

// Acquire before the engine creates download/. A crash releases the OS lock,
// even when the background transfer and its TempDir never get dropped.
pub(super) fn begin_download(stage: &Path) -> io::Result<fs::File> {
    let mut options = fs::File::options();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Also prevent the NSIS uninstaller from deleting a live lock.
        options.share_mode(0);
    }
    let guard = options.open(stage.join(LOCK))?;
    guard.try_lock()?;
    Ok(guard)
}

// A final uninstall can reclaim abandoned stages. Keep the original lock
// through consent and handoff so it cannot reclaim a live one.
pub(super) struct Verified {
    path: std::path::PathBuf,
    _lock: fs::File,
}

impl AsRef<Path> for Verified {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

pub(super) fn stage_verified(stage: &Path, file: &Path, lock: fs::File) -> io::Result<Verified> {
    let ready = stage.join(VERIFIED);
    fs::rename(file, &ready)?;
    Ok(Verified {
        path: ready,
        _lock: lock,
    })
}

pub(super) fn handoff(
    root: &Path,
    download: &Path,
    launch: impl FnOnce(&Path) -> io::Result<()>,
) -> gpui_updater::Result<()> {
    // Publish the cleanup name only on install. A spawn failure must leave
    // the verified download available for the Retry button.
    let installer = root.join(INSTALLER);
    fs::rename(download, &installer)?;
    if let Err(error) = launch(&installer) {
        fs::rename(&installer, download)?;
        const ERROR_CANCELLED: i32 = 1223;
        if error.raw_os_error() == Some(ERROR_CANCELLED) {
            return Err(gpui_updater::Error::Cancelled);
        }
        return Err(error.into());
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

pub(super) fn plain_dir(path: &Path) -> bool {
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

fn release_stale_lock(stage: &Path) -> bool {
    let lock = stage.join(LOCK);
    match fs::symlink_metadata(&lock) {
        Err(err) => return err.kind() == io::ErrorKind::NotFound,
        Ok(meta) if meta.is_file() => {}
        _ => return false,
    }
    let Ok(handle) = fs::File::options().write(true).open(&lock) else {
        return false;
    };
    if handle.try_lock().is_err() {
        return false;
    }
    drop(handle);
    fs::remove_file(lock).is_ok()
}

// Only remove the known installer names from download/. This also covers
// d008989, where a retry wrote its partial body under the final asset name.
// The caller either owns the transfer (cancel) or checked its lock (startup).
pub(super) fn remove_partial(stage: &Path) -> bool {
    let download = stage.join("download");
    if !plain_dir(stage) || !plain_dir(&download) {
        return false;
    }
    let Ok(entries) = fs::read_dir(&download) else {
        return false;
    };
    let mut locked = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(version) = name
            .to_str()
            .and_then(|n| n.strip_prefix("ADOFAI.Mod.Manager_"))
            .and_then(|n| n.strip_suffix("_x64-setup.exe"))
        else {
            continue;
        };
        if Version::parse(version).is_ok()
            && entry.file_type().is_ok_and(|t| t.is_file())
            && fs::remove_file(entry.path()).is_err()
        {
            locked = true;
        }
    }
    let _ = fs::remove_dir(download);
    locked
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
            if directory.starts_with(PREFIX)
                && (plain_dir(&dir.join("download")) || dir.join(LOCK).exists())
                && release_stale_lock(&dir)
            {
                locked |= remove_partial(&dir);
                let _ = fs::remove_dir(&dir);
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

    const NAME: &str = "ADOFAI.Mod.Manager_0.4.1_x64-setup.exe";
    const PARTIAL_SIZE: usize = 2_058_979;

    fn staged_file(stage: &Path) -> std::path::PathBuf {
        let download = stage.join("download");
        fs::create_dir(&download).unwrap();
        let file = download.join(NAME);
        fs::write(&file, b"test bytes").unwrap();
        file
    }

    #[test]
    fn cancel_removes_only_incomplete_bytes_and_startup_skips_active_work() {
        let temp = tempfile::tempdir().unwrap();
        let stage = stage_in(temp.path()).unwrap();
        let guard = begin_download(stage.path()).unwrap();
        let path = staged_file(stage.path());
        let running = Version::new(0, 4, 0);
        remove_leftovers(temp.path(), &running);
        assert!(path.exists());
        remove_partial(stage.path());
        assert!(!path.exists());
        // The retry test can concurrently fork here on macOS. Explicitly
        // unlock before simulating an exited process in this test.
        guard.unlock().unwrap();
        drop(guard);
        let abandoned = stage.keep();
        remove_leftovers(temp.path(), &running);
        assert!(!abandoned.exists());

        // Pre-W6 interrupted installers had no lock.
        let old = stage_in(temp.path()).unwrap().keep();
        staged_file(&old);
        let ready = stage_in(temp.path()).unwrap();
        let guard = begin_download(ready.path()).unwrap();
        let verified = stage_verified(ready.path(), &staged_file(ready.path()), guard).unwrap();
        assert!(!release_stale_lock(ready.path()));
        remove_partial(ready.path());
        remove_leftovers(temp.path(), &running);
        assert!(!old.exists());
        assert_eq!(fs::read(verified).unwrap(), b"test bytes");
    }

    #[test]
    fn interrupted_retry_is_cleaned_on_restart() {
        // Exit a child *during* its second response, without unwinding the
        // lock guard or TempDir. The parent runs the same startup sweep.
        const CHILD: &str = "AMM_TEST_INTERRUPTED_RETRY_DIR";
        if let Some(root) = std::env::var_os(CHILD) {
            interrupt_second_response(Path::new(&root));
            panic!("retry was not interrupted");
        }
        let temp = tempfile::tempdir().unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "updater::windows::tests::interrupted_retry_is_cleaned_on_restart",
                "--nocapture",
            ])
            .env(CHILD, temp.path())
            .output()
            .unwrap();
        assert_eq!(
            child.status.code(),
            Some(77),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
        let stage = fs::read_dir(temp.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            fs::metadata(stage.join("download").join(NAME))
                .unwrap()
                .len(),
            PARTIAL_SIZE as u64
        );
        remove_leftovers(temp.path(), &Version::new(0, 4, 0));
        assert!(!stage.exists());
    }

    fn interrupt_second_response(root: &Path) {
        use gpui_updater::{
            Asset, EngineConfig, HttpOptions, Release, StaticManifestSource, UpdateEngine,
            Verification,
        };
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/installer", listener.local_addr().unwrap());
        let size = PARTIAL_SIZE + 1;
        std::thread::spawn(move || {
            for bytes in [7, PARTIAL_SIZE] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                    line.clear();
                }
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                stream.write_all(&vec![42; bytes]).unwrap();
                if bytes == PARTIAL_SIZE {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
            }
        });
        let stage = stage_in(root).unwrap();
        let _guard = begin_download(stage.path()).unwrap();
        let engine = UpdateEngine::new(
            StaticManifestSource::new(&url),
            EngineConfig::new(Version::new(0, 4, 0))
                .http(HttpOptions::new().no_proxy())
                .install_root(stage.path().join("app"))
                .download_dir(stage.path().join("download"))
                .verification(Verification::Off),
        );
        let release = Release::new(Version::new(0, 4, 1), Asset::new(NAME, url, size as u64));
        engine
            .download(&release, |written, _| {
                if written == PARTIAL_SIZE as u64 {
                    std::process::exit(77);
                }
            })
            .unwrap();
    }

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
        assert!(matches!(
            handoff(stage.path(), &file, |_| Err(io::Error::from_raw_os_error(
                1223
            ))),
            Err(gpui_updater::Error::Cancelled)
        ));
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
