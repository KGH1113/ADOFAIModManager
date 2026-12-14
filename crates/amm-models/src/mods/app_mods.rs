//! macOS 앱 번들 내부 모드 이동. 일부만 이동된 실패 뒤에는 전체 상태를 다시 읽는다.
use crate::{
    Page,
    installation::{AppModsMove, Code, Failure, Installation, Manager},
};
use serde_json::{Value, json};
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Moving,
    Done,
    Failed,
}
#[derive(Debug, Default)]
pub struct AppMods {
    pub phase: Phase,
    pub confirm_open: bool,
    pub failure: Option<Failure>,
    pub details_open: bool,
    pub dismissed: bool,
    pub result: Option<AppModsMove>,
}
pub fn short_path(path: &str) -> String {
    let parts: Vec<_> = path.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    if parts.len() > 2 {
        format!("…/{}", parts[parts.len() - 2..].join("/"))
    } else {
        path.into()
    }
}
impl AppMods {
    pub fn toast(&self, m: &Manager, page: Page, welcome: bool) -> bool {
        let Some(g) = &m.game else { return false };
        let blocked = m.update.toast(g, page, welcome).is_some() || m.launch.failed;
        !welcome
            && !blocked
            && (self.phase != Phase::Idle
                || (!self.dismissed && page != Page::Mods && !g.app_mods.is_empty()))
    }
    pub fn list_key(&self, g: &Installation) -> Option<&'static str> {
        (!g.app_mods.is_empty()).then_some(if g.mods.is_empty() {
            "appMods.empty.title"
        } else {
            "appMods.subtitle"
        })
    }
    pub fn begin(&mut self, m: &mut Manager) -> Option<Value> {
        let path = m.path().filter(|p| !p.is_empty())?.to_owned();
        if self.phase == Phase::Moving || !m.operations.begin("appMods.moving") {
            return None;
        }
        self.confirm_open = false;
        self.phase = Phase::Moving;
        self.failure = None;
        self.details_open = false;
        self.result = None;
        Some(json!({"action":"moveappmods","gamePath":path}))
    }
    pub fn retry(&mut self, m: &mut Manager) -> Option<Value> {
        self.details_open = false;
        self.begin(m)
    }
    pub fn moved(&mut self, m: &mut Manager, g: Installation) {
        if self.phase != Phase::Moving {
            return;
        }
        self.phase = Phase::Done;
        self.result = Some(
            g.app_mods_move
                .clone()
                .unwrap_or(AppModsMove { moved: 0, kept: 0 }),
        );
        m.changes.cancel_status = true;
        m.mutation_result(g, false);
    }
    pub fn failed(&mut self, m: &mut Manager, f: Failure) {
        if self.phase != Phase::Moving {
            return;
        }
        if f.code == Code::GameRunning {
            m.set_running(true);
            self.phase = Phase::Idle
        } else {
            self.phase = Phase::Failed;
            self.failure = Some(f);
            m.changes.reload_status = true
        }
        m.operations.finish(None);
    }
    pub fn done_keys(&self) -> Option<(&'static str, &'static str)> {
        let r = self.result.as_ref()?;
        Some(if r.moved == 0 && r.kept > 0 {
            ("appMods.doneOnlyKept", "appMods.doneOnlyKeptHint")
        } else if r.kept > 0 {
            ("appMods.done", "appMods.doneKept")
        } else {
            ("appMods.done", "appMods.doneHint")
        })
    }
    pub fn dismiss(&mut self) {
        self.phase = Phase::Idle;
        self.failure = None;
        self.details_open = false;
        self.dismissed = true;
    }
    pub fn finish(&mut self) {
        self.phase = Phase::Idle;
        self.result = None;
    }
}
