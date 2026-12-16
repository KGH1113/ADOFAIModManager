use crate::trace::names;

#[derive(Debug, Clone)]
pub enum Action {
    OpenSettings,
    CloseSettings,
}
names!("Ui", Action, OpenSettings, CloseSettings);
