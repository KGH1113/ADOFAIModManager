//! UMM 작업의 상태 전이. Effect는 `game::update`가 바깥에 시키고 그 결과를 State로 돌려받는다.
//! Steam 종료부터 재시작 요청까지는 같은 작업 잠금을 유지한다.
use super::{
    failure::{Code, Failure},
    installation::{Installation, Outcome},
    state::State,
};
use crate::{
    Page,
    engine::{EngineResponse, Launch, LaunchState},
};
use serde_json::{Value, json};

/// What a job asks the engine for. `Option` only writes Steam's launch option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Install,
    Repair,
    Update,
    Remove,
    Restore,
    Option,
}
/// Whether the engine writes Steam's launch option along with an install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOption {
    Auto,
    Write,
    Skip,
}
impl Job {
    pub fn label(self) -> &'static str {
        match self {
            Self::Update => "umm.update.running",
            Self::Install | Self::Repair => "onboarding.umm.install",
            Self::Option => "launch.running",
            _ => "operation.busy",
        }
    }
    /// The engine's request for this job. `amm-effects` reads it as an `EngineRequest`.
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
/// What the person answered to a dialog of the job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Quit,
    Paste,
    Account(String),
    Retry,
    Elevated,
}
/// Only a failed install on Windows can be retried with administrator rights.
pub fn can_elevate(platform: crate::Platform, kind: Kind, failure: Option<&Failure>) -> bool {
    platform == crate::Platform::Windows
        && matches!(kind, Kind::Install | Kind::Repair | Kind::Update)
        && failure.is_some_and(|f| matches!(f.code, Code::AccessDenied | Code::ElevationCancelled))
}
/// One engine job, as `amm-effects` runs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub job: Job,
    pub path: String,
    pub account: Option<String>,
    pub option: WriteOption,
    /// Only an explicit administrator retry of an install asks for this.
    pub elevated: bool,
}
impl Run {
    pub fn request(&self) -> Value {
        self.job
            .request(&self.path, self.account.as_deref(), self.option)
    }
}
/// The Steam account the person picked, paired with the one game it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Account {
    pub id: String,
    pub path: String,
}
impl Account {
    /// 저장소 오류나 이전 형식은 선택되지 않은 것으로 처리한다.
    pub fn saved(value: serde_json::Value) -> Option<Self> {
        value
            .is_object()
            .then(|| serde_json::from_value(value).ok())
            .flatten()
    }
    pub fn for_path(&self, path: Option<&str>) -> Option<&str> {
        (!self.id.is_empty() && !self.path.is_empty() && Some(self.path.as_str()) == path)
            .then_some(&self.id)
    }
    /// The status read that asks again with this account, if the game the engine found is the
    /// one the account belongs to and the engine did not already use it.
    pub fn reload_after_detection(
        &self,
        requested: Option<&str>,
        status: &Installation,
    ) -> Option<(String, String)> {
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
        Some((self.path.clone(), id.to_owned()))
    }
}

pub const STEAM_QUIT_TIMEOUT_MS: u64 = 30_000;
pub const STEAM_RETURN_TIMEOUT_MS: u64 = 30_000;
pub const STEAM_POLL_MS: u64 = 1_000;
pub const STEAM_CHECK_MS: u64 = 4_000;
pub const DONE_MS: u64 = 4_500;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Updating,
    Done,
    Failed,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Toast,
    Page,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Update,
    Install,
    Repair,
    Option,
}
impl Kind {
    fn job(self) -> Job {
        match self {
            Self::Update => Job::Update,
            Self::Install => Job::Install,
            Self::Repair => Job::Repair,
            Self::Option => Job::Option,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Quit,
    Install,
    Relaunch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Account,
    Quit,
    StillOpen,
    Manual,
}
/// The next outside step of a UMM job. `game::update` turns it into a `game::Effect`.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// 확인 실패 또는 4초 시간 초과는 None으로 전달한다.
    CheckSteam,
    /// Read the status again, with this Steam account.
    Load {
        path: String,
        account: Option<String>,
    },
    Execute(Run),
    QuitSteam(String),
    OpenSteam(String),
    LaunchGame {
        path: String,
        steam_was_running: Option<bool>,
    },
}
#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Waiting {
    #[default]
    None,
    Account,
    Check {
        fresh: bool,
    },
    Refresh,
    Quit,
    Execute,
    Launch,
    Reopen,
}
#[derive(Debug, Clone)]
enum Finish {
    Success {
        manual: Option<String>,
        inexact: bool,
    },
    Failure(Failure),
    Cancelled,
}
#[derive(Debug, Default, Clone)]
pub struct UmmUpdate {
    pub phase: Phase,
    pub source: Source,
    pub kind: Kind,
    pub failure: Option<Failure>,
    pub elevated: bool,
    pub dismissed: bool,
    pub details_open: bool,
    pub step: Option<Step>,
    pub dialog: Option<Dialog>,
    pub account: Option<Account>,
    pub reserved: bool,
    pub starting: bool,
    pub quit_steam: bool,
    pub manual_reason: Option<String>,
    pub restore_inexact: bool,
    pub launch_after: bool,
    pub completed: Option<Kind>,
    pub steam_not_back: bool,
    path: String,
    waiting: Waiting,
    finish: Option<Finish>,
    quit_deadline: Option<u64>,
    return_deadline: Option<u64>,
}
impl UmmUpdate {
    /// A job of another game's folder is gone: nothing of it stays, but the saved account.
    pub fn fresh(account: Option<Account>) -> Self {
        Self {
            account,
            ..Default::default()
        }
    }
    /// An outside step of the job is in flight, so the shared lock is held.
    pub fn working(&self) -> bool {
        self.waiting != Waiting::None
    }
    /// Stop watching for Steam to come back.
    pub fn stop_watching(&mut self) {
        self.return_deadline = None;
    }
    pub fn open_manual(&mut self, reason: Option<&str>) {
        self.dialog = Some(Dialog::Manual);
        self.manual_reason = Some(reason.unwrap_or("skipped").into());
    }
    /// welcome의 계속 버튼을 눌렀을 때만 true를 반환한다.
    pub fn close_dialog(&mut self, continue_welcome: bool) -> bool {
        let manual = self.dialog.take() == Some(Dialog::Manual);
        if !manual {
            self.launch_after = false;
            if self.phase == Phase::Idle {
                self.step = None
            }
        }
        manual && continue_welcome
    }
    pub fn cancel_quit(&mut self) {
        self.phase = Phase::Idle;
        self.step = None;
        self.launch_after = false;
    }
    pub fn cancel(&mut self) {
        self.phase = Phase::Idle;
        self.failure = None;
        self.launch_after = false;
    }
    pub fn dismiss(&mut self) {
        self.cancel();
        self.dismissed = true;
        self.details_open = false;
    }
    pub fn close_details(&mut self) {
        self.details_open = false;
        if self.source == Source::Page {
            self.phase = Phase::Idle;
            self.failure = None
        }
    }
    pub fn finish(&mut self) {
        self.phase = Phase::Idle
    }
    pub fn toast(&self, g: &Installation, page: Page, welcome: bool) -> Option<Kind> {
        if welcome || page == Page::Install || !g.installed {
            return None;
        }
        match self.phase {
            Phase::Idle if !self.dismissed && g.update_available && !g.kept() => Some(Kind::Update),
            Phase::Idle
                if !self.dismissed
                    && self.dialog.is_none()
                    && g.needs_option()
                    && (g.kept()
                        || (!g.update_available
                            && g.launch
                                .as_ref()
                                .is_some_and(|l| l.state == LaunchState::Missing))) =>
            {
                Some(Kind::Option)
            }
            Phase::Updating => Some(self.kind),
            Phase::Failed | Phase::Done if self.source == Source::Toast => Some(self.kind),
            _ => None,
        }
    }
    /// 재시작 후 감시는 잠금과 별개다. true이면 감시를 종료한다.
    pub fn steam_returned(&mut self, running: Option<bool>, now: u64) -> bool {
        let Some(deadline) = self.return_deadline else {
            return true;
        };
        if running.unwrap_or(true) || now >= deadline {
            self.steam_not_back = running == Some(false);
            self.return_deadline = None;
            return true;
        }
        false
    }
}
impl State {
    /// 시작 조건을 확인한 뒤 첫 요청을 반환한다. None은 진행 불가 또는 대화 상자 대기이다.
    pub fn start_umm(&mut self, source: Source, kind: Kind, launch_after: bool) -> Option<Effect> {
        self.begin_umm(source, kind, launch_after, false)
    }
    fn begin_umm(
        &mut self,
        source: Source,
        kind: Kind,
        launch_after: bool,
        retry: bool,
    ) -> Option<Effect> {
        let path = self.path().filter(|p| !p.is_empty())?.to_string();
        let u = &mut self.umm;
        if self.operations.busy() || u.starting || u.phase == Phase::Updating || u.dialog.is_some()
        {
            return None;
        }
        self.done_armed = false;
        u.path = path;
        u.kind = kind;
        u.source = source;
        u.launch_after = launch_after;
        u.failure = None;
        u.manual_reason = None;
        u.restore_inexact = false;
        u.completed = None;
        u.steam_not_back = false;
        if !retry {
            u.elevated = false;
            u.quit_steam = false
        }
        let Some(launch) = self
            .installation
            .as_ref()
            .and_then(|g| g.launch.as_ref())
            .filter(|l| l.writable())
        else {
            return self.execute_umm(WriteOption::Auto);
        };
        if launch.account_ambiguous
            && u.account
                .as_ref()
                .and_then(|a| a.for_path(Some(&u.path)))
                .is_none()
        {
            u.dialog = Some(Dialog::Account);
            return None;
        }
        u.starting = true;
        u.waiting = Waiting::Check { fresh: false };
        Some(Effect::CheckSteam)
    }
    pub fn retry_umm(&mut self) -> Option<Effect> {
        if self.operations.busy() || self.umm.starting {
            return None;
        }
        let u = &mut self.umm;
        u.details_open = false;
        u.phase = Phase::Idle;
        u.dialog = None;
        let args = (u.source, u.kind, u.launch_after);
        self.begin_umm(args.0, args.1, args.2, true)
    }
    pub fn retry_elevated(&mut self) -> Option<Effect> {
        if self.operations.busy() || self.umm.starting {
            return None;
        }
        self.umm.elevated = true;
        self.execute_umm(WriteOption::Auto)
    }
    pub fn pick_account(&mut self, id: String) -> Option<Effect> {
        let u = &mut self.umm;
        if u.path.is_empty() || u.starting {
            return None;
        }
        u.account = Some(Account {
            id,
            path: u.path.clone(),
        });
        u.starting = true;
        u.dialog = None;
        u.waiting = Waiting::Account;
        Some(self.load_umm())
    }
    /// The status read of the game this job works on, with the account that was picked for it.
    fn load_umm(&self) -> Effect {
        let path = self.umm.path.clone();
        let account = self.account_for(Some(&path)).map(str::to_owned);
        Effect::Load { path, account }
    }
    /// 계정 변경 또는 종료 안내 전 새로 고침. 읽기 실패 시 직전 상태를 유지한다.
    pub fn umm_loaded(&mut self, result: Option<EngineResponse>) -> Option<Effect> {
        // A newer snapshot replaces the status read that is in flight, whatever waits for it.
        let fresh = result.is_some();
        if let Some(status) = result {
            self.replace(status);
        }
        let u = &mut self.umm;
        if !matches!(u.waiting, Waiting::Account | Waiting::Refresh) {
            return None;
        }
        if u.waiting == Waiting::Refresh {
            u.starting = false;
            u.dialog = Some(Dialog::Quit);
            u.waiting = Waiting::None;
            return None;
        }
        let l = self.installation.as_ref().and_then(|g| g.launch.as_ref());
        if !fresh || l.is_some_and(Launch::writable) {
            u.waiting = Waiting::Check { fresh };
            return Some(Effect::CheckSteam);
        }
        u.starting = false;
        u.waiting = Waiting::None;
        if u.kind != Kind::Option {
            return self.execute_umm(WriteOption::Auto);
        }
        u.phase = Phase::Idle;
        let after = std::mem::take(&mut u.launch_after);
        if !l.is_some_and(|l| l.state == LaunchState::Set) {
            u.open_manual(l.and_then(|l| l.reason.as_deref()));
            return None;
        }
        after.then(|| Effect::LaunchGame {
            path: u.path.clone(),
            steam_was_running: None,
        })
    }
    pub fn steam_checked(&mut self, running: Option<bool>) -> Option<Effect> {
        let Waiting::Check { fresh } = self.umm.waiting else {
            return None;
        };
        if !running.unwrap_or(true) {
            self.umm.starting = false;
            self.umm.waiting = Waiting::None;
            return self.execute_umm(WriteOption::Write);
        }
        if !fresh {
            self.umm.waiting = Waiting::Refresh;
            return Some(self.load_umm());
        }
        self.umm.starting = false;
        self.umm.waiting = Waiting::None;
        self.umm.dialog = Some(Dialog::Quit);
        None
    }
    fn reserve(&mut self) -> bool {
        if !self.operations.begin(self.umm.kind.job().label()) {
            return false;
        }
        self.umm.reserved = true;
        true
    }
    fn release(&mut self) {
        if std::mem::take(&mut self.umm.reserved) {
            self.operations.finish(None)
        }
    }
    fn execute_umm(&mut self, option: WriteOption) -> Option<Effect> {
        if self.umm.path.is_empty() || (!self.umm.reserved && !self.reserve()) {
            return None;
        }
        let u = &mut self.umm;
        u.phase = Phase::Updating;
        u.failure = None;
        u.details_open = false;
        u.dialog = None;
        u.waiting = Waiting::Execute;
        if u.quit_steam {
            u.step = Some(Step::Install)
        }
        let account = u
            .account
            .as_ref()
            .and_then(|a| a.for_path(Some(&u.path)))
            .map(str::to_owned);
        Some(Effect::Execute(Run {
            job: u.kind.job(),
            path: u.path.clone(),
            account,
            option,
            elevated: u.elevated && u.kind != Kind::Option,
        }))
    }
    pub fn paste_instead(&mut self) -> Option<Effect> {
        self.umm.dialog = None;
        if self.umm.kind == Kind::Option {
            self.umm.open_manual(None);
            None
        } else {
            self.execute_umm(WriteOption::Skip)
        }
    }
    pub fn quit_steam(&mut self) -> Option<Effect> {
        if self.umm.dialog != Some(Dialog::Quit) {
            return None;
        }
        self.umm.dialog = None;
        if !self.reserve() {
            return None;
        }
        let u = &mut self.umm;
        u.phase = Phase::Updating;
        u.step = Some(Step::Quit);
        u.quit_steam = true;
        u.waiting = Waiting::Quit;
        Some(Effect::QuitSteam(u.path.clone()))
    }
    /// 종료 요청 자체의 성공 여부와 관계없이 1초마다 확인을 시작한다.
    pub fn quit_sent(&mut self, now: u64) {
        self.umm.quit_deadline = Some(now + STEAM_QUIT_TIMEOUT_MS)
    }
    /// 취소 직후에도 true인 동안은 Steam 종료를 감시해 필요하면 다시 연다.
    pub fn waiting_for_quit(&self) -> bool {
        self.umm.waiting == Waiting::Quit && self.umm.quit_deadline.is_some()
    }
    pub fn quit_poll(&mut self, running: Option<bool>, now: u64) -> Option<Effect> {
        let u = &mut self.umm;
        if u.waiting != Waiting::Quit {
            return None;
        }
        let deadline = u.quit_deadline?;
        let cancelled = u.step != Some(Step::Quit);
        if running == Some(false) {
            u.quit_deadline = None;
            if cancelled {
                u.finish = Some(Finish::Cancelled);
                return Some(self.reopen_steam());
            }
            return self.execute_umm(WriteOption::Write);
        }
        if now >= deadline {
            u.quit_deadline = None;
            u.waiting = Waiting::None;
            if cancelled {
                u.quit_steam = false
            } else {
                u.phase = Phase::Idle;
                u.step = None;
                u.dialog = Some(Dialog::StillOpen)
            }
            self.release()
        }
        None
    }
    /// 엔진 결과는 기존 읽기를 취소하고 교체한다.
    pub fn umm_result(&mut self, result: Result<EngineResponse, Box<Failure>>) -> Option<Effect> {
        // The snapshot always replaces the one on screen, even when nothing waits for it.
        let result = result.map(|status| {
            let game = Installation::from(status.clone());
            self.replace(status);
            game
        });
        let u = &mut self.umm;
        if u.waiting != Waiting::Execute {
            return None;
        }
        match result {
            Ok(game) => {
                let launch = game.launch.as_ref();
                let outcome = game.launch_result.as_ref().map(|v| v.outcome);
                let manual = outcome == Some(Outcome::Manual)
                    || (outcome == Some(Outcome::Skipped) && launch.is_some_and(|l| l.required))
                    || (u.launch_after && !launch.is_some_and(|l| l.state == LaunchState::Set));
                let reason = manual.then(|| {
                    game.launch_result
                        .as_ref()
                        .and_then(|v| v.reason.clone())
                        .or_else(|| launch.and_then(|l| l.reason.clone()))
                        .unwrap_or_else(|| "skipped".into())
                });
                u.finish = Some(Finish::Success {
                    manual: reason,
                    inexact: !game.game_files_restored,
                });
                if u.quit_steam {
                    u.step = Some(Step::Relaunch)
                }
                if u.launch_after && !manual {
                    u.waiting = Waiting::Launch;
                    return Some(Effect::LaunchGame {
                        path: u.path.clone(),
                        steam_was_running: Some(false),
                    });
                }
            }
            Err(f) => u.finish = Some(Finish::Failure(*f)),
        }
        if u.quit_steam {
            return Some(self.reopen_steam());
        }
        self.complete_umm();
        None
    }
    /// steam_run 요청이 실패한 경우에만 Steam 홈을 별도로 연다.
    pub fn launch_sent(&mut self, success: bool) -> Option<Effect> {
        if !success {
            self.launch.failed()
        }
        if self.umm.waiting != Waiting::Launch {
            return None;
        }
        if !success && self.umm.quit_steam {
            return Some(self.reopen_steam());
        }
        self.complete_umm();
        None
    }
    pub fn reopen_steam(&mut self) -> Effect {
        let u = &mut self.umm;
        u.steam_not_back = false;
        u.waiting = Waiting::Reopen;
        Effect::OpenSteam(u.path.clone())
    }
    pub fn steam_open_sent(&mut self, now: u64) {
        if self.umm.waiting != Waiting::Reopen {
            return;
        }
        self.umm.return_deadline = Some(now + STEAM_RETURN_TIMEOUT_MS);
        self.complete_umm()
    }
    fn complete_umm(&mut self) {
        let u = &mut self.umm;
        u.waiting = Waiting::None;
        u.step = None;
        u.quit_steam = false;
        u.starting = false;
        match u.finish.take() {
            Some(Finish::Success { manual, inexact }) => {
                u.phase = if manual.is_some() && u.kind == Kind::Option {
                    Phase::Idle
                } else {
                    Phase::Done
                };
                u.completed = Some(u.kind);
                u.restore_inexact = inexact;
                u.launch_after = false;
                if let Some(reason) = manual {
                    u.open_manual(Some(&reason))
                } else if u.source == Source::Page {
                    self.operations.notice = Some(match u.kind {
                        Kind::Update => "umm.update.done",
                        Kind::Option => "launch.toast.optionDone",
                        _ => "operation.complete",
                    })
                }
            }
            Some(Finish::Failure(f)) if f.code == Code::GameRunning => {
                u.phase = Phase::Idle;
                self.set_running(true);
            }
            Some(Finish::Failure(f)) => {
                u.phase = Phase::Failed;
                u.failure = Some(f);
                u.details_open = u.source == Source::Page;
            }
            Some(Finish::Cancelled) | None => {}
        }
        self.release();
    }
}
