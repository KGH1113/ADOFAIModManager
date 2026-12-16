//! Only verified bytes survive a restart. The updater still owns verification
//! and all network writes in a fresh, disposable download directory.
use gpui_updater::{Release, Version};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub(super) fn directory(format: &str) -> Option<PathBuf> {
    let channel = if cfg!(feature = "test-updates") {
        "test-updates"
    } else {
        "updates"
    };
    Some(
        dirs::cache_dir()?
            .join("com.kgh.ADOFAIModManager")
            .join(channel)
            .join(std::env::consts::ARCH)
            .join(format),
    )
}

// Cache access is optional. A second instance or an unwritable cache must
// never block an ordinary verified download.
pub(super) struct Cache {
    root: PathBuf,
    lock: File,
}

fn private_directory(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(path)?;
    #[cfg(windows)]
    let plain = crate::updater::windows::plain_dir(path);
    #[cfg(not(windows))]
    let plain = fs::symlink_metadata(path)?.is_dir();
    if !plain {
        return Err(io::Error::other("invalid update cache directory"));
    }
    Ok(())
}

impl Cache {
    pub(super) fn open(root: &Path) -> io::Result<Self> {
        private_directory(root)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join("cache.lock"))?;
        lock.try_lock()?;
        // A crash during a cross-volume local copy can leave this file.
        let _ = fs::remove_file(root.join("copying"));
        Ok(Self {
            root: root.to_owned(),
            lock,
        })
    }

    fn path(&self, version: &Version) -> PathBuf {
        self.root.join(format!("verified-{version}"))
    }

    pub(super) fn remove(&self, version: &Version) {
        let _ = fs::remove_file(self.path(version));
    }

    // Only call with a fresh, authenticated manifest. A failed check or
    // offline launch must leave the previously verified download alone.
    pub(super) fn prune(&self, keep: Option<&Version>) {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if let Some(version) = name
                .to_str()
                .and_then(|s| s.strip_prefix("verified-"))
                .and_then(|s| Version::parse(s).ok())
                && Some(&version) != keep
            {
                self.remove(&version);
            }
        }
    }

    pub(super) fn seed(&self, release: &Release, stage: &Path) -> io::Result<()> {
        self.prune(Some(&release.version));
        let candidate = self.path(&release.version);
        let meta = fs::symlink_metadata(&candidate)?;
        if !meta.is_file() || meta.len() != release.asset.size {
            self.remove(&release.version);
            return Ok(());
        }
        // Never hard-link untrusted cached bytes into the download directory.
        // On failed reuse the engine can truncate its target and fetch anew.
        let dir = stage.join("download");
        private_directory(&dir)?;
        let mut dest = File::create_new(dir.join(&release.asset.name))?;
        io::copy(
            &mut File::open(candidate)?.take(release.asset.size),
            &mut dest,
        )?;
        Ok(())
    }

    pub(super) fn publish(&self, version: &Version, verified: &Path) -> io::Result<()> {
        let dest = self.path(version);
        let pending = self.root.join("copying");
        // Usually Temp and the user cache share a volume. If they don't,
        // finish copying locally before publishing the verified filename.
        if fs::hard_link(verified, &pending).is_err() {
            let mut out = File::create_new(&pending)?;
            io::copy(&mut File::open(verified)?, &mut out)?;
        }
        fs::rename(pending, dest)
    }
}

impl Drop for Cache {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.root.join("copying"));
        // Release explicitly so a concurrent fork cannot delay the next
        // attempt until its inherited descriptors are closed.
        let _ = self.lock.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_cleanup_requires_the_lock_and_preserves_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let cache = Cache::open(root).unwrap();
        let version = Version::new(0, 4, 1);
        fs::write(root.join("copying"), b"active").unwrap();
        fs::write(root.join("verified-other"), b"other").unwrap();
        fs::write(cache.path(&version), b"waiting").unwrap();
        assert!(Cache::open(root).is_err());
        assert!(root.join("copying").exists());
        drop(cache);

        let next = Cache::open(root).unwrap();
        assert!(!root.join("copying").exists());
        assert!(next.path(&version).exists());
        next.prune(None);
        assert!(!next.path(&version).exists());
        assert!(root.join("verified-other").exists());
    }
}
