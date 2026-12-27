//! 앱 전체의 상태, Action, Effect와 최상위 `update`.
use crate::{
    app_update, catalog, env::Env, flow, game, logs, mods, onboarding, presets, settings, ui,
};

#[derive(Debug, Default, Clone)]
pub struct AppState {
    pub ui: ui::state::State,
    pub settings: settings::state::State,
    pub game: game::State,
    pub mods: mods::state::State,
    pub catalog: catalog::state::State,
    pub logs: logs::State,
    pub presets: presets::State,
    pub onboarding: onboarding::state::State,
    pub app_update: app_update::state::State,
}

impl AppState {
    /// What holds the whole window now: a job of the game, the welcome guide's work, or a preview
    /// scene's pretend hold. Another feature's own operation is read from that feature.
    pub fn busy(&self) -> Option<&'static str> {
        self.game
            .hold()
            .or_else(|| self.onboarding.hold())
            .or(self.ui.busy)
    }
    /// The window holds, or a mod command runs or waits for a confirmation.
    pub fn locked(&self) -> bool {
        self.busy().is_some() || self.mods.locked()
    }
    /// A dialog is open somewhere, so page shortcuts and the ZIP queue wait.
    pub fn modal(&self) -> bool {
        self.app_update.migration_open
            || self.mods.modal()
            || self.ui.settings_open
            || self.game.modal()
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    Ui(ui::action::Action),
    Settings(settings::action::Action),
    Game(game::Action),
    Mods(mods::action::Action),
    Catalog(catalog::action::Action),
    Logs(logs::Action),
    Presets(presets::Action),
    Onboarding(onboarding::action::Action),
    AppUpdate(app_update::action::Action),
}

/// 바깥에 시킬 일. 기능별 Effect를 감싼 변형과 기능에 속하지 않는 공통 Effect로 이뤄진다.
#[derive(Debug, Clone)]
pub enum Effect {
    Ui(ui::effect::Effect),
    Settings(settings::effect::Effect),
    Game(game::Effect),
    Mods(mods::effect::Effect),
    Catalog(catalog::effect::Effect),
    Logs(logs::Effect),
    Presets(presets::Effect),
    Onboarding(onboarding::effect::Effect),
    AppUpdate(app_update::effect::Effect),
    /// 시간이 지난 뒤 Action을 보낸다. 스토어가 타이머로 처리한다.
    After {
        delay_ms: u64,
        then: Box<Action>,
    },
    OpenUrl(String),
    Quit,
}

impl Action {
    /// `"Logs::Load"` 같은 이름. 추적 출력에 쓴다.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ui(a) => a.name(),
            Self::Settings(a) => a.name(),
            Self::Game(a) => a.name(),
            Self::Mods(a) => a.name(),
            Self::Catalog(a) => a.name(),
            Self::Logs(a) => a.name(),
            Self::Presets(a) => a.name(),
            Self::Onboarding(a) => a.name(),
            Self::AppUpdate(a) => a.name(),
        }
    }
}
impl Effect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ui(e) => e.name(),
            Self::Settings(e) => e.name(),
            Self::Game(e) => e.name(),
            Self::Mods(e) => e.name(),
            Self::Catalog(e) => e.name(),
            Self::Logs(e) => e.name(),
            Self::Presets(e) => e.name(),
            Self::Onboarding(e) => e.name(),
            Self::AppUpdate(e) => e.name(),
            Self::After { .. } => "After",
            Self::OpenUrl(_) => "OpenUrl",
            Self::Quit => "Quit",
        }
    }
}
/// 상태를 바꾸는 유일한 곳. 기능의 `update`를 부른 뒤 `flow::after`로 기능 사이의 연결을 처리한다.
pub fn update(state: &mut AppState, action: Action, env: &Env) -> Vec<Effect> {
    let seen = action.clone();
    let mut effects: Vec<Effect> = match action {
        Action::Ui(a) => lift(ui::update::update(&mut state.ui, a, env), Effect::Ui),
        Action::Settings(a) => lift(
            settings::update::update(&mut state.settings, a, env),
            Effect::Settings,
        ),
        Action::Game(a) => lift(game::update(&mut state.game, a, env), Effect::Game),
        Action::Mods(a) => lift(mods::update::update(&mut state.mods, a, env), Effect::Mods),
        Action::Catalog(a) => lift(
            catalog::update::update(&mut state.catalog, a, env),
            Effect::Catalog,
        ),
        Action::Logs(a) => lift(logs::update(&mut state.logs, a, env), Effect::Logs),
        Action::Presets(a) => lift(presets::update(&mut state.presets, a), Effect::Presets),
        Action::Onboarding(a) => lift(
            onboarding::update::update(&mut state.onboarding, a, env),
            Effect::Onboarding,
        ),
        Action::AppUpdate(a) => lift(
            app_update::update::update(&mut state.app_update, a, env),
            Effect::AppUpdate,
        ),
    };
    effects.extend(flow::after(state, &seen, env));
    effects
}

fn lift<E>(effects: Vec<E>, wrap: fn(E) -> Effect) -> Vec<Effect> {
    effects.into_iter().map(wrap).collect()
}
