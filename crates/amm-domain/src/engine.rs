//! 엔진 응답 형식. 알 수 없는 필드는 무시하고, 생략과 명시적 null을 구분한다.
use crate::schema::{integer, nonempty, object, present};
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::Value;
use std::ops::{Index, IndexMut};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Requirement {
    pub id: String,
    pub version: Option<String>,
    pub state: String,
}
object!(Requirement);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct InstalledMod {
    pub id: String,
    pub name: String,
    pub version: String,
    pub path: String,
    pub status: String,
    pub installed: bool,
    pub enabled: bool,
    pub manager_version: Option<String>,
    pub home_page: Option<String>,
    #[serde(default)]
    pub requirements: Vec<Requirement>,
}
object!(InstalledMod);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct AppMod {
    pub folder: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub already_installed: bool,
}
object!(AppMod);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Inspection {
    pub id: String,
    pub name: String,
    pub version: String,
    pub already_installed: bool,
}
object!(Inspection);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct AppModsMove {
    #[serde(deserialize_with = "integer")]
    pub moved: i64,
    #[serde(deserialize_with = "integer")]
    pub kept: i64,
}
object!(AppModsMove);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct LogEntry {
    pub level: String,
    pub message: String,
}
object!(LogEntry);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct SteamAccount {
    pub id: String,
    pub account_name: Option<String>,
    pub persona_name: Option<String>,
    #[serde(default)]
    pub most_recent: bool,
    #[serde(default)]
    pub has_game: bool,
    #[serde(default, deserialize_with = "avatar")]
    pub avatar: Option<String>,
}
object!(SteamAccount);

fn avatar<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let value = Option::<String>::deserialize(d)?;
    if value
        .as_ref()
        .is_some_and(|s| !s.starts_with("data:image/"))
    {
        return Err(D::Error::custom("invalid avatar URI"));
    }
    Ok(value)
}

impl SteamAccount {
    pub fn name(&self) -> &str {
        self.persona_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| self.account_name.as_deref().filter(|s| !s.is_empty()))
            .unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LaunchState {
    NotRequired,
    Set,
    Missing,
    #[default]
    Unknown,
}
impl<'de> Deserialize<'de> for LaunchState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Value::deserialize(d)?.as_str() {
            Some("notRequired") => Self::NotRequired,
            Some("set") => Self::Set,
            Some("missing") => Self::Missing,
            _ => Self::Unknown,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Launch {
    pub required: bool,
    #[serde(default)]
    pub proton: bool,
    #[serde(default)]
    pub state: LaunchState,
    #[serde(default)]
    pub steam_found: bool,
    #[serde(default)]
    pub steam_running: bool,
    #[serde(default)]
    pub accounts: Vec<SteamAccount>,
    pub selected_account: Option<String>,
    #[serde(default)]
    pub account_ambiguous: bool,
    pub current: Option<String>,
    pub option: Option<String>,
    pub reason: Option<String>,
}
object!(Launch);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct LaunchOptionResult {
    pub outcome: String,
    pub reason: Option<String>,
}
object!(LaunchOptionResult);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum InjectionMethod {
    #[default]
    None,
    Assembly,
    Doorstop,
    Both,
}
impl TryFrom<String> for InjectionMethod {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "none" => Ok(Self::None),
            "assembly" => Ok(Self::Assembly),
            "doorstop" => Ok(Self::Doorstop),
            "both" => Ok(Self::Both),
            _ => Err("unknown injection method"),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Status {
    #[serde(default, deserialize_with = "present")]
    pub game_root: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub app_path: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub managed_path: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub mods_path: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub process_arch: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub game_arch: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub hook_installed: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub injection_method: Option<InjectionMethod>,
    #[serde(default, deserialize_with = "present")]
    pub manager_installed: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub has_backup: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub doorstop_installed: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub assembly_patch_kept: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub backup_path: Option<String>,
    pub manager_version: Option<String>,
    pub doorstop_version: Option<String>,
    pub warning: Option<String>,
    pub steam_branch: Option<String>,
    #[serde(default)]
    pub alpha_installed: bool,
}
object!(Status);

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct UmmShortcut {
    #[serde(deserialize_with = "nonempty")]
    pub key_code: String,
    #[serde(deserialize_with = "modifiers")]
    pub modifiers: u8,
}
object!(UmmShortcut);
fn modifiers<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    match integer(d)? {
        n @ 0..=7 => Ok(n as u8),
        _ => Err(D::Error::custom("invalid modifier bits")),
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(try_from = "SafeInteger", into = "u8")]
#[repr(u8)]
pub enum KeyViewerStyle {
    Key4 = 4,
    Key8 = 8,
    Key10 = 10,
    Key12 = 12,
    Key16 = 16,
}
use KeyViewerStyle::*;
pub const STYLES: [KeyViewerStyle; 5] = [Key4, Key8, Key10, Key12, Key16];
impl From<KeyViewerStyle> for u8 {
    fn from(style: KeyViewerStyle) -> Self {
        style as u8
    }
}
#[derive(Deserialize)]
#[serde(transparent)]
struct SafeInteger(#[serde(deserialize_with = "integer")] i64);
impl TryFrom<SafeInteger> for KeyViewerStyle {
    type Error = &'static str;
    fn try_from(n: SafeInteger) -> Result<Self, Self::Error> {
        STYLES
            .into_iter()
            .find(|s| *s as i64 == n.0)
            .ok_or("invalid style")
    }
}

fn keys<'de, D: Deserializer<'de>, const N: usize>(d: D) -> Result<[u32; N], D::Error> {
    let keys = Vec::<SafeInteger>::deserialize(d)?
        .into_iter()
        .map(|n| match n.0 {
            v @ 0..=0x10fff => Ok(v as u32),
            _ => Err(D::Error::custom("invalid key")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    keys.try_into()
        .map_err(|_| D::Error::custom("invalid key count"))
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct KeyLayouts {
    #[serde(rename = "4", deserialize_with = "keys")]
    pub key4: [u32; 4],
    #[serde(rename = "8", deserialize_with = "keys")]
    pub key8: [u32; 8],
    #[serde(rename = "10", deserialize_with = "keys")]
    pub key10: [u32; 10],
    #[serde(rename = "12", deserialize_with = "keys")]
    pub key12: [u32; 12],
    #[serde(rename = "16", deserialize_with = "keys")]
    pub key16: [u32; 16],
}
object!(KeyLayouts);
impl Index<KeyViewerStyle> for KeyLayouts {
    type Output = [u32];
    fn index(&self, style: KeyViewerStyle) -> &Self::Output {
        match style {
            Key4 => &self.key4,
            Key8 => &self.key8,
            Key10 => &self.key10,
            Key12 => &self.key12,
            Key16 => &self.key16,
        }
    }
}
impl IndexMut<KeyViewerStyle> for KeyLayouts {
    fn index_mut(&mut self, style: KeyViewerStyle) -> &mut Self::Output {
        match style {
            Key4 => &mut self.key4,
            Key8 => &mut self.key8,
            Key10 => &mut self.key10,
            Key12 => &mut self.key12,
            Key16 => &mut self.key16,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct KeyBindings {
    pub style: KeyViewerStyle,
    pub layouts: KeyLayouts,
}
object!(KeyBindings);
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct EngineResponse {
    pub ok: bool,
    pub detected: bool,
    #[serde(default, deserialize_with = "present")]
    pub umm_shortcut: Option<UmmShortcut>,
    #[serde(default, deserialize_with = "present")]
    pub launch: Option<Launch>,
    #[serde(default, deserialize_with = "present")]
    pub launch_option_result: Option<LaunchOptionResult>,
    #[serde(default, deserialize_with = "present")]
    pub status: Option<Status>,
    #[serde(default, deserialize_with = "present")]
    pub app_mods_move: Option<AppModsMove>,
    #[serde(default, deserialize_with = "present")]
    pub log_text: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub log_exists: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub log_path: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub mod_inspection: Option<Inspection>,
    #[serde(default, deserialize_with = "present")]
    pub preset: Option<[bool; 3]>,
    #[serde(default, deserialize_with = "present")]
    pub key_bindings: Option<KeyBindings>,
    pub error: Option<String>,
    pub error_code: Option<String>,
    pub error_path: Option<String>,
    pub error_detail: Option<String>,
    pub rolled_back: Option<bool>,
    pub drive: Option<String>,
    pub free_bytes: Option<f64>,
    pub required_bytes: Option<f64>,
    #[serde(default)]
    pub game_running: bool,
    pub bundled_version: Option<String>,
    #[serde(default)]
    pub umm_update_available: bool,
    pub steam_running: Option<bool>,
    pub bundled_doorstop_version: Option<String>,
    pub game_files_restored: Option<bool>,
    pub assembly_patch_kept: Option<bool>,
    #[serde(default)]
    pub mods: Vec<InstalledMod>,
    #[serde(default)]
    pub app_mods: Vec<AppMod>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
}
object!(EngineResponse);

/// IPC 값의 스키마 검증. 실패 응답도 보존해 복구 안내에 사용한다.
pub fn parse(value: Value) -> serde_json::Result<EngineResponse> {
    serde_json::from_value(value)
}
pub fn parse_running(value: Value) -> serde_json::Result<bool> {
    serde_json::from_value(value)
}

impl EngineResponse {
    /// status에서 게임이 탐지되지 않은 경우에만 실패를 초기 설정으로 처리한다.
    pub fn accepted(&self, action: &str) -> bool {
        self.ok || (action == "status" && !self.detected)
    }
    /// 성공 응답이라도 필요한 데이터가 빠졌으면 작업 성공으로 처리하지 않는다.
    pub fn has_payload(&self, action: &str) -> bool {
        match action {
            "ummshortcut" | "saveummshortcut" => self.umm_shortcut.is_some(),
            "jrpkeys" | "savejrpkeys" => self.key_bindings.is_some(),
            "inspectmod" => self.mod_inspection.is_some(),
            "preset" | "savepreset" => self.preset.is_some(),
            _ => true,
        }
    }
}

/// IPC 규약 위반과 엔진이 의도적으로 보고한 실패를 구분한다.
#[derive(Debug)]
pub enum ResponseError {
    Schema(serde_json::Error),
    Failed(Box<crate::game::failure::Failure>),
    MissingPayload,
}
/// 동작별 필수 데이터까지 확인한다. at_ms는 실패 상세에 기록할 시각이다.
pub fn parse_for(action: &str, value: Value, at_ms: u64) -> Result<EngineResponse, ResponseError> {
    let response = parse(value).map_err(ResponseError::Schema)?;
    if !response.accepted(action) {
        return Err(ResponseError::Failed(Box::new(
            crate::game::failure::Failure::engine(&response, at_ms),
        )));
    }
    if !response.has_payload(action) {
        return Err(ResponseError::MissingPayload);
    }
    Ok(response)
}
