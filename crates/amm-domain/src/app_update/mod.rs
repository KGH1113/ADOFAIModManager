//! The app's own updates: when to check, download, ask and install. The updater entity in
//! `amm-effects` does the work and reports back. Everything it decides is here.
pub mod action;
pub mod effect;
pub mod fixture;
pub mod state;
pub mod types;
pub mod update;

pub use action::Action;
pub use effect::Effect;
pub use state::{Busy, Phase, State};
pub use types::{ErrorKind, UpdateError, UpdateStatus, Version};
pub use update::update;
