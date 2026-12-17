use super::{
    Step,
    keys::{KeyViewerStyle, UmmShortcut},
    recommendations::Effect as Install,
};
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// The next step of the recommended-mods install. The answer carries `run`.
    Install { run: u32, step: Install },
    /// Stop the download that has this request id.
    CancelDownload(String),
    /// Read the saved keys of this step: from the engine, or from ElementNote's file.
    LoadKeys {
        step: Step,
        game_path: Option<String>,
        seq: u32,
    },
    /// Write the JRP key bindings with the engine.
    SaveJrp {
        game_path: String,
        style: KeyViewerStyle,
        keys: Vec<u32>,
    },
    /// Write one tab of ElementNote's keys.
    SaveNote {
        tab: &'static str,
        keys: Vec<String>,
    },
    /// Write ElementNote's first keys, if it has none.
    SeedNote,
    /// Write the shortcut that opens UMM with the engine.
    SaveShortcut {
        game_path: String,
        shortcut: UmmShortcut,
    },
    /// Put the text on the clipboard. The store does this one: only GPUI can.
    Copy(String),
    /// Open a link. The store does this one too, and tells the person if it fails.
    OpenUrl(String),
    /// Show the pages again, on the Mods page if UMM is installed. The store does this one.
    Navigate { installed: bool },
}
names!(
    "Onboarding",
    Effect,
    Install,
    CancelDownload,
    LoadKeys,
    SaveJrp,
    SaveNote,
    SeedNote,
    SaveShortcut,
    Copy,
    OpenUrl,
    Navigate
);
