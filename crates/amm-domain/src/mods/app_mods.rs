//! macOS 앱 번들 내부 모드 이동. 일부만 이동된 실패 뒤에는 전체 상태를 다시 읽는다.
use super::state::Game;
use crate::{
    Page,
    engine::AppModsMove,
    game::{
        Installation,
        failure::{Code, Failure},
        umm::UmmUpdate,
    },
    operations::Operations,
};
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Moving,
    Done,
    Failed,
}
#[derive(Debug, Default, Clone)]
pub struct AppMods {
    pub phase: Phase,
    pub confirm_open: bool,
    pub failure: Option<Failure>,
    pub details_open: bool,
    pub dismissed: bool,
    pub result: Option<AppModsMove>,
}
/// What a failed move asks of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aftermath {
    /// Nothing was waiting for this move.
    None,
    /// The game is running: nothing moved.
    GameRunning,
    /// Some mods may have moved: read the whole status again.
    Reload,
}
pub fn short_path(path: &str) -> String {
    let parts: Vec<_> = path.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    if parts.len() > 2 {
        format!("…/{}", parts[parts.len() - 2..].join("/"))
    } else {
        path.into()
    }
}
impl AppMods {
    /// The offer to move the mods shows as a toast: not while the UMM update's toast or a failed
    /// launch uses the slot, nor during the welcome guide.
    pub fn toast(
        &self,
        game: Option<&Installation>,
        update: &UmmUpdate,
        launch_failed: bool,
        page: Page,
        welcome: bool,
    ) -> bool {
        let Some(g) = game else { return false };
        let blocked = update.toast(g, page, welcome).is_some() || launch_failed;
        !welcome
            && !blocked
            && (self.phase != Phase::Idle
                || (!self.dismissed && page != Page::Mods && !g.app_mods.is_empty()))
    }
    pub fn list_key(&self, g: &Installation) -> Option<&'static str> {
        (!g.app_mods.is_empty()).then_some(if g.mods.is_empty() {
            "appMods.empty.title"
        } else {
            "appMods.subtitle"
        })
    }
    /// Start moving. Returns the game to move the mods of.
    pub fn begin(&mut self, game: &Game, ops: &mut Operations) -> Option<String> {
        let path = game.path.clone().filter(|p| !p.is_empty())?;
        if self.phase == Phase::Moving || !ops.begin("appMods.moving") {
            return None;
        }
        self.confirm_open = false;
        self.phase = Phase::Moving;
        self.failure = None;
        self.details_open = false;
        self.result = None;
        Some(path)
    }
    pub fn retry(&mut self, game: &Game, ops: &mut Operations) -> Option<String> {
        self.details_open = false;
        self.begin(game, ops)
    }
    pub fn moved(&mut self, result: Option<AppModsMove>) {
        if self.phase != Phase::Moving {
            return;
        }
        self.phase = Phase::Done;
        self.result = Some(result.unwrap_or(AppModsMove { moved: 0, kept: 0 }));
    }
    pub fn failed(&mut self, f: Failure) -> Aftermath {
        if self.phase != Phase::Moving {
            return Aftermath::None;
        }
        if f.code == Code::GameRunning {
            self.phase = Phase::Idle;
            Aftermath::GameRunning
        } else {
            self.phase = Phase::Failed;
            self.failure = Some(f);
            Aftermath::Reload
        }
    }
    pub fn done_keys(&self) -> Option<(&'static str, &'static str)> {
        let r = self.result.as_ref()?;
        Some(if r.moved == 0 && r.kept > 0 {
            ("appMods.doneOnlyKept", "appMods.doneOnlyKeptHint")
        } else if r.kept > 0 {
            ("appMods.done", "appMods.doneKept")
        } else {
            ("appMods.done", "appMods.doneHint")
        })
    }
    pub fn dismiss(&mut self) {
        self.phase = Phase::Idle;
        self.failure = None;
        self.details_open = false;
        self.dismissed = true;
    }
    pub fn finish(&mut self) {
        self.phase = Phase::Idle;
        self.result = None;
    }
}
