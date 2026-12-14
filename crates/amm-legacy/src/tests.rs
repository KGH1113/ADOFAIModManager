use super::*;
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

#[test]
fn webview2_reads_tables_and_log_then_honors_newer_deletes_and_invalid_values() {
    let dir = tempfile::tempdir().unwrap();
    // Use an independent writer to produce real SSTables, WAL and a held LOCK.
    let mut db = rusty_leveldb::DB::open(dir.path(), Default::default()).unwrap();
    let prefs = chrome_key(PREFERENCES);
    let account = [b"_http://tauri.localhost\0".as_slice(), &wide(ACCOUNT)].concat();
    db.put(&prefs, &wide(PREFS)).unwrap();
    db.put(&account, &wide(PICK)).unwrap();
    db.compact_range(b"", &[0xff]).unwrap();
    db.flush().unwrap();
    let files = snapshot(dir.path());
    assert!(
        files
            .keys()
            .any(|name| Path::new(name).extension().is_some_and(|ext| ext == "ldb"))
    );
    check(webview2::read(dir.path()).unwrap());
    assert_eq!(snapshot(dir.path()), files);
    db.delete(&account).unwrap();
    db.put(&prefs, b"\x01{\"state\":{\"gamePath\":\"caf\xe9\"}}")
        .unwrap();
    db.put(
        b"_http://example.test\0\x01adofai-mod-manager.steam-account.v1",
        &wide(PICK),
    )
    .unwrap();
    db.flush().unwrap();
    let data = webview2::read(dir.path()).unwrap();
    assert!(data.steam_account.is_none());
    assert_eq!(data.preferences.unwrap().game_path.as_deref(), Some("café"));
    db.put(&prefs, b"\x02unsupported").unwrap();
    db.flush().unwrap();
    assert!(webview2::read(dir.path()).is_none());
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
