//! Values that the screens need but that do not depend on the window system.
#[derive(Debug, Default, Clone)]
pub struct State {
    /// The settings dialog is open.
    pub settings_open: bool,
}
