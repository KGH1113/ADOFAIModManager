//! Reads and writes `settings.json`, and imports the Tauri-era data on the first run.
use super::legacy::{self, LegacyData};
use amm_domain::settings::{ID, Settings};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

pub fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(ID).join("settings.json"))
}

pub fn load(path: &Path) -> Option<Settings> {
    let settings: Settings = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    Some(settings.normalized())
}

/// Run before creating the first window, with the profile lock held.
/// A saved language and auto-update preference must precede the first check.
pub fn load_or_import(path: &Path, installed: impl FnOnce() -> bool) -> Settings {
    load_with(path, legacy::read, installed)
}

fn load_with(
    path: &Path,
    legacy: impl FnOnce() -> Option<LegacyData>,
    installed: impl FnOnce() -> bool,
) -> Settings {
    // Do not resurrect old choices when a native file is corrupt or inaccessible.
    if !matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
        return load(path).unwrap_or_default();
    }

    let data = legacy();
    let account = data
        .as_ref()
        .and_then(|d| d.steam_account.as_ref())
        .map(|a| (a.path.clone(), a.id.clone()));
    let settings = match data.and_then(|d| d.preferences) {
        Some(p) => Settings {
            language: p.language.as_str().into(),
            welcome_seen: p.welcome_seen || p.completed,
            completed: p.completed,
            game_path: p.game_path,
            auto_update: p.auto_update,
            update_notify: true,
            account,
        },
        None => Settings {
            // Confirm an existing installation without inventing completion history.
            welcome_seen: installed(),
            account,
            ..Settings::default()
        },
    };
    if let Err(error) = save(&settings, path) {
        eprintln!("Could not persist initial settings: {}", error.kind());
    }
    settings
}

pub fn save(settings: &Settings, path: &Path) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, settings)?;
    tmp.persist(path)?;
    Ok(())
}

/// Writes the settings file for `Effect::Save`. Saves can overlap because each one runs on its
/// own task, so each carries a sequence number and a write that is older than one already
/// done is skipped: the file always ends up holding the latest.
#[derive(Clone, Default)]
pub struct Saver {
    path: Arc<PathBuf>,
    latest: Arc<tokio::sync::Mutex<u64>>,
}

impl Saver {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path: Arc::new(path),
            latest: Arc::default(),
        }
    }

    pub async fn save(&self, settings: Settings, seq: u64) -> Result<(), String> {
        let mut latest = self.latest.lock().await;
        if seq < *latest {
            return Ok(());
        }
        *latest = seq;
        let path = Arc::clone(&self.path);
        tokio::task::spawn_blocking(move || save(&settings, &path))
            .await
            .map_err(|e| format!("task_failed: {e}"))?
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_domain::i18n::Locale;

    #[tokio::test]
    async fn an_old_save_that_arrives_late_does_not_overwrite_a_newer_one() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.json");
        let saver = Saver::new(path.clone());
        let newer = Settings {
            auto_update: false,
            ..Default::default()
        };
        saver.save(newer, 2).await.unwrap();
        // Save 1 was started first but only gets to write now.
        saver.save(Settings::default(), 1).await.unwrap();
        assert!(!load(&path).unwrap().auto_update);
        // The next one in order still goes through.
        saver.save(Settings::default(), 3).await.unwrap();
        assert!(load(&path).unwrap().auto_update);
        // A path that cannot be written is an error for the store to report.
        let blocked = Saver::new(d.path().join("settings.json/inside/file.json"));
        assert!(blocked.save(Settings::default(), 1).await.is_err());
    }

    #[test]
    fn preferences_before_first_render() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("config/prefs.json");
        let mut p = Settings {
            language: "ko".into(),
            ..Default::default()
        };
        assert!(p.auto_update);
        save(&p, &path).unwrap();
        p.auto_update = false;
        p.account = Some(("game".into(), "12".into()));
        save(&p, &path).unwrap();
        let p = load(&path).unwrap();
        assert!(!p.auto_update);
        assert_eq!(p.account_for(Some("other")), None);
        assert_eq!(p.account_for(Some("game")), Some("12"));
        assert_eq!(
            Locale::new(&p.language, None).t("updates.confirmTitle"),
            "새 버전이 나왔어요"
        );
    }
    #[test]
    fn update_notifications_default_on_for_older_files_and_persist_off() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.json");
        std::fs::write(&path, r#"{"language":"ko","autoUpdate":false}"#).unwrap();
        let mut p = load(&path).unwrap();
        assert!(!p.auto_update && p.update_notify);
        p.update_notify = false;
        save(&p, &path).unwrap();
        let p = load(&path).unwrap();
        assert!(!p.auto_update && !p.update_notify);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("\"updateNotify\": false")
        );
    }
    #[test]
    fn first_run_imports_both_entries_once_before_selecting_the_locale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("amm/settings.json");
        let settings = load_with(
            &path,
            || {
                Some(LegacyData {
                    preferences: Some(legacy::Preferences {
                        completed: true,
                        welcome_seen: false,
                        game_path: Some("게임.app".into()),
                        language: legacy::Language::Ko,
                        auto_update: false,
                    }),
                    steam_account: Some(legacy::SteamAccount {
                        id: "0012".into(),
                        path: "게임.app".into(),
                    }),
                })
            },
            || panic!("old preferences take precedence over automatic detection"),
        );
        assert_eq!(
            Locale::new(&settings.language, None).t("updates.confirmTitle"),
            "새 버전이 나왔어요"
        );
        assert!(settings.completed && settings.welcome_seen);
        let saved = load_with(&path, || panic!("already imported"), || panic!());
        assert_eq!(saved.language, "ko");
        assert!(!saved.auto_update);
        assert!(
            saved.update_notify,
            "Tauri had no notification option, so keep it on"
        );
        assert_eq!(saved.game_path.as_deref(), Some("게임.app"));
        assert_eq!(saved.account_for(saved.game_path.as_deref()), Some("0012"));
        assert_eq!(saved.account_for(Some("other.app")), None);
    }

    #[test]
    fn account_only_import_uses_detection_without_overriding_the_game_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        load_with(
            &path,
            || {
                Some(LegacyData {
                    preferences: None,
                    steam_account: Some(legacy::SteamAccount {
                        id: "12".into(),
                        path: "game".into(),
                    }),
                })
            },
            || true,
        );
        let saved = load(&path).unwrap();
        assert!(saved.welcome_seen && !saved.completed);
        assert!(saved.game_path.is_none());
        assert_eq!(saved.account_for(None), None);
        assert_eq!(saved.account_for(Some("game")), Some("12"));
        assert!(saved.auto_update);
    }

    #[test]
    fn absent_legacy_data_only_skips_welcome_for_installed_umm() {
        for installed in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            load_with(&path, || None, || installed);
            let saved = load(&path).unwrap();
            assert_eq!(saved.welcome_seen, installed);
            assert!(!saved.completed);
            assert!(saved.auto_update);
            assert_eq!(saved.language, "system");
            assert_eq!(saved.account, None);
        }
    }

    #[test]
    fn malformed_native_file_is_not_replaced_by_legacy_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{").unwrap();
        let prefs = load_with(&path, || panic!(), || panic!());
        assert_eq!(prefs.language, "system");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{");
    }
}
