//! The game folder and what the engine last said about it.
use crate::engine::{AppMod, EngineResponse, InjectionMethod, InstalledMod, Launch};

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
    /// UMM is installed and a loader (Doorstop or the old assembly patch) is active.
    pub fn installed(&self) -> bool {
        let Some(status) = self.status.as_ref().and_then(|s| s.status.as_ref()) else {
            return false;
        };
        status.manager_installed == Some(true)
            && (status.doorstop_installed == Some(true)
                || match status.injection_method {
                    Some(InjectionMethod::None) => false,
                    Some(_) => true,
                    None => status.hook_installed == Some(true),
                })
    }
    pub fn launch(&self) -> Option<&Launch> {
        self.status.as_ref()?.launch.as_ref()
    }
    pub fn mods(&self) -> &[InstalledMod] {
        self.status.as_ref().map_or(&[], |s| &s.mods)
    }

    /// A newer snapshot from somewhere other than `StatusLoaded` (an install, a removal).
    /// It also settles a status read that is still in flight: its answer is stale now.
    pub fn replace(&mut self, status: EngineResponse) {
        self.loading = false;
        self.status_error = None;
        self.status = Some(status);
        self.revision = self.revision.wrapping_add(1);
    }
    /// Replace the mod list of the snapshot, as a mod command reports it.
    pub fn set_mods(&mut self, mods: Vec<InstalledMod>) {
        if let Some(status) = &mut self.status {
            status.mods = mods;
        }
    }
    /// Replace the mod list and the mods inside the app bundle, as the Mods page reads them.
    /// The rest of the snapshot stays, and whoever keeps a copy is told it changed.
    pub fn set_mod_list(&mut self, mods: Vec<InstalledMod>, app_mods: Vec<AppMod>) {
        if let Some(status) = &mut self.status {
            status.mods = mods;
            status.app_mods = app_mods;
        }
        self.touch();
    }
    /// Tell whoever keeps a copy of the status that it changed in place.
    pub fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn set_game_running(&mut self, running: bool) {
        if let Some(status) = &mut self.status {
            status.game_running = running;
        }
    }
    pub fn set_steam_running(&mut self, running: bool) {
        if let Some(launch) = self.status.as_mut().and_then(|s| s.launch.as_mut()) {
            launch.steam_running = running;
        }
    }
}
