//! What the mods and the onboarding code still import from here: the game snapshot types
//! (`Installation`, `Failure`), the fixed polling interval and the `Manager` that runs a mod
//! command on a copy of the snapshot.
//!
//! wave D: delete this module together with `mods` and `onboarding` leaving it. The game feature
//! (`crate::game`) owns everything else that used to live here.
mod manager;

pub use crate::engine::{
    AppMod, AppModsMove, InjectionMethod, InstalledMod, Launch, LaunchState, SteamAccount,
};
pub use crate::game::{
    failure::{self, Code, Failure},
    installation::{
        Installation, LaunchResult, Outcome, describe_update, keeps_own_options, manual_reason_key,
    },
    launch, overview,
    state::ALPHA_POLL_MS,
    umm::{self, Job as Action, WriteOption},
};
pub use manager::{Command, Manager, Operation};
