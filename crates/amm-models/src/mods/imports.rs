//! ZIP 대기열과 TUF 토큰 소유권. 확인 시 검사한 게임 경로와 파일을 그대로 쓴다.
use crate::{
    catalog::CatalogMod,
    engine::{Inspection, InstalledMod},
    installation::Manager,
    mods::compare_versions,
};
use serde_json::{Value, json};
use std::{cmp::Ordering, collections::VecDeque};
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Archive {
    Path(String),
    Token(String),
}
impl Archive {
    pub fn request(&self, path: &str, install: bool) -> Value {
        let mut args = json!({"gamePath":path,"action":if install{"installmod"}else{"inspectmod"}});
        match self {
            Self::Path(file) => args["zipPath"] = json!(file),
            Self::Token(token) => args["downloadToken"] = json!(token),
        }
        args
    }
    fn token(&self) -> Option<String> {
        match self {
            Self::Token(t) if !t.is_empty() => Some(t.clone()),
            _ => None,
        }
    }
}
#[derive(Debug, PartialEq)]
pub struct Pending {
    pub source: Archive,
    pub inspection: Inspection,
    pub game_path: String,
}
#[derive(Debug, PartialEq)]
pub struct Completion {
    pub event_id: String,
    pub game_path: String,
    pub mod_id: String,
}
#[derive(Debug, PartialEq)]
pub struct Download {
    pub id: String,
    pub request_id: String,
}
#[derive(Debug, PartialEq)]
pub enum Effect {
    NavigateInstall,
    ChooseArchive,
    Download { url: String, request_id: String },
    Inspect(Value),
    Install(Value),
    Discard(String),
    CancelDownload(String),
}
#[derive(Default, Debug)]
enum Stage {
    #[default]
    Idle,
    Choosing(String),
    Downloading(String),
    Inspecting(String, Archive),
    Installing,
    DiscardFailed(Option<String>),
    DiscardCancelled,
    DiscardInstalled(String),
}
#[derive(Debug, Default)]
pub struct Imports {
    pub pending: Option<Pending>,
    pub download: Option<Download>,
    pub completed: Option<Completion>,
    queue: VecDeque<String>,
    stage: Stage,
    updating: Option<(String, String)>,
}
fn game_path(m: &Manager) -> Option<String> {
    m.game.as_ref()?.game_path.clone().filter(|p| !p.is_empty())
}
impl Imports {
    pub fn enqueue(&mut self, paths: impl IntoIterator<Item = String>) {
        self.queue.extend(paths)
    }
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    pub fn locked(&self, m: &Manager) -> bool {
        m.operations.locked(self.pending.is_some())
    }
    pub fn next_file(&mut self, m: &mut Manager) -> Option<Effect> {
        if self.queue.is_empty() || self.locked(m) {
            return None;
        }
        let Some(path) = game_path(m) else {
            return Some(Effect::NavigateInstall);
        };
        m.operations.begin("onboarding.mods.inspecting");
        let file = self.queue.pop_front()?;
        Some(self.inspect(path, Archive::Path(file)))
    }
    pub fn choose(&mut self, m: &mut Manager) -> Option<Effect> {
        if self.pending.is_some() || !m.operations.begin("모드 추가") {
            return None;
        }
        let Some(path) = game_path(m) else {
            m.operations.finish(Some("choose_game".into()));
            return None;
        };
        self.stage = Stage::Choosing(path);
        Some(Effect::ChooseArchive)
    }
    pub fn chosen(&mut self, m: &mut Manager, file: Option<String>) -> Option<Effect> {
        let Stage::Choosing(path) = &self.stage else {
            return None;
        };
        if let Some(file) = file.filter(|f| !f.is_empty()) {
            return Some(self.inspect(path.clone(), Archive::Path(file)));
        }
        self.end(m, None);
        None
    }
    pub fn from_catalog(
        &mut self,
        m: &mut Manager,
        item: &CatalogMod,
        updating: Option<&InstalledMod>,
        request_id: String,
    ) -> Option<Effect> {
        if self.pending.is_some() || !m.operations.begin("onboarding.mods.loading") {
            return None;
        }
        if item.url.is_empty() {
            m.operations.finish(Some("download_unavailable".into()));
            return None;
        }
        let Some(path) = game_path(m) else {
            m.operations.finish(Some("choose_game".into()));
            return None;
        };
        self.updating = updating.map(|u| (u.id.clone(), u.version.clone()));
        self.stage = Stage::Downloading(path);
        self.download = Some(Download {
            id: item.id.clone(),
            request_id: request_id.clone(),
        });
        Some(Effect::Download {
            url: item.url.clone(),
            request_id,
        })
    }
    pub fn cancel_download(&self) -> Option<Effect> {
        Some(Effect::CancelDownload(
            self.download.as_ref()?.request_id.clone(),
        ))
    }
    pub fn downloaded(&mut self, token: String) -> Option<Effect> {
        let Stage::Downloading(path) = &self.stage else {
            return None;
        };
        Some(self.inspect(path.clone(), Archive::Token(token)))
    }
    fn inspect(&mut self, path: String, source: Archive) -> Effect {
        let request = source.request(&path, false);
        self.stage = Stage::Inspecting(path, source);
        Effect::Inspect(request)
    }
    pub fn inspected(
        &mut self,
        m: &mut Manager,
        inspection: Inspection,
        mounted: bool,
    ) -> Option<Effect> {
        let Stage::Inspecting(path, source) = &self.stage else {
            return None;
        };
        if self.updating.as_ref().is_some_and(|(id, v)| {
            id.to_lowercase() != inspection.id.to_lowercase()
                || compare_versions(&inspection.version, v) != Some(Ordering::Greater)
        }) {
            return self.failed(m, "mods.update.archiveMismatch".into());
        }
        if mounted {
            self.pending = Some(Pending {
                source: source.clone(),
                game_path: path.clone(),
                inspection,
            })
        } else if let Some(token) = source.token() {
            self.stage = Stage::DiscardFailed(None);
            return Some(Effect::Discard(token));
        }
        self.end(m, None);
        None
    }
    pub fn failed(&mut self, m: &mut Manager, error: String) -> Option<Effect> {
        if let Stage::Inspecting(_, src) = &self.stage
            && let Some(token) = src.token()
        {
            self.stage = Stage::DiscardFailed(Some(error));
            return Some(Effect::Discard(token));
        }
        if matches!(self.stage, Stage::DiscardCancelled) {
            self.stage = Stage::Idle;
            m.operations.error = Some(error)
        } else if !matches!(self.stage, Stage::Idle) {
            self.end(m, Some(error))
        }
        None
    }
    pub fn cancel(&mut self, m: &Manager) -> Option<Effect> {
        if m.operations.busy() {
            return None;
        }
        if let Some(token) = self.pending.as_ref()?.source.token() {
            self.stage = Stage::DiscardCancelled;
            return Some(Effect::Discard(token));
        }
        self.pending = None;
        None
    }
    pub fn confirm(&mut self, m: &mut Manager) -> Option<Effect> {
        let pending = self.pending.as_ref()?;
        if !matches!(self.stage, Stage::Idle) || !m.operations.begin("common.install") {
            return None;
        }
        self.stage = Stage::Installing;
        Some(Effect::Install(
            pending.source.request(&pending.game_path, true),
        ))
    }
    pub fn installed(&mut self, m: &mut Manager, event_id: String) -> Option<Effect> {
        if !matches!(self.stage, Stage::Installing) {
            return None;
        }
        if let Some(token) = self.pending.as_ref()?.source.token() {
            self.stage = Stage::DiscardInstalled(event_id);
            return Some(Effect::Discard(token));
        }
        self.complete(m, event_id);
        None
    }
    /// Discard가 끝나야 대기열의 다음 파일을 검사할 수 있다.
    pub fn discarded(&mut self, m: &mut Manager) {
        match &self.stage {
            Stage::DiscardFailed(error) => self.end(m, error.clone()),
            Stage::DiscardCancelled => {
                self.pending = None;
                self.stage = Stage::Idle
            }
            Stage::DiscardInstalled(id) => self.complete(m, id.clone()),
            _ => {}
        }
    }
    fn complete(&mut self, m: &mut Manager, event_id: String) {
        if let Some(p) = self.pending.take() {
            m.changes.reload_all_installations = true;
            self.completed = Some(Completion {
                event_id,
                game_path: p.game_path,
                mod_id: p.inspection.id,
            });
            m.operations.notice = Some("operation.complete");
        }
        self.end(m, None)
    }
    fn end(&mut self, m: &mut Manager, error: Option<String>) {
        self.stage = Stage::Idle;
        self.download = None;
        self.updating = None;
        m.operations.finish(error);
    }
}
