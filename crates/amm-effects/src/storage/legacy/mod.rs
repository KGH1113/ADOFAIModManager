//! One-time import of the Tauri 2 webview's localStorage. No native app or
//! webview is needed. Only the caller decides when to persist the result.

use serde_json::Value;
use std::path::Path;

mod leveldb;
mod webkit;
mod webview2;

const IDENTIFIER: &str = "com.kgh.ADOFAIModManager";
const PREFERENCES: &str = "adofai-mod-manager.preferences.v1";
const ACCOUNT: &str = "adofai-mod-manager.steam-account.v1";

/// The two entries can be recovered independently. Avoid logging paths and IDs.
#[derive(Clone, PartialEq, Eq)]
pub struct LegacyData {
    pub preferences: Option<Preferences>,
    pub steam_account: Option<SteamAccount>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Preferences {
    pub completed: bool,
    pub welcome_seen: bool,
    pub game_path: Option<String>,
    pub language: Language,
    pub auto_update: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    System,
    Ko,
    En,
    Es,
    Zh,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Ko => "ko",
            Self::En => "en",
            Self::Es => "es",
            Self::Zh => "zh",
        }
    }
}

/// Only use this account when the detected game path matches `path`.
#[derive(Clone, PartialEq, Eq)]
pub struct SteamAccount {
    pub id: String,
    pub path: String,
}

/// Look in the current user's production AMM webview profile. Returns `None`
/// when the store is absent, unreadable, or has no decodable AMM entries.
/// This performs blocking I/O. Call it off the UI thread on first run.
pub fn read() -> Option<LegacyData> {
    if cfg!(target_os = "macos") {
        let root = std::env::home_dir()?
            .join("Library/WebKit")
            .join(IDENTIFIER);
        webkit::read(&root.join("WebsiteData"))
    } else if cfg!(target_os = "windows") {
        let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        if !root.is_absolute() {
            return None;
        }
        let root = root.join(IDENTIFIER);
        webview2::read(&root.join("EBWebView/Default/Local Storage/leveldb"))
    } else if cfg!(target_os = "linux") {
        let root = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::home_dir().map(|home| home.join(".local/share")))?;
        webkit::read(&root.join(IDENTIFIER))
    } else {
        None
    }
}

fn decode(preferences: Option<String>, account: Option<String>) -> Option<LegacyData> {
    let preferences = preferences.as_deref().and_then(parse_preferences);
    let steam_account = account.as_deref().and_then(parse_account);
    (preferences.is_some() || steam_account.is_some()).then_some(LegacyData {
        preferences,
        steam_account,
    })
}

// Mirror preferences-store.ts's merge, before initialize() marks the welcome seen.
fn parse_preferences(json: &str) -> Option<Preferences> {
    let entry: Value = serde_json::from_str(json).ok()?;
    if let Some(version) = entry.get("version")
        && version.as_u64() != Some(1)
    {
        return None;
    }
    let state = entry.get("state")?.as_object()?;
    let completed = state.get("completed") == Some(&Value::Bool(true));
    Some(Preferences {
        completed,
        welcome_seen: completed || state.get("welcomeSeen") == Some(&Value::Bool(true)),
        game_path: state
            .get("gamePath")
            .and_then(Value::as_str)
            .map(str::to_owned),
        language: match state.get("language").and_then(Value::as_str) {
            Some("ko") => Language::Ko,
            Some("en") => Language::En,
            Some("es") => Language::Es,
            Some("zh") => Language::Zh,
            _ => Language::System,
        },
        auto_update: state.get("autoUpdate") != Some(&Value::Bool(false)),
    })
}

fn parse_account(json: &str) -> Option<SteamAccount> {
    let entry: Value = serde_json::from_str(json).ok()?;
    let id = entry.get("id")?.as_str()?;
    let path = entry.get("path")?.as_str()?;
    (!id.is_empty() && !path.is_empty()).then(|| SteamAccount {
        id: id.to_owned(),
        path: path.to_owned(),
    })
}

fn utf16(bytes: &[u8]) -> Option<String> {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    char::decode_utf16(pairs.iter().copied().map(u16::from_le_bytes))
        .collect::<Result<String, _>>()
        .ok()
}

// Local storage needs only a few KiB here. Bound copies of damaged or unrelated files.
fn regular_file(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|info| info.is_file() && info.len() <= 32 * 1024 * 1024)
}

#[cfg(test)]
mod tests;
