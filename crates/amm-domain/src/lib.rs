//! AMM의 순수 도메인 모델. 파일, 네트워크, 시계와 화면은 호출자가 담당한다.
pub mod app;
pub mod app_update;
pub mod catalog;
pub mod engine;
pub mod env;
pub mod flow;
pub mod game;
pub mod i18n;
pub mod installation;
pub mod logs;
pub mod mods;
pub mod onboarding;
pub mod operations;
mod schema;
pub mod settings;
mod trace;
pub mod ui;

pub use app::{Action, AppState, Effect, update};
pub use env::Env;

/// 엔진과 UI에서 사용하는 운영체제 구분.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}
/// 쿼리 결과를 새 값으로 간주하는 시간과 추가 시도 횟수.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryPolicy {
    pub stale_ms: u64,
    pub retries: u8,
}
/// 창이 가려지면 중지한다. 미리보기는 창이 보여도 포커스가 필요하지 않다.
pub fn page_active(visible: bool, focused: bool, require_focus: bool) -> bool {
    visible && (!require_focus || focused)
}
/// 영속화는 호출자가 담당한다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    #[default]
    Install,
    Catalog,
    Mods,
    Logs,
}
