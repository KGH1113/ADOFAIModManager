//! A per-profile kernel lock and a small inbox, shared by CLI and file associations.
//! Even an empty launch asks the primary window to come to the front.
use std::{
    fs::{self, File, TryLockError},
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAX_BATCH: u64 = 1024 * 1024;
pub struct Instance {
    _lock: File,
    inbox: PathBuf,
}

impl Instance {
    pub fn acquire(dir: &Path, files: &[PathBuf]) -> io::Result<Option<Self>> {
        let inbox = dir.join("open-files");
        fs::create_dir_all(&inbox)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("app.lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self { _lock: lock, inbox })),
            Err(TryLockError::Error(error)) => Err(error),
            Err(TryLockError::WouldBlock) => {
                let mut tmp = tempfile::Builder::new()
                    .prefix("amm-")
                    .tempfile_in(&inbox)?;
                serde_json::to_writer(&mut tmp, files)?;
                if tmp.as_file().metadata()?.len() > MAX_BATCH {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Too many files",
                    ));
                }
                let ready = tmp.path().with_extension("json");
                tmp.persist_noclobber(ready)?;
                Ok(None)
            }
        }
    }

    /// Reject incomplete messages, symlinks and unrelated files. Consumers still
    /// inspect every archive and request confirmation before installation.
    pub fn drain(&self) -> io::Result<Option<Vec<PathBuf>>> {
        let mut batch = None;
        for entry in fs::read_dir(&self.inbox)? {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type()?.is_file()
                || !entry.file_name().to_string_lossy().starts_with("amm-")
                || path.extension().is_none_or(|ext| ext != "json")
            {
                continue;
            }
            let data = File::open(&path)?.take(MAX_BATCH);
            let paths = serde_json::from_reader::<_, Vec<PathBuf>>(data);
            fs::remove_file(path)?;
            if let Ok(paths) = paths {
                batch.get_or_insert_with(Vec::new).extend(paths);
            }
        }
        Ok(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forward_to_original_instance_and_release_lock_on_exit() {
        let folder = tempfile::tempdir().unwrap();
        let first = Instance::acquire(folder.path(), &[]).unwrap().unwrap();
        let paths = vec![folder.path().join("얼불춤 1.zip")];
        assert!(Instance::acquire(folder.path(), &paths).unwrap().is_none());
        assert_eq!(first.drain().unwrap(), Some(paths));
        assert_eq!(first.drain().unwrap(), None);
        assert!(Instance::acquire(folder.path(), &[]).unwrap().is_none());
        assert_eq!(first.drain().unwrap(), Some(vec![]));
        drop(first);
        assert!(Instance::acquire(folder.path(), &[]).unwrap().is_some());
    }
}
