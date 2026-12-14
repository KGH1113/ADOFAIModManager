use super::*;
use integer_encoding::VarInt;
use rusqlite::Connection;
use std::{collections::BTreeMap, ffi::OsString, fs};

const PREFS: &str = r#"{"version":1,"state":{"completed":true,"welcomeSeen":false,"autoUpdate":false,"gamePath":"/테스트/🎵","language":"ko"}}"#;
const PICK: &str = r#"{"id":"000123","path":"/테스트/🎵"}"#;

fn check(data: LegacyData) {
    let prefs = data.preferences.unwrap();
    assert!(prefs.completed && prefs.welcome_seen);
    assert!(!prefs.auto_update);
    assert_eq!(prefs.game_path.as_deref(), Some("/테스트/🎵"));
    assert_eq!(prefs.language, Language::Ko);
    let account = data.steam_account.unwrap();
    assert_eq!(account.id, "000123");
    assert_eq!(account.path, "/테스트/🎵");
}

#[test]
fn matches_the_preferences_merge_and_preserves_partial_entries() {
    for (tag, language) in [
        ("system", Language::System),
        ("unknown", Language::System),
        ("ko", Language::Ko),
        ("en", Language::En),
        ("zh", Language::Zh),
        ("es", Language::Es),
    ] {
        let state = serde_json::json!({"state":{"language":tag,"gamePath":false,"completed":1,"autoUpdate":"false"}});
        let prefs = parse_preferences(&state.to_string()).unwrap();
        assert!(!prefs.completed && !prefs.welcome_seen && prefs.auto_update);
        assert_eq!(prefs.language, language);
        assert_eq!(prefs.game_path, None);
    }
    let prefs = parse_preferences(r#"{"state":{"welcomeSeen":true}}"#).unwrap();
    assert!(prefs.welcome_seen && !prefs.completed);
    assert!(parse_preferences(r#"{"state":{},"version":2}"#).is_none());
    assert!(parse_preferences(r#"{"state":null}"#).is_none());
    assert!(parse_account(r#"{"id":123,"path":"x"}"#).is_none());
    assert!(parse_account(r#"{"id":"123","path":""}"#).is_none());
    assert!(
        decode(Some("{".into()), Some(PICK.into()))
            .unwrap()
            .preferences
            .is_none()
    );
    assert!(
        decode(Some(PREFS.into()), Some("null".into()))
            .unwrap()
            .steam_account
            .is_none()
    );
}

fn unicode(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn snapshot(path: &Path) -> BTreeMap<OsString, Vec<u8>> {
    fs::read_dir(path)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.file_name(), fs::read(entry.path()).unwrap())
        })
        .collect()
}

fn database(path: &Path) -> Connection {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TABLE ItemTable(key TEXT UNIQUE, value BLOB NOT NULL);")
        .unwrap();
    db
}

#[test]
fn macos_reads_committed_wal_without_touching_live_sqlite_files() {
    let root = tempfile::tempdir().unwrap();
    let site = root.path().join("Default/opaque/opaque");
    let dir = site.join("LocalStorage");
    let db = database(&dir.join("localstorage.sqlite3"));
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    db.execute(
        "INSERT INTO ItemTable VALUES (?1, ?2)",
        (PREFERENCES, unicode(PREFS)),
    )
    .unwrap();
    db.execute(
        "INSERT INTO ItemTable VALUES (?1, ?2)",
        (ACCOUNT, unicode(PICK)),
    )
    .unwrap();
    fs::write(site.join("origin"), b"tauri\0localhost").unwrap();
    let files = snapshot(&dir);
    assert!(dir.join("localstorage.sqlite3-wal").exists());
    check(webkit::read(root.path()).unwrap());
    assert_eq!(snapshot(&dir), files);
    fs::write(site.join("origin"), b"http\0localhost").unwrap();
    assert!(webkit::read(root.path()).is_none());
}

#[test]
fn linux_reads_webkitgtk_and_recovers_a_single_valid_entry() {
    let root = tempfile::tempdir().unwrap();
    let path = root
        .path()
        .join("localstorage/tauri_localhost_0.localstorage");
    let db = database(&path);
    db.execute(
        "INSERT INTO ItemTable VALUES (?1, ?2)",
        (PREFERENCES, PREFS),
    )
    .unwrap();
    db.execute(
        "INSERT INTO ItemTable VALUES (?1, ?2)",
        (ACCOUNT, unicode(PICK)),
    )
    .unwrap();
    check(webkit::read(root.path()).unwrap());
    db.execute("UPDATE ItemTable SET value=x'00d8' WHERE key=?1", [ACCOUNT])
        .unwrap();
    let data = webkit::read(root.path()).unwrap();
    assert!(data.steam_account.is_none() && data.preferences.is_some());
    drop(db);
    let new_dir = root.path().join("storage/top/client/LocalStorage");
    fs::create_dir_all(&new_dir).unwrap();
    fs::rename(path, new_dir.join("localstorage.sqlite3")).unwrap();
    assert!(webkit::read(root.path()).unwrap().preferences.is_some());
}

fn wide(value: &str) -> Vec<u8> {
    [vec![0], unicode(value)].concat()
}

fn chrome_key(value: &str) -> Vec<u8> {
    [
        b"_http://tauri.localhost\0\x01".as_slice(),
        value.as_bytes(),
    ]
    .concat()
}

// Build synthetic LevelDB record bytes so even the tests need no database writer.
fn masked(data: &[u8]) -> [u8; 4] {
    crc32c::crc32c(data)
        .rotate_right(15)
        .wrapping_add(0xa282ead8)
        .to_le_bytes()
}

fn wal(seq: u64, changes: &[(&[u8], Option<&[u8]>)]) -> Vec<u8> {
    let mut batch = seq.to_le_bytes().to_vec();
    batch.extend((changes.len() as u32).to_le_bytes());
    for (key, value) in changes {
        batch.push(u8::from(value.is_some()));
        for item in [Some(*key), *value].into_iter().flatten() {
            batch.extend(item.len().encode_var_vec());
            batch.extend(item);
        }
    }
    let mut out = Vec::new();
    let chunks = batch.chunks(32768 - 7);
    let total = chunks.len();
    for (i, chunk) in chunks.enumerate() {
        let kind = match (i == 0, i == total - 1) {
            (true, true) => 1,
            (true, _) => 2,
            (_, true) => 4,
            _ => 3,
        };
        let record = [&[kind], chunk].concat();
        out.extend(masked(&record));
        out.extend((chunk.len() as u16).to_le_bytes());
        out.extend(record);
    }
    out
}

fn table(seq: u64, entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut block = |rows: &[(&[u8], &[u8])]| {
        let start = out.len();
        let mut previous: &[u8] = &[];
        for &(key, value) in rows {
            let shared = previous.iter().zip(key).take_while(|(a, b)| a == b).count();
            out.extend(shared.encode_var_vec());
            out.extend((key.len() - shared).encode_var_vec());
            out.extend(value.len().encode_var_vec());
            out.extend(&key[shared..]);
            out.extend(value);
            previous = key;
        }
        out.extend(0u32.to_le_bytes());
        out.extend(1u32.to_le_bytes());
        let size = out.len() - start;
        out.push(0);
        out.extend(masked(&out[start..]));
        [start.encode_var_vec(), size.encode_var_vec()].concat()
    };
    let keys: Vec<_> = entries
        .iter()
        .map(|(key, _)| [*key, &((seq << 8) | 1).to_le_bytes()].concat())
        .collect();
    let rows: Vec<_> = keys
        .iter()
        .zip(entries)
        .map(|(key, (_, v))| (key.as_slice(), *v))
        .collect();
    let data = block(&rows);
    let meta = block(&[]);
    let index = block(&[(keys.last().unwrap(), &data)]);
    let mut footer = [meta, index].concat();
    footer.resize(40, 0);
    out.extend(footer);
    out.extend(0xdb4775248b80fb57u64.to_le_bytes());
    out
}

#[test]
fn webview2_reads_tables_and_log_then_honors_newer_deletes_and_invalid_values() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let prefs = chrome_key(PREFERENCES);
    let account = [b"_http://tauri.localhost\0".as_slice(), &wide(ACCOUNT)].concat();
    let sst = table(2, &[(&account, &wide(PICK)), (&prefs, &wide(PREFS))]);
    fs::write(path.join("000004.ldb"), &sst).unwrap();
    fs::write(path.join("LOCK"), b"untouched").unwrap();
    let files = snapshot(path);
    check(webview2::read(path).unwrap());
    assert_eq!(snapshot(path), files);

    let log = wal(
        3,
        &[
            (b"padding", Some(&vec![0; 90_000])),
            (&account, None),
            (&prefs, Some(b"\x01{\"state\":{\"gamePath\":\"caf\xe9\"}}")),
            (
                b"_http://example.test\0\x01adofai-mod-manager.steam-account.v1",
                Some(&wide(PICK)),
            ),
        ],
    );
    let mut padded = log.clone();
    padded.resize(log.len().next_multiple_of(32768) + 32768, 0);
    fs::write(path.join("000001.log"), &padded).unwrap();
    let data = webview2::read(path).unwrap();
    assert!(data.steam_account.is_none());
    assert_eq!(data.preferences.unwrap().game_path.as_deref(), Some("café"));
    fs::write(
        path.join("000005.log"),
        wal(7, &[(&prefs, Some(b"\x02unsupported"))]),
    )
    .unwrap();
    assert!(webview2::read(path).is_none());
    // A partial WAL or a corrupted block must not silently recover a stale value.
    assert!(leveldb::log(&log[..log.len() - 1], &mut |_, _, _| {}).is_none());
    let mut damaged = sst;
    damaged[5] ^= 1;
    assert!(leveldb::table(&damaged, &mut |_, _, _| {}).is_none());
}

#[test]
fn missing_corrupt_or_unrelated_stores_do_not_fabricate_preferences() {
    let dir = tempfile::tempdir().unwrap();
    assert!(webkit::read(dir.path()).is_none());
    assert!(webview2::read(dir.path()).is_none());
    let path = dir
        .path()
        .join("LocalStorage/tauri_localhost_0.localstorage");
    let db = database(&path);
    db.execute(
        "INSERT INTO ItemTable VALUES (?1, ?2)",
        ("other", unicode(PREFS)),
    )
    .unwrap();
    drop(db);
    assert!(webkit::read(dir.path()).is_none());
    fs::write(&path, b"invalid").unwrap();
    fs::write(dir.path().join("000001.ldb"), b"invalid").unwrap();
    assert!(webkit::read(dir.path()).is_none());
    assert!(webview2::read(dir.path()).is_none());
    assert!(utf16(&[0]).is_none());
}
