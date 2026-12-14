pub mod catalog;
pub mod installation;
pub mod logs;
pub mod mods;
pub mod onboarding;
pub mod settings;

pub fn preview_enabled() -> bool {
    #[cfg(debug_assertions)]
    if mods::preview::scene().is_some()
        || catalog::preview::name().is_some()
        || crate::updates::preview().is_some()
    {
        return true;
    }
    installation::preview_enabled()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Installation,
    Catalog,
    Mods,
    Logs,
}
impl Page {
    pub const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Installation, "설치", "package"),
        (Self::Catalog, "모드 찾기", "search"),
        (Self::Mods, "모드", "puzzle"),
        (Self::Logs, "로그", "file"),
    ];
}
