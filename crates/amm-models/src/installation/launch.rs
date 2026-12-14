//! Steam 실행 요청과 1회 재전송. 모든 시간은 같은 시계의 밀리초 값이다.
use super::{
    LaunchState, Manager,
    umm::{Kind, Phase},
};
pub const LAUNCH_TIMEOUT_MS: u64 = 60_000;
const MAX_PREPARATION_MS: u64 = 300_000;
pub const STEAM_SETTLE_MS: u64 = 10_000;
pub const STEAM_POLL_MS: u64 = 2_000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamStage {
    Preparing,
    Downloading,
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
#[derive(Debug, Default)]
pub struct GameLaunch {
    pub launching: Option<Attempt>,
    pub failed: bool,
    pub no_option_open: bool,
}
#[derive(Debug)]
pub struct Attempt {
    pub steam: bool,
    pub at: u64,
    pub path: Option<String>,
    pub steam_at: Option<u64>,
    pub resent: bool,
    stage: Option<SteamStage>,
    timeout_ms: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    CheckSteam,
    Run(Option<String>),
    FinalCheck,
    CheckBeforeResend,
}
impl Manager {
    pub fn launch_button(&self, locked: bool) -> Button {
        let game = self.game.as_ref();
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
        } else if self.update.phase == Phase::Updating && self.update.kind == Kind::Update {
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
            stage: None,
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
    /// Steam accepted this URI. Never resend it while waiting for depots.
    /// Leave one settle interval to observe the game after preparation ends.
    pub fn steam_stage(&mut self, stage: Option<SteamStage>, now: u64) {
        let Some(a) = &mut self.launching else { return };
        a.stage = stage;
        if stage.is_some() {
            a.steam_at = None;
            a.timeout_ms = now
                .saturating_sub(a.at)
                .saturating_add(STEAM_SETTLE_MS)
                .clamp(LAUNCH_TIMEOUT_MS, MAX_PREPARATION_MS);
        }
    }
    pub fn timer(&self, now: u64) -> Option<Effect> {
        let a = self.launching.as_ref()?;
        if now.saturating_sub(a.at) >= a.timeout_ms {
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
