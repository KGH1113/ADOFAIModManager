//! AMM의 순수 도메인 모델. 파일, 네트워크, 시계와 화면은 호출자가 담당한다.
pub mod engine;

/// 엔진과 UI에서 사용하는 운영체제 구분.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}
pub mod catalog;
pub mod mods;
pub mod onboarding;
mod schema;
/// 쿼리 결과를 새 값으로 간주하는 시간과 추가 시도 횟수.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryPolicy {
    pub stale_ms: u64,
    pub retries: u8,
}
pub fn page_active(visible: bool, focused: bool, require_focus: bool) -> bool {
    visible && (!require_focus || focused)
}
pub mod installation;
pub mod operations;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    #[default]
    Install,
    Catalog,
    Mods,
    Logs,
}
