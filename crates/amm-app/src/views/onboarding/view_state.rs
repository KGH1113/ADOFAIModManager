use super::{alpha, keys, media, motion, tuf};
use amm_domain::onboarding::state::State;
use gpui::ScrollHandle;
use std::time::Instant;

/// What only the window needs for the guide: animation clocks, hover, scroll handles. Nothing
/// here is decided by rules or saved.
#[derive(Default)]
pub struct ViewState {
    #[cfg(windows)]
    pub(super) was_visible: bool,
    /// The system asks for less motion.
    pub(super) reduced: bool,
    pub(super) hover: [motion::Hover; 2],
    pub(super) clips: media::Clips,
    pub(super) keys: keys::Motion,
    pub(super) alpha: alpha::Motion,
    pub(super) tuf: tuf::Motion,
    /// The scroll of the "more mods" list.
    pub(super) more: ScrollHandle,
    /// The step the clock below belongs to: `State::moves` when the fade started.
    pub(super) seen: u32,
    /// When the guide last moved to another step.
    pub(super) moved_at: Option<Instant>,
    /// The motion state of the step that was left, which fades out with it.
    pub(super) departing: Option<Box<(alpha::Motion, tuf::Motion)>>,
    /// While the old step is drawn, this is what it showed instead of `AppState::onboarding`.
    pub(super) shown: Option<State>,
    /// A tool may make the window pretend to run on this platform.
    pub(super) platform: Option<amm_domain::Platform>,
}

impl ViewState {
    pub(crate) fn seed(&mut self, platform: Option<amm_domain::Platform>, keys_pulse: bool) {
        self.platform = platform;
        if keys_pulse {
            self.keys.pulse = Some(Instant::now());
        }
    }
}
