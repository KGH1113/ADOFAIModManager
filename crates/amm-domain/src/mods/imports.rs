//! ZIP 대기열과 TUF 토큰 소유권. 확인 시 검사한 게임 경로와 파일을 그대로 쓴다.
use super::{compare_versions, effect::Effect, state::Game};
use crate::{
    catalog::CatalogMod,
    engine::{Inspection, InstalledMod},
    operations::Operations,
};
use std::{cmp::Ordering, collections::VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Archive {
    Path(String),
    Token(String),
}
impl Archive {
    fn token(&self) -> Option<String> {
        match self {
            Self::Token(t) if !t.is_empty() => Some(t.clone()),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub source: Archive,
    pub inspection: Inspection,
    pub game_path: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    pub event_id: String,
    pub game_path: String,
    pub mod_id: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub id: String,
    pub request_id: String,
}
#[derive(Default, Clone, Debug)]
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
#[derive(Debug, Default, Clone)]
pub struct Imports {
    pub pending: Option<Pending>,
    pub download: Option<Download>,
    pub completed: Option<Completion>,
    queue: VecDeque<String>,
    stage: Stage,
    updating: Option<(String, String)>,
    /// An import just finished. The page reads it once with `take_done`.
    done: bool,
}
fn game_path(game: &Game) -> Option<String> {
    game.path.clone().filter(|p| !p.is_empty())
}
impl Imports {
    /// Add files at the end, skipping the ones that already wait.
    pub fn enqueue(&mut self, paths: impl IntoIterator<Item = String>) {
        for path in paths {
            if !self.queue.contains(&path) {
                self.queue.push_back(path)
            }
        }
    }
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    pub fn locked(&self, ops: &Operations) -> bool {
        ops.locked(self.pending.is_some())
    }
    /// True once after an import finished.
    pub fn take_done(&mut self) -> bool {
        std::mem::take(&mut self.done)
    }
    pub fn next_file(&mut self, ops: &mut Operations, game: &Game) -> Option<Effect> {
        if self.queue.is_empty() || self.locked(ops) {
            return None;
        }
        let Some(path) = game_path(game) else {
            return Some(Effect::NavigateInstall);
        };
        ops.begin("onboarding.mods.inspecting");
        let file = self.queue.pop_front()?;
        Some(self.inspect(path, Archive::Path(file)))
    }
    pub fn choose(&mut self, ops: &mut Operations, game: &Game) -> Option<Effect> {
        if self.pending.is_some() || !ops.begin("모드 추가") {
            return None;
        }
        let Some(path) = game_path(game) else {
            ops.finish(Some("choose_game".into()));
            return None;
        };
        self.stage = Stage::Choosing(path);
        Some(Effect::ChooseArchive)
    }
    pub fn chosen(&mut self, ops: &mut Operations, file: Option<String>) -> Option<Effect> {
        let Stage::Choosing(path) = &self.stage else {
            return None;
        };
        if let Some(file) = file.filter(|f| !f.is_empty()) {
            return Some(self.inspect(path.clone(), Archive::Path(file)));
        }
        self.end(ops, None);
        None
    }
    pub fn from_catalog(
        &mut self,
        ops: &mut Operations,
        game: &Game,
        item: &CatalogMod,
        updating: Option<&InstalledMod>,
        request_id: String,
    ) -> Option<Effect> {
        if self.pending.is_some() || !ops.begin("onboarding.mods.loading") {
            return None;
        }
        if item.url.is_empty() {
            ops.finish(Some("download_unavailable".into()));
            return None;
        }
        let Some(path) = game_path(game) else {
            ops.finish(Some("choose_game".into()));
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
    fn inspect(&mut self, game_path: String, source: Archive) -> Effect {
        self.stage = Stage::Inspecting(game_path.clone(), source.clone());
        Effect::Inspect { game_path, source }
    }
    pub fn inspected(
        &mut self,
        ops: &mut Operations,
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
            return self.failed(ops, "mods.update.archiveMismatch".into());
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
        self.end(ops, None);
        None
    }
    pub fn failed(&mut self, ops: &mut Operations, error: String) -> Option<Effect> {
        if let Stage::Inspecting(_, src) = &self.stage
            && let Some(token) = src.token()
        {
            self.stage = Stage::DiscardFailed(Some(error));
            return Some(Effect::Discard(token));
        }
        if matches!(self.stage, Stage::DiscardCancelled) {
            self.stage = Stage::Idle;
            ops.error = Some(error)
        } else if !matches!(self.stage, Stage::Idle) {
            self.end(ops, Some(error))
        }
        None
    }
    pub fn cancel(&mut self, ops: &Operations) -> Option<Effect> {
        if ops.busy() {
            return None;
        }
        if let Some(token) = self.pending.as_ref()?.source.token() {
            self.stage = Stage::DiscardCancelled;
            return Some(Effect::Discard(token));
        }
        self.pending = None;
        None
    }
    pub fn confirm(&mut self, ops: &mut Operations) -> Option<Effect> {
        let pending = self.pending.as_ref()?;
        if !matches!(self.stage, Stage::Idle) || !ops.begin("common.install") {
            return None;
        }
        self.stage = Stage::Installing;
        Some(Effect::Install {
            game_path: pending.game_path.clone(),
            source: pending.source.clone(),
        })
    }
    pub fn installed(&mut self, ops: &mut Operations, event_id: String) -> Option<Effect> {
        if !matches!(self.stage, Stage::Installing) {
            return None;
        }
        if let Some(token) = self.pending.as_ref()?.source.token() {
            self.stage = Stage::DiscardInstalled(event_id);
            return Some(Effect::Discard(token));
        }
        self.complete(ops, event_id);
        None
    }
    /// Discard가 끝나야 대기열의 다음 파일을 검사할 수 있다.
    pub fn discarded(&mut self, ops: &mut Operations) {
        match &self.stage {
            Stage::DiscardFailed(error) => self.end(ops, error.clone()),
            Stage::DiscardCancelled => {
                self.pending = None;
                self.stage = Stage::Idle
            }
            Stage::DiscardInstalled(id) => self.complete(ops, id.clone()),
            _ => {}
        }
    }
    fn complete(&mut self, ops: &mut Operations, event_id: String) {
        if let Some(p) = self.pending.take() {
            self.done = true;
            self.completed = Some(Completion {
                event_id,
                game_path: p.game_path,
                mod_id: p.inspection.id,
            });
            ops.notice = Some("operation.complete");
        }
        self.end(ops, None)
    }
    fn end(&mut self, ops: &mut Operations, error: Option<String>) {
        self.stage = Stage::Idle;
        self.download = None;
        self.updating = None;
        ops.finish(error);
    }
}
