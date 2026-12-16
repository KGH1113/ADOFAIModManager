//! 설치 상태, Steam 시작 옵션, UMM 실패와 복구.
pub use crate::engine::{
    AppMod, AppModsMove, InjectionMethod, InstalledMod, Launch, LaunchState, SteamAccount,
};
use crate::engine::{EngineResponse, LaunchOptionResult, LogEntry};
use regex::Regex;
use std::sync::LazyLock;
pub mod failure;
pub mod launch;
mod manager;
pub mod overview;
pub mod umm;
pub use failure::{Code, Failure};
pub use manager::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Set,
    Manual,
    Skipped,
    NotRequired,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchResult {
    pub outcome: Outcome,
    pub reason: Option<String>,
}
impl From<LaunchOptionResult> for LaunchResult {
    fn from(value: LaunchOptionResult) -> Self {
        Self {
            outcome: match value.outcome.as_str() {
                "set" => Outcome::Set,
                "notRequired" => Outcome::NotRequired,
                "skipped" => Outcome::Skipped,
                _ => Outcome::Manual,
            },
            reason: value.reason,
        }
    }
}
impl Launch {
    pub fn needs_option(&self) -> bool {
        self.required && self.state != LaunchState::Set
    }
    pub fn writable(&self) -> bool {
        self.needs_option()
            && matches!(
                self.reason.as_deref(),
                None | Some("steam_account_ambiguous")
            )
    }
}
pub fn manual_reason_key(reason: Option<&str>) -> &'static str {
    match reason {
        Some("skipped") => "launch.manual.reason.skipped",
        Some("steam_not_found") => "launch.manual.reason.steam_not_found",
        Some("steam_account_ambiguous") => "launch.manual.reason.steam_account_ambiguous",
        Some("steam_account_missing") => "launch.manual.reason.steam_account_missing",
        Some("steam_config_unwritable") => "launch.manual.reason.steam_config_unwritable",
        Some("steam_option_conflict") => "launch.manual.reason.steam_option_conflict",
        _ => "launch.manual.reason.steam_config_unreadable",
    }
}
pub fn keeps_own_options(option: Option<&str>) -> bool {
    static SCRIPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""(?:[^"\\]|\\.)*/run\.sh""#).unwrap());
    let rest = option
        .unwrap_or_default()
        .replacen(r#"WINEDLLOVERRIDES="winhttp=n,b""#, " ", 1);
    !SCRIPT
        .replace(&rest, " ")
        .replacen("%command%", " ", 1)
        .trim()
        .is_empty()
}
#[derive(Debug, Clone, PartialEq)]
pub struct Installation {
    pub detected: bool,
    pub game_path: Option<String>,
    pub game_root: Option<String>,
    pub mods_path: Option<String>,
    pub injection: InjectionMethod,
    pub installed: bool,
    pub version: Option<String>,
    pub bundled_version: Option<String>,
    pub update_available: bool,
    pub has_backup: bool,
    pub warning: Option<String>,
    pub steam_branch: Option<String>,
    pub alpha_installed: bool,
    pub game_running: bool,
    pub doorstop_installed: bool,
    pub launch: Option<Launch>,
    pub launch_result: Option<LaunchResult>,
    pub game_files_restored: bool,
    pub assembly_patch_kept: bool,
    pub mods: Vec<InstalledMod>,
    pub app_mods: Vec<AppMod>,
    pub app_mods_move: Option<AppModsMove>,
    pub log: Vec<LogEntry>,
}
impl From<EngineResponse> for Installation {
    fn from(dto: EngineResponse) -> Self {
        let mut s = dto.status;
        let v = s.as_ref();
        let injection = v.and_then(|s| s.injection_method).unwrap_or_else(|| {
            if v.and_then(|s| s.hook_installed) == Some(true) {
                InjectionMethod::Assembly
            } else {
                InjectionMethod::None
            }
        });
        let doorstop_installed = v.and_then(|s| s.doorstop_installed).unwrap_or_default();
        let installed = v.and_then(|s| s.manager_installed) == Some(true)
            && (injection != InjectionMethod::None || doorstop_installed);
        Self {
            detected: dto.detected,
            injection,
            installed,
            doorstop_installed,
            has_backup: v.and_then(|s| s.has_backup).unwrap_or_default(),
            alpha_installed: v.is_some_and(|s| s.alpha_installed),
            assembly_patch_kept: v
                .and_then(|s| s.assembly_patch_kept)
                .or(dto.assembly_patch_kept)
                .unwrap_or_default(),
            game_path: s.as_mut().and_then(|s| s.app_path.take()),
            game_root: s.as_mut().and_then(|s| s.game_root.take()),
            mods_path: s.as_mut().and_then(|s| s.mods_path.take()),
            version: s.as_mut().and_then(|s| s.manager_version.take()),
            warning: s.as_mut().and_then(|s| s.warning.take()),
            steam_branch: s.and_then(|s| s.steam_branch),
            bundled_version: dto.bundled_version,
            update_available: installed && dto.umm_update_available,
            game_running: dto.game_running,
            launch: dto.launch,
            launch_result: dto.launch_option_result.map(Into::into),
            game_files_restored: dto.game_files_restored.unwrap_or(true),
            mods: dto.mods.into_iter().filter(|m| m.installed).collect(),
            app_mods: dto.app_mods,
            app_mods_move: dto.app_mods_move,
            log: dto.log,
        }
    }
}
impl Installation {
    pub fn keep_launch(mut self, previous: Option<&Self>) -> Self {
        if self.launch.is_none() {
            self.launch = previous.and_then(|p| p.launch.clone())
        }
        self
    }
    pub fn needs_option(&self) -> bool {
        self.launch.as_ref().is_some_and(Launch::needs_option)
    }
    pub fn kept(&self) -> bool {
        self.installed && self.assembly_patch_kept && self.needs_option()
    }
    pub fn patched(&self) -> bool {
        matches!(
            self.injection,
            InjectionMethod::Assembly | InjectionMethod::Both
        )
    }
    pub fn update_description(&self) -> String {
        describe_update(self.version.as_deref(), self.bundled_version.as_deref())
    }
}
pub fn describe_update(current: Option<&str>, next: Option<&str>) -> String {
    let n = failure::short_version(next);
    if let Some(v) = current
        && current != next
        && v.as_bytes().first().is_some_and(u8::is_ascii_digit)
    {
        format!("{} → {n}", failure::short_version(current))
    } else {
        n.into()
    }
}
