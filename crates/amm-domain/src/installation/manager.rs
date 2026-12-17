use super::{Installation, InstalledMod, launch::GameLaunch, umm::UmmUpdate};
use crate::operations::{Changes, Operations};
use serde_json::{Value, json};

#[derive(Debug)]
pub enum Operation<'a> {
    Toggle(&'a InstalledMod),
    Remove(&'a InstalledMod),
}
#[derive(Debug, PartialEq)]
pub enum Command {
    Engine(Value),
}
/// A copy of the game snapshot and the lock, for the mods and onboarding code that runs a command
/// on them. changes는 매 전이 뒤 take_changes로 한 번 소비한다.
#[derive(Default, Debug, Clone)]
pub struct Manager {
    pub selected_path: Option<String>,
    pub game: Option<Installation>,
    pub operations: Operations,
    /// Always the default here: `AppMods::toast` asks it whether the game's own toast shows.
    /// wave D: that rule reads `game::State` when the mods feature moves.
    pub update: UmmUpdate,
    pub launch: GameLaunch,
    pub changes: Changes,
}
impl Manager {
    pub fn take_changes(&mut self) -> Changes {
        std::mem::take(&mut self.changes)
    }
    pub fn path(&self) -> Option<&str> {
        self.game
            .as_ref()
            .and_then(|g| g.game_path.as_deref())
            .or(self.selected_path.as_deref())
    }
    pub fn set_running(&mut self, running: bool) -> bool {
        let Some(g) = self.game.as_mut() else {
            return false;
        };
        if g.game_running == running {
            return false;
        }
        g.game_running = running;
        self.changes.reload_status |= !running;
        true
    }
    pub fn can_change(&self, pending_import: bool) -> bool {
        !self.operations.locked(pending_import)
            && !self.game.as_ref().is_some_and(|g| g.game_running)
    }
    /// 일반 작업을 시작한다. 요청할 경로가 없으면 잠금을 풀고 선택 오류를 기록한다.
    pub fn begin(&mut self, op: Operation<'_>) -> Option<Command> {
        if !self.operations.begin("operation.busy") {
            return None;
        }
        let Some(path) = self.path().filter(|s| !s.is_empty()) else {
            self.operations.finish(Some("choose_game".into()));
            return None;
        };
        Some(Command::Engine(match op {
            Operation::Toggle(m) => {
                json!({"action":"setmodenabled","gamePath":path,"modId":m.id,"enabled":!m.enabled})
            }
            Operation::Remove(m) => json!({"action":"removemod","gamePath":path,"path":m.path}),
        }))
    }
    pub fn mutation_result(&mut self, result: Installation, notify: bool) {
        self.game = Some(result.keep_launch(self.game.as_ref()));
        self.changes.reload_logs = true;
        if notify {
            self.operations.notice = Some("operation.complete")
        }
        self.operations.finish(None)
    }
}
