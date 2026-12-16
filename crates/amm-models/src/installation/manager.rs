use super::{Installation, InstalledMod, launch::GameLaunch, umm::UmmUpdate};
use crate::{
    QueryPolicy,
    operations::{Changes, Operations},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const STATUS_QUERY: QueryPolicy = QueryPolicy {
    stale_ms: 15_000,
    retries: 1,
};
/// 창이 다시 활성화될 때도 한 번 확인한다. 실패 시 다음 주기까지 기다린다.
pub const GAME_RUNNING_QUERY: QueryPolicy = QueryPolicy {
    stale_ms: 0,
    retries: 0,
};
pub const GAME_RUNNING_POLL_MS: u64 = 2_000;
pub const ALPHA_POLL_MS: u64 = 3_000;
pub const RUNTIME_QUERY_STALE_MS: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub path: String,
}
impl Account {
    /// 저장소 오류나 이전 형식은 선택되지 않은 것으로 처리한다.
    pub fn saved(value: Value) -> Option<Self> {
        value
            .is_object()
            .then(|| serde_json::from_value(value).ok())
            .flatten()
    }
    pub fn for_path(&self, path: Option<&str>) -> Option<&str> {
        (!self.id.is_empty() && !self.path.is_empty() && Some(self.path.as_str()) == path)
            .then_some(&self.id)
    }
    pub fn reload_after_detection(
        &self,
        requested: Option<&str>,
        status: &Installation,
    ) -> Option<Value> {
        let id = self.for_path(status.game_path.as_deref())?;
        if requested == Some(&self.path)
            || status
                .launch
                .as_ref()
                .and_then(|l| l.selected_account.as_deref())
                == Some(id)
        {
            return None;
        }
        Some(status_request(Some(&self.path), Some(id)))
    }
}
pub fn status_request(path: Option<&str>, account: Option<&str>) -> Value {
    let mut v = json!({"action":"status","gamePath":path});
    if let Some(id) = account.filter(|id| !id.is_empty()) {
        v["accountId"] = json!(id)
    }
    v
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Repair,
    Update,
    Remove,
    Restore,
    Option,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOption {
    Auto,
    Write,
    Skip,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Update => "umm.update.running",
            Self::Install | Self::Repair => "onboarding.umm.install",
            Self::Option => "launch.running",
            _ => "operation.busy",
        }
    }
    pub fn request(self, path: &str, account: Option<&str>, option: WriteOption) -> Value {
        let name = match self {
            Self::Remove => "remove",
            Self::Restore => "restore",
            Self::Option => "setlaunchoption",
            _ => "install",
        };
        let mut request = json!({"gamePath":path,"action":name});
        if let Some(id) = account.filter(|id| !id.is_empty()) {
            request["accountId"] = json!(id)
        }
        if self != Self::Option {
            request["forcePayload"] = json!(self == Self::Repair);
            match option {
                WriteOption::Write => request["launchOption"] = json!({"accountId":account}),
                WriteOption::Skip => request["launchOption"] = json!(false),
                WriteOption::Auto => {}
            }
        }
        request
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Poll {
    pub game_running_ms: Option<u64>,
    pub alpha_ms: Option<u64>,
    pub alpha_on_focus: bool,
    pub check_on_entry: bool,
}
#[derive(Debug)]
pub enum Operation<'a> {
    Refresh,
    Choose,
    Execute(Action),
    Toggle(&'a InstalledMod),
    Remove(&'a InstalledMod),
}
#[derive(Debug, PartialEq)]
pub enum Command {
    Refresh,
    Choose,
    Engine(Value),
}
/// 현재 선택된 게임의 스냅샷. changes는 매 전이 뒤 take_changes로 한 번 소비한다.
#[derive(Default, Debug)]
pub struct Manager {
    pub selected_path: Option<String>,
    pub game: Option<Installation>,
    pub operations: Operations,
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
    pub fn account_for(&self, path: Option<&str>) -> Option<&str> {
        self.update.account.as_ref()?.for_path(path)
    }
    pub fn load(&self, path: Option<&str>) -> Value {
        status_request(path, self.account_for(path))
    }
    pub fn poll(&self, watching_alpha: bool) -> Poll {
        let watch = watching_alpha && !self.operations.busy();
        Poll {
            game_running_ms: self
                .game
                .as_ref()
                .is_some_and(|g| g.detected)
                .then_some(GAME_RUNNING_POLL_MS),
            alpha_ms: watch.then_some(ALPHA_POLL_MS),
            alpha_on_focus: watching_alpha,
            check_on_entry: watch,
        }
    }
    pub fn set_running(&mut self, running: bool) -> bool {
        if running {
            self.launch.started()
        }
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
        let label = match op {
            Operation::Refresh => "common.refresh",
            Operation::Choose => "onboarding.game.choose",
            Operation::Execute(a) => a.label(),
            _ => "operation.busy",
        };
        if !self.operations.begin(label) {
            return None;
        }
        match op {
            Operation::Refresh => return Some(Command::Refresh),
            Operation::Choose => return Some(Command::Choose),
            _ => {}
        }
        let Some(path) = self.path().filter(|s| !s.is_empty()) else {
            self.operations.finish(Some("choose_game".into()));
            return None;
        };
        Some(Command::Engine(match op {
            Operation::Execute(a) => {
                a.request(path, self.account_for(Some(path)), WriteOption::Auto)
            }
            Operation::Toggle(m) => {
                json!({"action":"setmodenabled","gamePath":path,"modId":m.id,"enabled":!m.enabled})
            }
            Operation::Remove(m) => json!({"action":"removemod","gamePath":path,"path":m.path}),
            _ => unreachable!(),
        }))
    }
    /// 취소는 None. 유효한 경로를 선택한 경우만 설정을 갱신한다.
    pub fn choose_result(&mut self, result: Option<Installation>) {
        if let Some(g) = result {
            if !g.detected || g.game_path.as_deref().is_none_or(str::is_empty) {
                self.operations.finish(Some("invalid_game".into()));
                return;
            }
            self.selected_path = g.game_path.clone();
            self.game = Some(g);
        }
        self.operations.finish(None)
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
