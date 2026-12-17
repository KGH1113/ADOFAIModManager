//! Installed mods, the ZIP import queue, removal and the move out of the app bundle.
use super::{app_mods::AppMods, badges::Badges, imports::Imports};
use crate::{
    catalog::CatalogMod,
    engine::{AppMod, InstalledMod},
    game,
    operations::Operations,
};

/// The game as the Mods page needs it. `flow` copies it from `game::State` after every
/// action, so `update` can decide without reading another feature.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Game {
    pub path: Option<String>,
    pub root: Option<String>,
    pub mods_path: Option<String>,
    pub detected: bool,
    pub running: bool,
    /// A status read is in flight.
    pub loading: bool,
    /// The installed mods, in the order the engine lists them.
    pub mods: Vec<InstalledMod>,
    /// The mods inside the macOS app bundle.
    pub app_mods: Vec<AppMod>,
}

impl Game {
    pub fn of(g: &game::State) -> Self {
        let status = g.status.as_ref();
        let info = status.and_then(|s| s.status.as_ref());
        Self {
            path: info.and_then(|s| s.app_path.clone()),
            root: info.and_then(|s| s.game_root.clone()),
            mods_path: info.and_then(|s| s.mods_path.clone()),
            detected: status.is_some_and(|s| s.detected),
            running: g.game_running(),
            loading: g.loading,
            mods: g.mods().iter().filter(|m| m.installed).cloned().collect(),
            app_mods: status.map_or_else(Vec::new, |s| s.app_mods.clone()),
        }
    }
    /// `self == Game::of(g)` without building the copy.
    pub fn matches(&self, g: &game::State) -> bool {
        let status = g.status.as_ref();
        let info = status.and_then(|s| s.status.as_ref());
        self.path.as_deref() == info.and_then(|s| s.app_path.as_deref())
            && self.root.as_deref() == info.and_then(|s| s.game_root.as_deref())
            && self.mods_path.as_deref() == info.and_then(|s| s.mods_path.as_deref())
            && self.detected == status.is_some_and(|s| s.detected)
            && self.running == g.game_running()
            && self.loading == g.loading
            && self.mods.iter().eq(g.mods().iter().filter(|m| m.installed))
            && self.app_mods.as_slice() == status.map_or(&[][..], |s| s.app_mods.as_slice())
    }
}

/// What the rest of the shell holds, which `update` cannot read. The shell sends it when it
/// changes (`Action::Gate`) until those features move to the flow.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// Another feature holds the engine: a UMM install, an app update.
    pub busy: bool,
    /// A dialog of another page is open.
    pub modal: bool,
    /// The game is starting.
    pub launching: bool,
    /// The welcome guide covers the pages.
    pub onboarding: bool,
}

impl Gate {
    pub fn held(self) -> bool {
        self.busy || self.modal || self.launching
    }
}

/// What `update` leaves for `flow` to carry to other features. `flow` empties it after every action.
#[derive(Debug, Default, Clone)]
pub struct Outbox {
    /// The newest mod list: the game status takes it.
    pub list: Option<super::action::ModList>,
    /// A command found the game running.
    pub game_running: bool,
    /// The mods changed, and the UMM log with them.
    pub logs_stale: bool,
    /// Timers to start, as `After` effects.
    pub timers: Vec<Timer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    /// The success notice goes away.
    Notice(u32),
    /// The finished-move toast goes away.
    MoveDone(u32),
}

#[derive(Debug, Default, Clone)]
pub struct State {
    pub game: Game,
    pub gate: Gate,
    /// The Mods page is the page on screen.
    pub open: bool,
    /// The list was read since the page opened.
    pub entered: bool,
    pub menu: bool,
    /// The mod the remove dialog asks about.
    pub removing: Option<InstalledMod>,
    /// The failure dialog: a code the dialog knows or the engine's own text.
    pub error: Option<String>,
    /// The success notice, as the timer that ends it.
    pub notice: Option<u32>,
    /// The lock of the mod commands. The import chain keeps it from the first step to the last.
    pub ops: Operations,
    /// The list read in flight, as its number. A newer one or a command makes it stale.
    pub list: Option<u32>,
    pub imports: Imports,
    /// The user cancelled the download that is running.
    pub cancelling: bool,
    /// The queue has files but no game: the Install page is open for it.
    pub waiting_for_game: bool,
    pub catalog: Option<Vec<CatalogMod>>,
    pub catalog_failed: bool,
    /// The update check in flight, as its number.
    pub checking: Option<u32>,
    pub badges: Badges,
    pub moves: AppMods,
    /// The finished-move toast's timer.
    pub done_timer: Option<u32>,
    /// The move guide shows the technical details.
    pub details: bool,
    pub copied: bool,
    /// Counts the reads, checks, timers and request ids handed out.
    pub seq: u32,
    pub outbox: Outbox,
}

impl State {
    pub fn installed(&self) -> &[InstalledMod] {
        &self.game.mods
    }
    /// A mod command (or an import step) holds the engine.
    pub fn busy(&self) -> bool {
        self.ops.busy()
    }
    /// A command runs, or a confirmation waits for the user.
    pub fn locked(&self) -> bool {
        self.ops.locked(self.imports.pending.is_some())
    }
    pub fn import_pending(&self) -> bool {
        self.imports.pending.is_some()
    }
    /// ZIP files waiting for their turn.
    pub fn queued(&self) -> usize {
        self.imports.queued()
    }
    /// A dialog of this page is open.
    pub fn modal(&self) -> bool {
        self.removing.is_some()
            || self.imports.pending.is_some()
            || self.error.is_some()
            || self.moves.confirm_open
            || self.moves.details_open
    }
    /// Escape closes something here.
    pub fn escapable(&self) -> bool {
        self.modal() || self.menu
    }
    /// A command of this page or of another feature holds the engine, or a confirmation waits.
    pub fn blocked(&self) -> bool {
        self.locked() || self.gate.busy
    }
    /// The page may change the mods now.
    pub fn can_change(&self) -> bool {
        !self.blocked()
            && !self.game.loading
            && self.game.detected
            && !self.game.running
            && self.game.path.is_some()
    }
    /// The catalog request that is also visible on the Mods tab.
    pub fn download(&self) -> Option<&super::imports::Download> {
        self.imports.download.as_ref()
    }
    pub fn completed_import(&self) -> Option<&super::imports::Completion> {
        self.imports.completed.as_ref()
    }

    /// Seed the update badges from an already validated catalog, without a second request.
    pub fn set_catalog(&mut self, items: Vec<CatalogMod>) {
        self.checking = None;
        self.catalog_failed = false;
        self.catalog = Some(items);
        self.rebuild_badges();
    }
    pub fn rebuild_badges(&mut self) {
        self.badges = Badges::new(
            &self.game.mods,
            self.catalog.as_deref(),
            self.catalog_failed,
        );
    }
    /// The next number: for reads, timers and request ids.
    pub(super) fn next(&mut self) -> u32 {
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }
}
