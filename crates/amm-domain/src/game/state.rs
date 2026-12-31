//! The game folder, what the engine last said about it, the UMM job and the game launch.
use super::{
    action::Target,
    failure::Failure,
    installation::Installation,
    launch::{GameLaunch, Prompt},
    umm::{Account, Job, UmmUpdate},
};
use crate::{
    QueryPolicy,
    engine::{AppMod, EngineResponse, InstalledMod, Launch},
    operations::Operations,
};

/// 창이 다시 활성화될 때도 한 번 확인한다. 실패 시 다음 주기까지 기다린다.
pub const STATUS_QUERY: QueryPolicy = QueryPolicy {
    stale_ms: 15_000,
    retries: 1,
};
pub const GAME_RUNNING_POLL_MS: u64 = 2_000;
pub const ALPHA_POLL_MS: u64 = 3_000;

/// How often the page polls, as `State::poll` asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Poll {
    pub game_running_ms: Option<u64>,
    pub alpha_ms: Option<u64>,
    pub alpha_on_focus: bool,
    pub check_on_entry: bool,
}

#[derive(Debug, Default, Clone)]
pub struct State {
    /// The latest engine status snapshot. `None` until the first one arrives.
    pub status: Option<EngineResponse>,
    /// Why the last status read failed, until the next read starts.
    pub status_error: Option<String>,
    /// A status read is in flight.
    pub loading: bool,
    /// A game-running check is in flight.
    pub polling: bool,
    /// Counts the snapshots stored. Whoever keeps a copy of the status checks it to know when to copy again.
    pub revision: u32,
    /// The folder the user just picked, until its status has arrived.
    pub(super) chosen: Option<String>,
    /// What the saved settings said at the last read: the folder and the Steam account.
    pub saved: Target,
    /// `status` as the card and the launch button read it. Kept in step with `status`.
    pub installation: Option<Installation>,
    /// The install, update, repair or launch-option job, and what it asks the person.
    pub umm: UmmUpdate,
    /// The game launch through Steam.
    pub launch: GameLaunch,
    /// The sidebar's note and dialog about a missing launch option.
    pub prompt: Prompt,
    /// The lock a UMM job or a removal holds while it works, and the notice it leaves.
    pub operations: Operations,
    /// Remove or restore, waiting for the person to confirm.
    pub confirm: Option<Job>,
    /// The "more" menu of the install card is open.
    pub menu: bool,
    /// The account row picked in the account dialog.
    pub account: Option<String>,
    /// The failure guide shows its details.
    pub details: bool,
    /// A copy button shows its check mark.
    pub copied: bool,
    /// A line the install page shows for a few seconds after a job finished.
    pub notice: Option<&'static str>,
    /// Counts the notices, so an older notice's timer cannot clear a newer one.
    pub notice_seq: u32,
    /// The "done" toast has its timer, and this is its number.
    pub done_armed: bool,
    pub done_seq: u32,
    /// The game had the old assembly patch when the job started. It picks the steps' wording.
    pub previous_patch: bool,
    /// The running check before a launch is in flight.
    pub launch_check: bool,
    /// Counts the games the folder has pointed at. A view that keeps state per game resets when it changes.
    pub epoch: u32,
    /// What the state asked the timer for. `flow` turns it into `Effect::After`.
    timers: Vec<(u64, super::Action)>,
}

impl State {
    pub fn loaded(&self) -> bool {
        self.status.is_some()
    }
    pub fn detected(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.detected)
    }
    pub fn game_running(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.game_running)
    }
    pub fn app_path(&self) -> Option<&str> {
        self.status.as_ref()?.status.as_ref()?.app_path.as_deref()
    }
    /// The detected game's path, for features that read the game's files.
    pub fn selected_path(&self) -> Option<&str> {
        self.detected().then(|| self.app_path()).flatten()
    }
    /// The game folder, detected or only saved.
    pub fn path(&self) -> Option<&str> {
        self.app_path().or(self.saved.game_path.as_deref())
    }
    /// The Steam account saved for exactly this game.
    pub fn account_for(&self, path: Option<&str>) -> Option<&str> {
        self.umm.account.as_ref()?.for_path(path)
    }
    /// UMM is installed and a loader (Doorstop or the old assembly patch) is active.
    pub fn installed(&self) -> bool {
        self.installation.as_ref().is_some_and(|g| g.installed)
    }
    pub fn launch(&self) -> Option<&Launch> {
        self.status.as_ref()?.launch.as_ref()
    }
    pub fn mods(&self) -> &[InstalledMod] {
        self.status.as_ref().map_or(&[], |s| &s.mods)
    }
    /// The failure the UMM job ended with, if the guide has it.
    pub fn failure(&self) -> Option<&Failure> {
        self.umm.failure.as_ref()
    }

    /// A newer snapshot from somewhere other than `StatusLoaded` (an install, a removal).
    /// It also settles a status read that is still in flight: its answer is stale now.
    pub fn replace(&mut self, status: EngineResponse) {
        let before = self.installation.as_ref().and_then(|g| g.game_path.clone());
        self.loading = false;
        self.status_error = None;
        self.installation = Some(status.clone().into());
        self.status = Some(status);
        self.revision = self.revision.wrapping_add(1);
        if before != self.installation.as_ref().and_then(|g| g.game_path.clone()) {
            self.new_game();
        }
        if self.game_running() {
            self.launch.started();
        }
    }
    /// The folder points at another game: what belonged to the old one goes.
    fn new_game(&mut self) {
        self.account = None;
        self.umm = UmmUpdate::fresh(self.saved_account());
        self.notice = None;
        self.done_armed = false;
        self.confirm = None;
        self.menu = false;
        self.details = false;
        self.copied = false;
        self.launch = GameLaunch::default();
        self.launch_check = false;
        self.prompt.dismiss();
        self.epoch = self.epoch.wrapping_add(1);
    }
    fn saved_account(&self) -> Option<Account> {
        self.saved
            .account
            .clone()
            .map(|(path, id)| Account { path, id })
    }
    /// Remember the settings a status read was made with.
    pub(super) fn save_target(&mut self, target: &Target) {
        self.saved = target.clone();
        self.umm.account = self.saved_account();
    }
    /// Re-derive the card's view of the snapshot after a part of it changed.
    pub fn resync(&mut self) {
        self.installation = self.status.clone().map(Installation::from);
    }
    /// Replace the mod lists of the snapshot, as a mod command reports them.
    pub fn set_mod_lists(&mut self, mods: Vec<InstalledMod>, app_mods: Vec<AppMod>) {
        if let Some(status) = &mut self.status {
            status.mods = mods;
            status.app_mods = app_mods;
            self.resync();
        }
    }
    /// Replace the mod list of the snapshot, as a mod command reports it.
    pub fn set_mods(&mut self, mods: Vec<InstalledMod>) {
        if let Some(status) = &mut self.status {
            status.mods = mods;
            self.resync();
        }
    }
    /// Replace the mod list and the mods inside the app bundle, as the Mods page reads them.
    /// The rest of the snapshot stays, and whoever keeps a copy is told it changed.
    pub fn set_mod_list(&mut self, mods: Vec<InstalledMod>, app_mods: Vec<AppMod>) {
        if let Some(status) = &mut self.status {
            status.mods = mods;
            status.app_mods = app_mods;
            self.resync();
        }
        self.touch();
    }
    /// Tell whoever keeps a copy of the status that it changed in place.
    pub fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    /// The game started or quit. Returns whether that changed anything.
    pub fn set_running(&mut self, running: bool) -> bool {
        if running {
            self.launch.started()
        }
        let Some(status) = &mut self.status else {
            return false;
        };
        if status.game_running == running {
            return false;
        }
        status.game_running = running;
        self.resync();
        true
    }
    pub fn set_game_running(&mut self, running: bool) {
        self.set_running(running);
    }
    pub fn set_steam_running(&mut self, running: bool) {
        if let Some(launch) = self.status.as_mut().and_then(|s| s.launch.as_mut())
            && launch.steam_running != running
        {
            launch.steam_running = running;
            self.resync();
        }
    }
    pub fn poll(&self, watching_alpha: bool) -> Poll {
        let watch = watching_alpha && !self.operations.busy();
        Poll {
            game_running_ms: self.detected().then_some(GAME_RUNNING_POLL_MS),
            alpha_ms: watch.then_some(ALPHA_POLL_MS),
            alpha_on_focus: watching_alpha,
            check_on_entry: watch,
        }
    }
    /// Nothing may change the game while it runs or while a job holds the lock.
    pub fn can_change(&self, pending_import: bool) -> bool {
        !self.operations.locked(pending_import) && !self.game_running()
    }
    /// What holds the shared lock, if the game feature does: a job that waits for an outside step
    /// or one that has reserved the lock. `AppState::busy` counts it.
    pub fn hold(&self) -> Option<&'static str> {
        self.operations
            .label()
            .or_else(|| self.umm.working().then_some("operation.busy"))
    }
    /// Some feature has to close its dialog or menu on Escape.
    pub fn handles_escape(&self) -> bool {
        self.menu || self.modal()
    }
    /// A dialog of the game feature is open.
    pub fn modal(&self) -> bool {
        self.prompt.confirm
            || self.confirm.is_some()
            || self.umm.dialog.is_some()
            || self.umm.details_open
    }
    /// Show a line for a few seconds.
    pub fn show_notice(&mut self, key: &'static str) {
        self.notice = Some(key);
        self.notice_seq = self.notice_seq.wrapping_add(1);
        self.timers.push((
            super::umm::DONE_MS,
            super::Action::NoticeTick(self.notice_seq),
        ));
    }
    pub(super) fn arm_timer(&mut self, delay_ms: u64, action: super::Action) {
        self.timers.push((delay_ms, action));
    }
    /// The timers asked for since the last call. `flow` schedules them.
    pub fn take_timers(&mut self) -> Vec<(u64, super::Action)> {
        std::mem::take(&mut self.timers)
    }
}
