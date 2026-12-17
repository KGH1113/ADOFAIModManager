//! The window's own state: the page, the settings dialog, the toast and the size class. The window
//! sizing rules sit next to it.
pub mod action;
pub mod effect;
pub mod state;
pub mod update;
pub use action::Action;
pub use effect::Effect;
pub use state::{NOTICE_MS, Notice, Page, State};
pub use update::update;
pub mod window_sizing;
