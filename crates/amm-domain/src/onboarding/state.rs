//! What the welcome guide shows and what it waits for.
use super::{
    Recommendation, State as Guide, Step, action::Action, editor::Editor, intro::Intro,
    recommendations::Flow,
};
use crate::installation::{Installation, Manager};

/// The game as the guide needs it. `flow` copies it from `game::State` after every action, so
/// `update` can decide without reading another feature.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Game {
    pub installation: Option<Installation>,
    /// The game folder, detected or only saved. The keys are read from and written to it.
    pub path: Option<String>,
}

/// What holds the window, as `flow` computes it from the other features.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// Another feature holds the engine: a UMM job, a mod command, an app update.
    pub held: bool,
    /// A dialog or overlay of another feature is open.
    pub modal: bool,
}

/// The tip of the Steam beta guide that is open.
#[derive(Debug, Default, Clone)]
pub struct Alpha {
    pub active: usize,
    /// The access code's copy button shows its check mark.
    pub copied: bool,
}

/// The tour of Element's features.
#[derive(Debug, Clone)]
pub struct Tour {
    pub active: usize,
    /// The before/after split, in percent.
    pub split: u8,
    /// The split handle has the keyboard.
    pub focused: bool,
}
impl Default for Tour {
    fn default() -> Self {
        Self {
            active: 0,
            split: 50,
            focused: false,
        }
    }
}

/// Which control of the TUF slides has the keyboard.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Heading,
    Tabs,
    Slider,
}

/// The slides that introduce TUF.
#[derive(Debug, Default, Clone)]
pub struct Tuf {
    pub intro: Intro,
    pub focus: Focus,
    /// The slide and the difficulty that were on screen before the last move.
    pub from: Option<(super::intro::Slide, super::intro::Difficulty)>,
    /// Counts the slide moves. The view starts its transition clock when this changes.
    pub moves: u32,
    /// Counts the changes of the difficulty emblem.
    pub emblems: u32,
}

/// The recommended mods that are being installed, and how the last try ended.
#[derive(Debug, Default, Clone)]
pub struct Batch {
    pub flow: Flow,
    /// The key of the message and the engine's detail of the failure, until it is closed.
    pub error: Option<(&'static str, String)>,
    /// The failure dialog shows its details.
    pub details: bool,
    pub(super) manager: Manager,
    /// The run installs Element alone: the guide goes on to the key editor when it ends.
    pub(super) element: bool,
    /// Counts the runs. An answer for an older run is dropped.
    pub run: u32,
    /// Counts the downloads, for their request ids. Survives a replay of the guide.
    pub(super) requests: u64,
}

/// What the step that was left showed, kept for the view to draw while it fades out.
#[derive(Debug, Clone)]
pub struct Leaving {
    pub flow: Guide,
    pub alpha: Alpha,
    pub tour: Tour,
    pub tuf: Tuf,
    pub manual_seen: bool,
}

/// What `update` leaves for `flow` to carry to other features. `flow` empties it after every
/// action.
#[derive(Debug, Default, Clone)]
pub struct Outbox {
    /// Read the game status, unless another read is running or something holds the window.
    pub check_game: bool,
    /// Read the game status.
    pub refresh_game: bool,
    /// A mod command reported the mods: the game status takes the list.
    pub mods: Option<Vec<crate::engine::InstalledMod>>,
    /// The guide was finished: the settings remember it.
    pub completed: bool,
}

#[derive(Debug, Default, Clone)]
pub struct State {
    /// The guide covers the pages.
    pub open: bool,
    /// Where in the guide the person is.
    pub flow: Guide,
    /// The language menu is open.
    pub language: bool,
    /// The note about the setup of TUFHelper is open.
    pub details: bool,
    /// The manual guide of the launch option was opened during the install step.
    pub manual_seen: bool,
    pub alpha: Alpha,
    pub keys: Editor,
    pub tour: Tour,
    pub tuf: Tuf,
    pub batch: Batch,
    /// The lock a save or an install holds while it works.
    pub operation: Option<&'static str>,
    pub game: Game,
    pub gate: Gate,
    /// The step the guide just left, and how many times it moved.
    pub leaving: Option<Box<Leaving>>,
    pub moves: u32,
    /// Counts the starts of the beta watch. An older watch's timer is dropped.
    pub watch: u32,
    /// The last key press was the guide's: the window must not handle it again.
    pub claimed: bool,
    pub outbox: Outbox,
    timers: Vec<(u64, Action)>,
}

impl State {
    /// Something holds the window: a save, an install, or another feature's job.
    pub fn locked(&self) -> bool {
        self.gate.held || self.operation.is_some()
    }
    /// The game's manual launch-option dialog is the guide's install step: its button says
    /// "continue" and goes on to the next step.
    pub fn continues_manual(&self) -> bool {
        self.open && self.flow.step == super::Step::Installation
    }
    /// What the guide's own work holds. `AppState::busy` counts it.
    pub fn hold(&self) -> Option<&'static str> {
        self.operation
    }
    /// The installation the guide decides from, or an empty one before the first status.
    pub fn installation(&self) -> Installation {
        self.game.installation.clone().unwrap_or_else(absent)
    }
    pub fn game_running(&self) -> bool {
        self.game
            .installation
            .as_ref()
            .is_some_and(|g| g.game_running)
    }
    /// A failed install shows its dialog.
    pub fn error_open(&self) -> bool {
        self.open && self.batch.error.is_some()
    }
    /// Some part of the guide may take the next key press: a dialog, a menu, a key capture, the
    /// TUF slides or the before/after handle.
    pub fn listening(&self) -> bool {
        self.open
            && (self.batch.error.is_some()
                || self.language
                || self.details
                || self.keys.recording
                || self.keys.selected.is_some()
                || self.flow.step == Step::TufIntro
                || self.tour.focused)
    }
    pub fn present(&self, key: Recommendation) -> bool {
        self.game
            .installation
            .as_ref()
            .is_some_and(|g| super::present(g, key))
    }
    /// The step list, progress and button states all follow what is installed now.
    pub fn progress(&self) -> (Option<usize>, usize) {
        let g = self.installation();
        self.flow
            .progress(g.alpha_installed, super::present(&g, Recommendation::Jrp))
    }

    /// Start the guide over from its first page. What outlives a visit stays.
    pub(super) fn restart(&mut self) {
        let keep = Self {
            game: std::mem::take(&mut self.game),
            gate: self.gate,
            moves: self.moves.wrapping_add(1),
            watch: self.watch.wrapping_add(1),
            keys: Editor {
                seq: self.keys.seq.wrapping_add(1),
                ..Editor::default()
            },
            batch: Batch {
                run: self.batch.run.wrapping_add(1),
                requests: self.batch.requests,
                ..Batch::default()
            },
            timers: std::mem::take(&mut self.timers),
            ..Self::default()
        };
        *self = keep;
    }
    /// What the guide shows while it fades out of `leaving`.
    pub fn shown(&self, leaving: &Leaving) -> Self {
        Self {
            flow: leaving.flow,
            alpha: leaving.alpha.clone(),
            tour: leaving.tour.clone(),
            tuf: leaving.tuf.clone(),
            manual_seen: leaving.manual_seen,
            leaving: None,
            ..self.clone()
        }
    }
    pub(super) fn arm(&mut self, delay_ms: u64, action: Action) {
        self.timers.push((delay_ms, action));
    }
    /// The timers asked for since the last call. `flow` schedules them.
    pub fn take_timers(&mut self) -> Vec<(u64, Action)> {
        std::mem::take(&mut self.timers)
    }
    /// What no action should leave behind: a key capture while nothing can be edited.
    pub(super) fn settle(&mut self) {
        let step = self.flow.step;
        let busy = self.locked() || self.game_running() || self.gate.modal;
        if busy && matches!(step, Step::ElementKeys | Step::KeyBindings) {
            self.keys.blur();
        }
        if busy && step == Step::ModSettings {
            self.keys.recording = false;
        }
        let editing = !self.locked()
            && !self.game_running()
            && self.keys.shortcut.is_some()
            && !self.keys.failed;
        if step == Step::ModSettings && !editing {
            self.keys.recording = false;
        }
        if self.gate.modal {
            self.keys.blur();
        }
    }
}

/// The empty installation that stands in before the engine has answered.
pub fn absent() -> Installation {
    crate::engine::parse(serde_json::json!({"ok":false,"detected":false}))
        .expect("empty installation")
        .into()
}
