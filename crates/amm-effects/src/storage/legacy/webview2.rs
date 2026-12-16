use super::{ACCOUNT, LegacyData, PREFERENCES, decode, leveldb, regular_file, utf16};
use std::{fs, path::Path};

#[derive(Default)]
struct Latest {
    sequence: Option<u64>,
    value: Option<String>,
}

pub(super) fn read(root: &Path) -> Option<LegacyData> {
    let mut preferences = Latest::default();
    let mut account = Latest::default();
    let mut visit = |seq: u64, key: &[u8], value: Option<&[u8]>| {
        let Some(key) = key.strip_prefix(b"_http://tauri.localhost\0") else {
            return;
        };
        if key.len() > 1 + 2 * PREFERENCES.len().max(ACCOUNT.len()) {
            return;
        }
        let slot = match string(key).as_deref() {
            Some(PREFERENCES) => &mut preferences,
            Some(ACCOUNT) => &mut account,
            _ => return,
        };
        // A deletion or unreadable replacement must supersede the earlier value.
        if slot.sequence.is_none_or(|old| seq > old) {
            slot.sequence = Some(seq);
            slot.value = value.and_then(string);
        }
    };
    for entry in fs::read_dir(root).ok()? {
        let path = entry.ok()?.path();
        let parse = match path.extension().and_then(|s| s.to_str()) {
            Some("log") => leveldb::log,
            Some("ldb" | "sst") => leveldb::table,
            _ => continue,
        };
        if !regular_file(&path) {
            return None;
        }
        // Parse a memory copy. No LevelDB client opens the directory or its LOCK.
        parse(&fs::read(&path).ok()?, &mut visit)?;
    }
    decode(preferences.value, account.value)
}

fn string(encoded: &[u8]) -> Option<String> {
    match encoded.split_first()? {
        (0, bytes) => utf16(bytes),
        (1, bytes) => Some(bytes.iter().copied().map(char::from).collect()),
        _ => None,
    }
}
