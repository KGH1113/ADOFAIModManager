//! 추천 모드 설치의 순차 실행기. 각 요청을 완료한 뒤 응답으로 다음 요청을 결정한다.
use super::{Recommendation as Key, Setup};
use crate::{
    catalog::CatalogMod,
    engine::{Inspection, InstalledMod},
    game::Installation,
    mods::compare_versions,
    operations::Operations,
};
use std::{
    cmp::Ordering,
    collections::{HashSet, VecDeque},
};

/// What an install run works on: a copy of the game's snapshot, which the run reloads between
/// mods, and the shared lock it holds until it ends.
#[derive(Default, Debug, Clone)]
pub struct Work {
    pub game: Option<Installation>,
    pub operations: Operations,
    /// The mods in the game changed, so its status has to be read again.
    pub reload: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Load(String),
    Catalog,
    Download {
        url: String,
        request_id: String,
    },
    Inspect {
        path: String,
        token: String,
    },
    Install {
        path: String,
        token: String,
    },
    Enable {
        path: String,
        id: String,
    },
    Configure {
        path: String,
        setup: Setup,
    },
    /// 모든 폐기를 시도하고 설치 캐시를 무효화한 뒤 cleaned를 호출한다.
    Cleanup(Vec<String>),
    Finished(bool),
}
#[derive(Debug, Default, Clone)]
struct Session {
    installed: HashSet<(String, Key)>,
    configured: HashSet<(String, Key)>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Active {
    pub key: Key,
    pub name: &'static str,
}
#[derive(Debug, Default, Clone, PartialEq, Eq)]
enum Stage {
    #[default]
    Idle,
    Load,
    Catalog,
    Download(Key),
    Inspect(Key),
    Install(Key),
    Enable,
    Configure,
    Cleanup(Option<String>),
}
#[derive(Debug, Default, Clone)]
pub struct Flow {
    session: Session,
    pub active: Option<Active>,
    pub failed: Option<Key>,
    pub batch: bool,
    path: String,
    queue: VecDeque<Key>,
    plan: VecDeque<Key>,
    downloads: VecDeque<(Key, String)>,
    archives: Vec<(Key, String)>,
    stage: Stage,
    cancelled: bool,
    request_id: Option<String>,
    game: Option<Installation>,
}
fn installed(g: &Installation, k: Key) -> Option<&InstalledMod> {
    g.mods
        .iter()
        .find(|m| m.installed && m.id.to_lowercase() == k.info().installed_id.to_lowercase())
}
#[derive(Debug, Clone, Copy)]
pub struct Buttons {
    pub install_key: &'static str,
    pub install_disabled: bool,
    pub navigation_key: &'static str,
    pub navigation_disabled: bool,
}
impl Flow {
    pub fn complete(&self, game: &Installation, keys: &[Key]) -> bool {
        keys.iter()
            .all(|&k| self.failed != Some(k) && installed(game, k).is_some())
    }
    pub fn buttons(&self, g: &Installation, k: Key, locked: bool) -> Buttons {
        let present = installed(g, k).is_some();
        let retry = self.failed == Some(k);
        Buttons {
            install_key: if retry {
                "onboarding.retry"
            } else if present {
                "onboarding.mods.installed"
            } else {
                "common.install"
            },
            install_disabled: locked || !g.installed || g.game_running || (present && !retry),
            navigation_key: if present {
                "onboarding.continue"
            } else {
                "onboarding.skip"
            },
            navigation_disabled: locked,
        }
    }
    /// 단일 설치는 길이 1인 목록과 batch=false를 사용한다. 일괄 재시도 시 실패한 항목은 건너뛰지 않는다.
    pub fn begin(&mut self, m: &mut Work, keys: &[Key], batch: bool) -> Option<Effect> {
        if self.stage != Stage::Idle || !m.operations.begin("onboarding.recommend.installing") {
            return None;
        }
        let Some(g) = m
            .game
            .as_ref()
            .filter(|g| g.game_path.as_deref().is_some_and(|p| !p.is_empty()))
        else {
            m.operations.finish(Some("choose_game".into()));
            return Some(Effect::Finished(false));
        };
        self.path = g.game_path.clone().unwrap();
        self.cancelled = false;
        self.batch = batch;
        let retry = self.failed.take();
        self.queue = keys
            .iter()
            .copied()
            .filter(|&k| !batch || Some(k) == retry || installed(g, k).is_none())
            .collect();
        Some(self.next(m))
    }
    fn next(&mut self, m: &mut Work) -> Effect {
        if let Some(key) = self.queue.pop_front() {
            self.active = Some(Active {
                key,
                name: key.info().name,
            });
            self.stage = Stage::Load;
            Effect::Load(self.path.clone())
        } else {
            self.finish(m, None)
        }
    }
    /// 반환된 요청 ID가 있으면 다운로드도 취소한다. 진행 중인 응답은 정리할 때까지 전달해야 한다.
    pub fn cancel(&mut self) -> Option<&str> {
        self.cancelled = true;
        self.request_id.as_deref()
    }
    pub fn loaded(&mut self, g: Installation) -> Effect {
        assert_eq!(self.stage, Stage::Load);
        if !g.installed || g.game_running {
            return self.fail(if g.game_running {
                "game_running"
            } else {
                "choose_game"
            });
        }
        self.game = Some(g);
        self.stage = Stage::Catalog;
        Effect::Catalog
    }
    pub fn catalog(&mut self, items: &[CatalogMod], id: impl FnOnce() -> String) -> Effect {
        assert_eq!(self.stage, Stage::Catalog);
        if self.cancelled {
            return self.fail("cancelled");
        }
        let key = self.active.unwrap().key;
        self.plan = key
            .info()
            .dependencies
            .iter()
            .copied()
            .chain([key])
            .collect();
        for &k in &self.plan {
            let existing = installed(self.game.as_ref().unwrap(), k);
            if k == key && existing.is_some() {
                continue;
            }
            let Some(remote) = items.iter().find(|r| r.id == k.info().slug) else {
                return self.fail("download_unavailable");
            };
            if existing.is_some_and(|m| {
                compare_versions(&m.version, &remote.version) != Some(Ordering::Less)
            }) {
                continue;
            }
            self.downloads.push_back((k, remote.url.clone()));
        }
        self.download(id)
    }
    fn download(&mut self, id: impl FnOnce() -> String) -> Effect {
        if self.cancelled {
            return self.fail("cancelled");
        }
        let Some((k, url)) = self.downloads.pop_front() else {
            return self.install_next();
        };
        self.active.as_mut().unwrap().name = k.info().name;
        let request_id = id();
        self.request_id = Some(request_id.clone());
        self.stage = Stage::Download(k);
        Effect::Download { url, request_id }
    }
    pub fn downloaded(&mut self, token: String) -> Effect {
        let Stage::Download(k) = self.stage else {
            panic!("unexpected download")
        };
        self.archives.push((k, token.clone()));
        if self.cancelled {
            return self.fail("cancelled");
        }
        self.stage = Stage::Inspect(k);
        Effect::Inspect {
            path: self.path.clone(),
            token,
        }
    }
    pub fn inspected(&mut self, inspection: &Inspection, id: impl FnOnce() -> String) -> Effect {
        let Stage::Inspect(k) = self.stage else {
            panic!("unexpected inspection")
        };
        if inspection.id.to_lowercase() != k.info().installed_id.to_lowercase() {
            return self.fail("onboarding.recommend.archiveMismatch");
        }
        self.download(id)
    }
    fn install_next(&mut self) -> Effect {
        self.request_id = None;
        while let Some(k) = self.plan.pop_front() {
            if self.cancelled {
                return self.fail("cancelled");
            }
            self.active.as_mut().unwrap().name = k.info().name;
            if let Some((_, token)) = self.archives.iter().find(|(key, _)| *key == k) {
                self.stage = Stage::Install(k);
                return Effect::Install {
                    path: self.path.clone(),
                    token: token.clone(),
                };
            }
            if let Some(effect) = self.enable_dependency(k) {
                return effect;
            }
        }
        if self.cancelled {
            return self.fail("cancelled");
        }
        let key = self.active.unwrap().key;
        let identity = (self.path.clone(), key);
        if self.session.installed.contains(&identity)
            && !self.session.configured.contains(&identity)
        {
            if let Some(setup) = key.setup() {
                self.stage = Stage::Configure;
                return Effect::Configure {
                    path: self.path.clone(),
                    setup,
                };
            }
            self.session.configured.insert(identity);
        }
        self.cleanup(None)
    }
    fn enable_dependency(&mut self, k: Key) -> Option<Effect> {
        if self.active?.key == k {
            return None;
        }
        let entry = installed(self.game.as_ref()?, k)?;
        if entry.enabled {
            return None;
        }
        self.stage = Stage::Enable;
        Some(Effect::Enable {
            path: self.path.clone(),
            id: entry.id.clone(),
        })
    }
    /// Install 또는 Enable 직후 엔진이 돌려준 설치 스냅샷.
    pub fn changed(&mut self, g: Installation) -> Effect {
        self.game = Some(g);
        match self.stage {
            Stage::Install(k) => {
                self.session.installed.insert((self.path.clone(), k));
                if let Some(effect) = self.enable_dependency(k) {
                    return effect;
                }
            }
            Stage::Enable => {}
            _ => panic!("unexpected mod change"),
        }
        self.install_next()
    }
    pub fn configured(&mut self) -> Effect {
        assert_eq!(self.stage, Stage::Configure);
        self.session
            .configured
            .insert((self.path.clone(), self.active.unwrap().key));
        self.cleanup(None)
    }
    pub fn fail(&mut self, message: impl Into<String>) -> Effect {
        self.cleanup(Some(message.into()))
    }
    fn cleanup(&mut self, error: Option<String>) -> Effect {
        self.stage = Stage::Cleanup(error);
        self.request_id = None;
        self.plan.clear();
        self.downloads.clear();
        Effect::Cleanup(self.archives.drain(..).map(|(_, token)| token).collect())
    }
    pub fn cleaned(&mut self, m: &mut Work) -> Effect {
        let Stage::Cleanup(error) = std::mem::take(&mut self.stage) else {
            panic!("unexpected cleanup")
        };
        m.reload = true;
        if error.is_some() {
            return self.finish(m, error);
        }
        if self.cancelled && !self.queue.is_empty() {
            return self.finish(m, Some("cancelled".into()));
        }
        self.next(m)
    }
    fn finish(&mut self, m: &mut Work, error: Option<String>) -> Effect {
        if error.is_some() {
            self.failed = self.active.map(|a| a.key)
        }
        let success = error.is_none();
        self.stage = Stage::Idle;
        self.active = None;
        self.batch = false;
        self.game = None;
        self.queue.clear();
        self.request_id = None;
        m.reload = true;
        m.operations.finish(error);
        Effect::Finished(success)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementAction {
    Unsupported,
    Continue,
    Retry,
    Install,
}
impl ElementAction {
    pub fn key(self) -> &'static str {
        match self {
            Self::Unsupported => "onboarding.element.unsupported",
            Self::Continue => "onboarding.continue",
            Self::Retry => "onboarding.retry",
            Self::Install => "onboarding.element.installAndContinue",
        }
    }
}
impl Flow {
    /// 설치가 필요한 Linux에서는 Element를 제공하지 않는다. 기존 설치는 그대로 진행한다.
    pub fn element_action(
        &self,
        game: &Installation,
        platform: crate::Platform,
        locked: bool,
    ) -> (ElementAction, bool) {
        use ElementAction::*;
        let retry = self.failed == Some(Key::Element);
        let ready = installed(game, Key::Element).is_some() && !retry;
        let action = if ready {
            Continue
        } else if platform == crate::Platform::Linux {
            Unsupported
        } else if retry {
            Retry
        } else {
            Install
        };
        (
            action,
            !locked && action != Unsupported && (ready || (game.installed && !game.game_running)),
        )
    }
}
