//! 엔진 반환 코드와 데스크톱 오류를 복구 안내로 변환한다.
use crate::{Platform, engine::EngineResponse};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    GameRunning,
    ControlledFolderAccess,
    AccessDenied,
    AppManagement,
    FileInUse,
    DiskFull,
    GameNotFound,
    GameFilesInvalid,
    AppFilesMissing,
    LaunchUnverified,
    SteamRunning,
    LoaderConflict,
    EngineTimeout,
    ElevationCancelled,
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Unchanged,
    Restored,
    Partial,
    Unknown,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: Code,
    pub state: FileState,
    pub at_ms: u64,
    pub message: String,
    pub path: Option<String>,
    pub detail: Option<String>,
    pub rolled_back: Option<bool>,
    pub drive: Option<String>,
    pub free_bytes: Option<f64>,
    pub required_bytes: Option<f64>,
}
impl Failure {
    pub fn engine(e: &EngineResponse, at_ms: u64) -> Self {
        use Code::*;
        let code = match e.error_code.as_deref() {
            Some("game_running") => GameRunning,
            Some("controlled_folder_access") => ControlledFolderAccess,
            Some("access_denied") => AccessDenied,
            Some("app_management") => AppManagement,
            Some("file_in_use") => FileInUse,
            Some("disk_full") => DiskFull,
            Some("game_not_found") => GameNotFound,
            Some("game_files_invalid") => GameFilesInvalid,
            Some("app_files_missing") => AppFilesMissing,
            Some("launch_unverified") => LaunchUnverified,
            Some("steam_running") => SteamRunning,
            Some("loader_conflict") => LoaderConflict,
            Some("unknown") => Unknown,
            _ if e.error.as_deref() == Some("game_running") => GameRunning,
            _ => Unknown,
        };
        Self {
            at_ms,
            code,
            state: match e.rolled_back {
                Some(true) => FileState::Restored,
                Some(false) => FileState::Partial,
                None => FileState::Unchanged,
            },
            message: e.error.clone().unwrap_or_else(|| "operation.failed".into()),
            detail: e.error_detail.clone(),
            path: e.error_path.clone(),
            rolled_back: e.rolled_back,
            drive: e.drive.clone(),
            free_bytes: e.free_bytes,
            required_bytes: e.required_bytes,
        }
    }
    pub fn desktop(message: &str, at_ms: u64) -> Self {
        use Code::*;
        let code = match message.split_once(':').map(|(s, _)| s) {
            Some("engine_timeout") => EngineTimeout,
            Some("elevation_cancelled") => ElevationCancelled,
            Some("engine_missing" | "engine_start_failed") => AppFilesMissing,
            _ if message == "game_running" => GameRunning,
            _ => Unknown,
        };
        Self {
            at_ms,
            code,
            state: if code == ElevationCancelled {
                FileState::Unchanged
            } else {
                FileState::Unknown
            },
            message: message.into(),
            detail: Some(message.into()),
            path: None,
            rolled_back: None,
            drive: None,
            free_bytes: None,
            required_bytes: None,
        }
    }
    pub fn guide(&self, platform: Platform) -> Guide {
        use Action::*;
        use Code::*;
        let mut values = BTreeMap::new();
        let mut reason = "reason";
        let (id, steps, actions): (&str, u8, &'static [Action]) = match self.code {
            ControlledFolderAccess => ("controlled_folder_access", 4, &[Retry, WindowsSecurity]),
            AccessDenied => match platform {
                Platform::Windows => ("access_denied_windows", 2, &[Retry, Elevated]),
                Platform::Macos => ("access_denied_macos", 2, &[Retry, OpenGameFolder]),
                Platform::Linux => ("access_denied_linux", 2, &[Retry, OpenGameFolder]),
            },
            AppManagement => ("app_management", 3, &[ManageApp]),
            FileInUse => ("file_in_use", 2, &[Retry]),
            DiskFull => {
                if let (Some(d), Some(f), Some(r)) = (
                    self.drive.as_deref().filter(|d| !d.is_empty()),
                    self.free_bytes,
                    self.required_bytes,
                ) {
                    values.insert("drive", d.into());
                    values.insert("free", format_bytes(f));
                    values.insert("required", format_bytes(r));
                } else {
                    reason = "reasonPlain"
                }
                ("disk_full", 2, &[Retry])
            }
            GameNotFound => ("game_not_found", 2, &[Retry, ChooseGame]),
            GameFilesInvalid => ("game_files_invalid", 3, &[Retry, SteamVerify]),
            AppFilesMissing => ("app_files_missing", 2, &[DownloadPage]),
            LaunchUnverified => ("launch_unverified", 3, &[Retry]),
            SteamRunning => (
                if platform == Platform::Linux {
                    "steam_running_linux"
                } else {
                    "steam_running"
                },
                2,
                &[Retry],
            ),
            LoaderConflict => {
                values.insert(
                    "file",
                    self.path
                        .as_deref()
                        .and_then(|s| s.rsplit(['/', '\\']).next())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("run.sh")
                        .into(),
                );
                ("loader_conflict", 3, &[Retry, OpenGameFolder])
            }
            EngineTimeout => ("engine_timeout", 2, &[Retry, Refresh]),
            ElevationCancelled => ("elevation_cancelled", 1, &[Retry, Elevated]),
            Unknown | GameRunning => ("unknown", 2, &[CopyDetails, Contact, Retry]),
        };
        let key = format!("umm.failure.{id}");
        Guide {
            reason_key: format!("{key}.{reason}"),
            key,
            steps,
            actions,
            values,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Retry,
    Elevated,
    WindowsSecurity,
    ManageApp,
    OpenGameFolder,
    SteamVerify,
    ChooseGame,
    Refresh,
    DownloadPage,
    CopyDetails,
    Contact,
}
impl Action {
    pub fn key(self) -> &'static str {
        match self {
            Self::Retry => "umm.action.retry",
            Self::Elevated => "umm.action.elevated",
            Self::WindowsSecurity => "umm.action.windowsSecurity",
            Self::ManageApp => "umm.action.appManagement",
            Self::OpenGameFolder => "umm.action.openGameFolder",
            Self::SteamVerify => "umm.action.steamVerify",
            Self::ChooseGame => "umm.action.chooseGame",
            Self::Refresh => "umm.action.refresh",
            Self::DownloadPage => "umm.action.downloadPage",
            Self::CopyDetails => "umm.action.copyDetails",
            Self::Contact => "umm.action.contact",
        }
    }
}
/// key에 .title, .toast, .step1 등을 붙여 사용한다. 마지막 동작이 기본 동작이다.
pub struct Guide {
    pub key: String,
    pub steps: u8,
    pub actions: &'static [Action],
    pub reason_key: String,
    pub values: BTreeMap<&'static str, String>,
}
pub fn format_bytes(bytes: f64) -> String {
    if bytes < 1048576. {
        return format!("{}KB", (bytes / 1024.).round().max(1.));
    }
    let (unit, size) = if bytes < 1073741824. {
        ("MB", 1048576.)
    } else {
        ("GB", 1073741824.)
    };
    format!("{:.1}{unit}", (bytes / size * 10.).round() / 10.)
}
pub fn short_version(v: Option<&str>) -> &str {
    let s = v.unwrap_or_default();
    if let Some(prefix) = s.strip_suffix(".0")
        && prefix.matches('.').count() >= 2
        && prefix
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    {
        prefix
    } else {
        s
    }
}
