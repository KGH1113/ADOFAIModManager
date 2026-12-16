//! 게임 로그와 UMM 로그 페이지.
pub mod action;
pub mod effect;
pub mod state;
pub mod update;

pub use action::Action;
pub use effect::Effect;
pub use state::State;
pub use update::update;

use crate::QueryPolicy;

/// A log is read fresh each time. One more try covers a game that is still writing the file.
pub const QUERY: QueryPolicy = QueryPolicy {
    stale_ms: 0,
    retries: 1,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    #[default]
    Game,
    Umm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLog {
    pub exists: bool,
    pub text: String,
    pub path: Option<String>,
}

impl From<crate::engine::EngineResponse> for GameLog {
    fn from(r: crate::engine::EngineResponse) -> Self {
        Self {
            exists: r.log_exists.unwrap_or_default(),
            text: r.log_text.unwrap_or_default(),
            path: r.log_path,
        }
    }
}

// Temporary: the old page in the app crate still calls this. Removed when the page moves.
impl LogSource {
    pub fn query(self, path: Option<&str>) -> Option<(serde_json::Value, QueryPolicy)> {
        let action = match self {
            Self::Game => "gamelog",
            Self::Umm => "logtail",
        };
        Some((
            serde_json::json!({"action":action,"gamePath":path.filter(|s|!s.is_empty())?}),
            QUERY,
        ))
    }
}
