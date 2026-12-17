//! Steam 실행 요청과 1회 재전송. 모든 시간은 같은 시계의 밀리초 값이다.
use super::{
    state::State,
    umm::{Kind, Phase},
};
use crate::engine::LaunchState;
pub const LAUNCH_TIMEOUT_MS: u64 = 60_000;
const MAX_PREPARATION_MS: u64 = 300_000;
pub const STEAM_SETTLE_MS: u64 = 10_000;
pub const STEAM_POLL_MS: u64 = 2_000;
/// The part of Steam's console log that belongs to this launch. The engine side opens it when the
/// launch starts, remembering where the file ended, and reads what came after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogWatch {
    pub path: String,
    pub offset: u64,
}
/// What the sidebar's launch button asks of the person: the note about a missing option, and the
/// dialog that offers to add it first.
#[derive(Debug, Default, Clone)]
pub struct Prompt {
    pub popover: bool,
    pub confirm: bool,
}
impl Prompt {
    pub fn dismiss(&mut self) {
        self.popover = false;
        self.confirm = false;
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamStage {
    Preparing,
    Downloading,
    WaitingForUser,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ready,
    Steam,
    Starting,
    Running,
    Busy,
    Locked,
    NoOption,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    pub visible: bool,
    pub status: Status,
    pub unverified: bool,
}
#[derive(Debug, Default, Clone)]
pub struct GameLaunch {
    pub launching: Option<Attempt>,
    pub failed: bool,
    pub no_option_open: bool,
}
#[derive(Debug, Clone)]
pub struct Attempt {
    pub steam: bool,
    pub at: u64,
    pub path: Option<String>,
    pub steam_at: Option<u64>,
    pub resent: bool,
    /// Where Steam's log stood when this attempt started (Linux only).
    pub watch: Option<LogWatch>,
    stage: Option<SteamStage>,
    waiting_since: Option<u64>,
    timer_start: u64,
    timeout_ms: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    CheckSteam,
    Run(Option<String>),
    FinalCheck,
    CheckBeforeResend,
}
impl State {
    pub fn launch_button(&self, locked: bool) -> Button {
        let game = self.installation.as_ref();
        let launch = game.and_then(|g| g.launch.as_ref());
        let visible = game.is_some_and(|g| g.installed) && launch.is_some_and(|l| l.steam_found);
        let needs = launch.is_some_and(|l| l.required) && !game.is_some_and(|g| g.patched());
        let unverified = needs && launch.is_some_and(|l| l.state == LaunchState::Unknown);
        let status = if game.is_some_and(|g| g.game_running) {
            Status::Running
        } else if let Some(a) = &self.launch.launching {
            if a.stage == Some(SteamStage::Downloading) {
                Status::Busy
            } else if a.steam {
                Status::Starting
            } else {
                Status::Steam
            }
        } else if self.umm.phase == Phase::Updating && self.umm.kind == Kind::Update {
            Status::Busy
        } else if locked {
            Status::Locked
        } else if unverified || needs && launch.is_some_and(|l| l.state == LaunchState::Missing) {
            Status::NoOption
        } else {
            Status::Ready
        };
        Button {
            visible,
            status,
            unverified,
        }
    }
    pub fn press_launch(&mut self, locked: bool) -> Option<Effect> {
        match self.launch_button(locked).status {
            Status::NoOption => {
                self.launch.no_option_open = true;
                None
            }
            Status::Ready => Some(Effect::CheckSteam),
            _ => None,
        }
    }
}
impl GameLaunch {
    /// Steam 확인 실패(None)는 이미 실행 중인 것으로 간주한다.
    pub fn start(&mut self, path: Option<String>, steam: Option<bool>, now: u64) -> Effect {
        self.launching = Some(Attempt {
            steam: steam.unwrap_or(true),
            at: now,
            path: path.clone(),
            steam_at: None,
            resent: false,
            watch: None,
            stage: None,
            waiting_since: None,
            timer_start: now,
            timeout_ms: LAUNCH_TIMEOUT_MS,
        });
        self.failed = false;
        Effect::Run(path)
    }
    pub fn started(&mut self) {
        self.launching = None;
        self.failed = false
    }
    pub fn failed(&mut self) {
        self.launching = None;
        self.failed = true
    }
    pub fn steam_seen(&mut self, now: u64) {
        if let Some(a) = &mut self.launching
            && !a.steam
        {
            a.steam = true;
            a.steam_at = Some(now)
        }
    }
    pub fn waiting_for_user(&self) -> bool {
        self.launching
            .as_ref()
            .is_some_and(|a| a.waiting_since.is_some())
    }
    /// Steam accepted this URI. Never resend it while waiting for depots.
    /// Leave one settle interval to observe the game after preparation ends.
    pub fn steam_stage(&mut self, stage: Option<SteamStage>, now: u64) {
        let Some(a) = &mut self.launching else { return };
        a.stage = stage;
        // Explicit Steam prompts have no deadline. Preserve the attempt ID
        // and resume the remaining budget after the user responds.
        if stage == Some(SteamStage::WaitingForUser) {
            a.steam_at = None;
            a.waiting_since.get_or_insert(now);
            return;
        }
        if let Some(since) = a.waiting_since.take() {
            a.timer_start = a.timer_start.saturating_add(now.saturating_sub(since));
        }
        if stage.is_some() {
            a.steam_at = None;
            a.timeout_ms = now
                .saturating_sub(a.timer_start)
                .saturating_add(STEAM_SETTLE_MS)
                .clamp(LAUNCH_TIMEOUT_MS, MAX_PREPARATION_MS);
        }
    }
    pub fn timer(&self, now: u64) -> Option<Effect> {
        let a = self.launching.as_ref()?;
        if a.waiting_since.is_some() {
            return None;
        }
        if now.saturating_sub(a.timer_start) >= a.timeout_ms {
            return Some(Effect::FinalCheck);
        }
        if !a.resent
            && a.steam_at
                .is_some_and(|t| now.saturating_sub(t) >= STEAM_SETTLE_MS)
        {
            return Some(Effect::CheckBeforeResend);
        }
        (!a.steam).then_some(Effect::CheckSteam)
    }
    pub fn checked(&mut self, at: u64, check: Effect, running: Option<bool>) -> Option<Effect> {
        let a = self.launching.as_mut()?;
        if a.at != at {
            return None;
        }
        match check {
            Effect::FinalCheck => {
                if running.unwrap_or(false) {
                    self.started()
                } else {
                    self.failed()
                }
            }
            Effect::CheckBeforeResend if !a.resent => {
                a.resent = true;
                if running == Some(false) {
                    return Some(Effect::Run(a.path.clone()));
                }
            }
            _ => {}
        }
        None
    }
}
impl State {
    /// A launch is on its way: the running check before it, or the attempt itself.
    pub fn launch_pending(&self) -> bool {
        self.launch_check || self.launch.launching.is_some()
    }
    /// What the sidebar shows. A running check counts as starting.
    pub fn launch_status(&self, locked: bool) -> Status {
        if self.launch_check {
            return Status::Starting;
        }
        self.launch_button(locked).status
    }
    /// The sidebar warns that Steam has no launch option for the game.
    pub fn option_warning(&self, locked: bool) -> bool {
        self.launch_button(locked).status == Status::NoOption
    }
    /// The launch option could not be checked, as opposed to being absent.
    pub fn option_unverified(&self, locked: bool) -> bool {
        self.launch_button(locked).unverified
    }
}
