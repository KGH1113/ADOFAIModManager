use super::{
    Event, Recommendation,
    editor::Data,
    intro::{Control, Link, Navigation},
    keys::{KeyViewerStyle, UmmShortcut},
    state::{Focus, Game, Gate},
};
use crate::{
    catalog::CatalogMod,
    engine::{Inspection, InstalledMod},
    installation::Installation,
    trace::names,
};

/// A key press, as the window saw it.
#[derive(Debug, Clone)]
pub struct KeyPress {
    /// The key's name as GPUI gives it: `"left"`, `"tab"`, `"a"`.
    pub key: String,
    /// The physical key as a DOM code (`"KeyA"`), which the key bindings need.
    pub code: String,
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub platform: bool,
    /// The key repeats because it is held down.
    pub held: bool,
}

/// The answer to one step of the recommended-mods install.
#[derive(Debug, Clone)]
pub enum Reply {
    Game(Box<Installation>),
    Catalog(Vec<CatalogMod>),
    Download(String),
    Inspect(Inspection),
    Changed(Box<Installation>, Option<Vec<InstalledMod>>),
    Configured,
    Cleaned,
}

#[derive(Debug, Clone)]
pub enum Action {
    // ── The guide as a whole ──
    /// The app started: `flow` opens the guide for a first run.
    Started,
    /// `flow`: open the guide from its first page.
    Open,
    /// The settings' "replay the guide" button, through `flow`.
    Replay,
    /// "Get started": the guide ends.
    Finish,
    /// A button of the guide: next, back, a choice, "later".
    Go(Event),
    /// The manual guide's "continue" button during the install step.
    ContinueInstallation,
    /// The window gained or lost focus.
    Activated(bool),
    /// `flow`: the game changed.
    GameChanged(Box<Game>),
    /// `flow`: what holds the window changed.
    Gate(Gate),
    /// `flow`: the manual guide of the launch option was opened.
    ManualSeen,

    // ── Menus ──
    ToggleLanguage,
    CloseLanguage,
    ToggleInfo,
    CloseInfo,

    // ── The Steam beta guide ──
    SelectAlpha(usize),
    /// Copy the access code.
    CopyCode,
    /// A click outside the copy button.
    ResetCopied,
    /// The refresh button: read the game status again.
    CheckGame,
    /// The poll timer. Carries the watch it belongs to.
    AlphaTick(u32),

    // ── The recommended mods ──
    /// Install these mods. `all`: the "install all" button, which skips the ones that are there.
    Install {
        keys: Vec<Recommendation>,
        all: bool,
    },
    /// The cancel button of the running install.
    Cancel,
    /// The answer to a step of the install. Carries the run it belongs to.
    Replied {
        run: u32,
        result: Result<Reply, String>,
    },
    CloseError,
    ToggleErrorDetails,

    // ── The key editor ──
    /// Read the saved keys of this step again.
    LoadKeys,
    Loaded {
        seq: u32,
        result: Result<Data, String>,
    },
    ChooseStyle(KeyViewerStyle),
    SelectKey(usize),
    HoverKey {
        slot: usize,
        inside: bool,
    },
    /// A click away from the keys.
    BlurKeys,
    ToggleRecording,
    StopRecording,
    SaveKeys,
    /// The answer to saving the JRP keys.
    JrpSaved(Result<(), String>),
    /// The answer to saving the ElementNote keys.
    NoteSaved(Result<(), String>),
    ShortcutSaved(Result<Option<UmmShortcut>, String>),
    /// Give ElementNote its first keys, then go on.
    Seed,
    Seeded(Result<(), String>),
    /// A key press. `claimed` tells whether the guide took it.
    Key(KeyPress),
    /// A modifier key went down while a slot waits for a key.
    Modifier(&'static str),

    // ── The tours ──
    SelectTopic(usize),
    SetSplit(u8),
    BlurSplit,
    Slide(Navigation),
    Difficulty {
        control: Control,
        focus: Focus,
    },
    OpenLink(Link),
}
names!(
    "Onboarding",
    Action,
    Started,
    Open,
    Replay,
    Finish,
    Go,
    ContinueInstallation,
    Activated,
    GameChanged,
    Gate,
    ManualSeen,
    ToggleLanguage,
    CloseLanguage,
    ToggleInfo,
    CloseInfo,
    SelectAlpha,
    CopyCode,
    ResetCopied,
    CheckGame,
    AlphaTick,
    Install,
    Cancel,
    Replied,
    CloseError,
    ToggleErrorDetails,
    LoadKeys,
    Loaded,
    ChooseStyle,
    SelectKey,
    HoverKey,
    BlurKeys,
    ToggleRecording,
    StopRecording,
    SaveKeys,
    JrpSaved,
    NoteSaved,
    ShortcutSaved,
    Seed,
    Seeded,
    Key,
    Modifier,
    SelectTopic,
    SetSplit,
    BlurSplit,
    Slide,
    Difficulty,
    OpenLink
);
