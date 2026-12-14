use super::{ACCOUNT, LegacyData, PREFERENCES, decode, regular_file, utf16};
use leveldb_core::{Record, parse_log_bytes, parse_table_bytes};
use std::{fs, path::Path};

pub(super) fn read(root: &Path) -> Option<LegacyData> {
    let mut preferences = None;
    let mut account = None;
    for entry in fs::read_dir(root).ok()? {
        let path = entry.ok()?.path();
        let parse = match path.extension().and_then(|s| s.to_str()) {
            Some("log") => parse_log_bytes,
            Some("ldb" | "sst") => parse_table_bytes,
            _ => continue,
        };
        if !regular_file(&path) {
            return None;
        }
        // Parse a memory copy. No LevelDB client opens the directory or its LOCK.
        let bytes = fs::read(&path).ok()?;
        for record in parse(&bytes, &path).ok()? {
            let Some(key) = record.key.strip_prefix(b"_http://tauri.localhost\0") else {
                continue;
            };
            let slot: &mut Option<Record> = match string(key).as_deref() {
                Some(PREFERENCES) => &mut preferences,
                Some(ACCOUNT) => &mut account,
                _ => continue,
            };
            // Select the latest record *before* decoding its value. A tombstone
            // or malformed replacement must never resurrect an earlier account.
            if slot.as_ref().is_none_or(|old| record.seq > old.seq) {
                *slot = Some(record);
            }
        }
    }
    let value = |record: Record| {
        if record.deleted {
            None
        } else {
            string(&record.value)
        }
    };
    decode(preferences.and_then(value), account.and_then(value))
}

fn string(encoded: &[u8]) -> Option<String> {
    match encoded.split_first()? {
        (0, bytes) => utf16(bytes),
        (1, bytes) => Some(bytes.iter().copied().map(char::from).collect()),
        _ => None,
    }
}
