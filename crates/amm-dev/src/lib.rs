//! Developer tools. The preview scenes that the capture script and `--bin preview` show live
//! here, not in the app: the app only knows how to start from a given state and to run offline.
//! See docs/architecture.md section 10.
pub mod offline;
pub mod scenes;

pub use scenes::{Profile, Vars, resolve};
