use super::Settings;
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Write `settings.json`. `seq` orders writes: an older one that arrives late is skipped.
    Save { settings: Settings, seq: u64 },
    /// Tell the user the settings could not be saved. The store shows it.
    SaveFailed,
    /// Open the welcome guide again. The store does this one: the guide is still the old page.
    Replay,
}
names!("Settings", Effect, Save, SaveFailed, Replay);
