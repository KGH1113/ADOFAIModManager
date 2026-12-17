use super::{ACCOUNT, LegacyData, PREFERENCES, decode, regular_file, utf16};
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn read(root: &Path) -> Option<LegacyData> {
    let mut candidates = Vec::new();
    // WebKit's newer per-origin layout uses two opaque, salted directory names.
    for folder in ["Default", "storage"] {
        for top in subdirs(&root.join(folder)) {
            for site in subdirs(&top) {
                let origin = site.join("origin");
                if origin.exists() && !is_tauri_origin(&origin) {
                    continue;
                }
                candidates.push(site.join("LocalStorage/localstorage.sqlite3"));
            }
        }
    }
    for folder in ["LocalStorage", "localstorage"] {
        candidates.push(root.join(folder).join("tauri_localhost_0.localstorage"));
    }
    candidates.iter().find_map(|path| read_database(path))
}

fn subdirs(root: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|ty| ty.is_dir()))
        .map(|entry| entry.path())
}

fn is_tauri_origin(path: &Path) -> bool {
    // Binary WebKit origins include length-prefixed scheme and host strings.
    regular_file(path)
        && fs::read(path).is_ok_and(|bytes| {
            [b"tauri".as_slice(), b"localhost"]
                .iter()
                .all(|word| bytes.windows(word.len()).any(|slice| slice == *word))
        })
}

fn read_database(source: &Path) -> Option<LegacyData> {
    if !regular_file(source) {
        return None;
    }
    let mut builder = tempfile::Builder::new();
    builder.prefix("amm-legacy-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let temp = builder.tempdir().ok()?;
    let snapshot = temp.path().join("store.sqlite");
    fs::copy(source, &snapshot).ok()?;
    // A committed preference can still be in the WAL. Let SQLite rebuild
    // its shared-memory index in the private directory, never at the source.
    let wal = source.with_file_name(format!("{}-wal", source.file_name()?.to_str()?));
    if wal.try_exists().ok()? {
        if !regular_file(&wal) {
            return None;
        }
        fs::copy(wal, temp.path().join("store.sqlite-wal")).ok()?;
    }
    let db = Connection::open_with_flags(snapshot, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")
        .ok()?;
    let get = |key: &str| {
        db.query_row("SELECT value FROM ItemTable WHERE key = ?1", [key], |row| {
            Ok(match row.get_ref(0)? {
                ValueRef::Blob(bytes) => utf16(bytes.strip_prefix(&[0xff, 0xfe]).unwrap_or(bytes)),
                ValueRef::Text(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
                _ => None,
            })
        })
        .ok()
        .flatten()
    };
    decode(get(PREFERENCES), get(ACCOUNT))
}
