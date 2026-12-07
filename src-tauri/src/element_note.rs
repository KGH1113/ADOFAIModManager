//! Keys for ElementNote, the key viewer app that comes with the Element mod.
//!
//! During the welcome ElementNote has usually never run, so there is no store
//! to edit. AMM leaves `pending-keys.json` in ElementNote's data folder
//! instead; ElementNote puts those keys into the tab on its next start and
//! deletes the file. Reading merges that file over ElementNote's saved store.

use serde::Serialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tauri::Manager;

const IDENTIFIER: &str = "io.github.kgh1113.elementnote";
const PENDING: &str = "pending-keys.json";
/// The first-install hand viewers the welcome lets players fill in.
const TABS: [&str; 5] = ["hand-4k", "hand-8k", "hand-10k", "hand-12k", "hand-16k"];
/// The first-install foot viewers; the welcome only picks which one shows.
const FOOT_TABS: [&str; 5] = ["foot-0k", "foot-2k", "foot-4k", "foot-6k", "foot-8k"];

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedKeys {
    tab: Option<String>,
    layouts: BTreeMap<String, Vec<String>>,
}

fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    // ElementNote's app data folder: ~/Library/Application Support on macOS,
    // %APPDATA% (Roaming) on Windows, followed by its bundle identifier.
    Ok(app
        .path()
        .data_dir()
        .map_err(|e| e.to_string())?
        .join(IDENTIFIER))
}

/// A slot is a key name, or an object for a key combination this welcome does not edit.
fn slot_name(slot: &Value) -> String {
    slot.as_str().unwrap_or_default().to_string()
}

fn read(dir: &Path) -> SavedKeys {
    let mut saved = SavedKeys {
        tab: None,
        layouts: BTreeMap::new(),
    };
    if let Some(store) = fs::read(dir.join("store.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    {
        saved.tab = store
            .pointer("/selectedViewerTabs/hand")
            .and_then(Value::as_str)
            .map(str::to_string);
        for tab in TABS {
            if let Some(slots) = store
                .pointer(&format!("/keys/{tab}"))
                .and_then(Value::as_array)
            {
                saved
                    .layouts
                    .insert(tab.into(), slots.iter().map(slot_name).collect());
            }
        }
    }
    if let Some(pending) = fs::read(dir.join(PENDING))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    {
        let tab = pending.get("tab").and_then(Value::as_str);
        let keys = pending.get("keys").and_then(Value::as_array);
        if let (Some(tab), Some(keys)) = (tab, keys) {
            saved.tab = Some(tab.to_string());
            saved
                .layouts
                .insert(tab.to_string(), keys.iter().map(slot_name).collect());
        }
    }
    saved
}

/// Leaves hand keys, and optionally a foot tab, for ElementNote's next start.
/// Without a foot tab, one already waiting in the file is kept.
fn write(dir: &Path, tab: &str, keys: &[String], foot: Option<&str>) -> Result<(), String> {
    if !TABS.contains(&tab) {
        return Err(format!("Unknown ElementNote tab: {tab}"));
    }
    if keys.is_empty()
        || keys.len() > 32
        || keys
            .iter()
            .any(|key| key.is_empty() || key.len() > 40 || key.trim() != key)
    {
        return Err("ElementNote keys must be key names.".into());
    }
    if foot.is_some_and(|foot| !FOOT_TABS.contains(&foot)) {
        return Err("Unknown ElementNote foot tab.".into());
    }
    let waiting_foot = fs::read(dir.join(PENDING))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|pending| {
            pending
                .get("foot")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let mut body = serde_json::json!({ "tab": tab, "keys": keys });
    if let Some(foot) = foot.map(str::to_string).or(waiting_foot) {
        body["foot"] = Value::String(foot);
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let body = serde_json::to_vec_pretty(&body).map_err(|e| e.to_string())?;
    // Write beside the target and rename, so ElementNote never reads half a file.
    let temporary = dir.join(format!("{PENDING}.tmp"));
    fs::write(&temporary, body).map_err(|e| e.to_string())?;
    fs::rename(&temporary, dir.join(PENDING)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn element_note_keys(app: tauri::AppHandle) -> Result<SavedKeys, String> {
    Ok(read(&data_dir(&app)?))
}

#[tauri::command]
pub fn save_element_note_keys(
    app: tauri::AppHandle,
    tab: String,
    keys: Vec<String>,
    foot: Option<String>,
) -> Result<(), String> {
    write(&data_dir(&app)?, &tab, &keys, foot.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_new_player_has_nothing_saved_until_amm_leaves_keys() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join(IDENTIFIER);
        assert_eq!(
            read(&nested),
            SavedKeys {
                tab: None,
                layouts: BTreeMap::new()
            }
        );
        write(&nested, "hand-4k", &keys(&["D", "F", "J", "K"]), None).unwrap();
        let saved = read(&nested);
        assert_eq!(saved.tab.as_deref(), Some("hand-4k"));
        assert_eq!(saved.layouts["hand-4k"], keys(&["D", "F", "J", "K"]));
        let file: Value = serde_json::from_slice(&fs::read(nested.join(PENDING)).unwrap()).unwrap();
        assert_eq!(
            file,
            serde_json::json!({ "tab": "hand-4k", "keys": ["D", "F", "J", "K"] })
        );
        assert!(!nested.join(format!("{PENDING}.tmp")).exists());
    }

    #[test]
    fn waiting_keys_override_the_saved_store_for_their_tab() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("store.json"),
            r#"{"selectedViewerTabs":{"hand":"hand-8k","foot":"foot-0k"},
                "keys":{"hand-4k":["2","E","P",{"keys":["A","B"],"match":"all"}],
                        "hand-8k":["Q","W","E","R","U","I","O","P"],"foot-2k":["F8","F3"]}}"#,
        )
        .unwrap();
        let saved = read(dir.path());
        assert_eq!(saved.tab.as_deref(), Some("hand-8k"));
        assert_eq!(saved.layouts["hand-4k"], keys(&["2", "E", "P", ""]));
        assert!(!saved.layouts.contains_key("foot-2k"));
        write(dir.path(), "hand-4k", &keys(&["D", "F", "J", "K"]), None).unwrap();
        let saved = read(dir.path());
        assert_eq!(saved.tab.as_deref(), Some("hand-4k"));
        assert_eq!(saved.layouts["hand-4k"], keys(&["D", "F", "J", "K"]));
        assert_eq!(saved.layouts["hand-8k"][0], "Q");
    }

    #[test]
    fn a_waiting_foot_tab_stays_when_only_the_hand_keys_change() {
        let dir = tempfile::tempdir().unwrap();
        let ten = keys(&[
            "TAB",
            "1",
            "2",
            "E",
            "P",
            "EQUALS",
            "BACKSPACE",
            "BACKSLASH",
            "SPACE",
            "21",
        ]);
        write(dir.path(), "hand-10k", &ten, Some("foot-0k")).unwrap();
        write(dir.path(), "hand-4k", &keys(&["D", "F", "J", "K"]), None).unwrap();
        let file: Value =
            serde_json::from_slice(&fs::read(dir.path().join(PENDING)).unwrap()).unwrap();
        assert_eq!(file["tab"], "hand-4k");
        assert_eq!(file["foot"], "foot-0k");
    }

    #[test]
    fn refuses_other_tabs_and_names_that_are_not_keys() {
        let dir = tempfile::tempdir().unwrap();
        assert!(write(dir.path(), "foot-2k", &keys(&["F8", "F3"]), None).is_err());
        assert!(write(dir.path(), "../store", &keys(&["A"]), None).is_err());
        assert!(write(dir.path(), "hand-4k", &keys(&["D", "", "J", "K"]), None).is_err());
        assert!(write(dir.path(), "hand-4k", &keys(&[" D", "F", "J", "K"]), None).is_err());
        assert!(write(dir.path(), "hand-4k", &[], None).is_err());
        let four = keys(&["D", "F", "J", "K"]);
        assert!(write(dir.path(), "hand-4k", &four, Some("hand-8k")).is_err());
        assert!(!dir.path().join(PENDING).exists());
    }
}
