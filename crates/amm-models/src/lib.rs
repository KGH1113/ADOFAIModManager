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
pub mod onboarding;
mod schema;
