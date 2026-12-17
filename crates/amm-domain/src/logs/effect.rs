use super::LogSource;
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Read the log with the engine. Try again `retries` times, a second apart, if it fails.
    Load {
        source: LogSource,
        game_path: String,
        retries: u8,
    },
    /// Put the text on the clipboard. The store does this one: only GPUI can.
    Copy(String),
    /// Show a file in the file manager. The store does this one too.
    Reveal(String),
}
names!("Logs", Effect, Load, Copy, Reveal);
