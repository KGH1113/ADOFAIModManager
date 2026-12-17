use super::Settings;
use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Effect {
    /// Write `settings.json`. `seq` orders writes: an older one that arrives late is skipped.
    Save { settings: Settings, seq: u64 },
    /// Tell the user the settings could not be saved. The store shows it.
    SaveFailed,
}
names!("Settings", Effect, Save, SaveFailed);
