//! 모드 버전, 로컬 설치 정보 및 TUF 항목 연결.
use crate::{catalog::CatalogMod, engine::InstalledMod, onboarding::Recommendation};
use regex::Regex;
use std::{cmp::Ordering, collections::HashMap, sync::LazyLock};
use url::Url;
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^v?([0-9]+(?:\.[0-9]+)*)(?:[-\s]?(alpha|beta|rc)[.\s]?([0-9]*))?(?:\+[a-z0-9_.-]+)?$",
    )
    .unwrap()
});
fn parse_version(s: &str) -> Option<(Vec<f64>, u8, f64)> {
    let parts = VERSION.captures(s.trim())?;
    let numbers = parts[1]
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let stage = match parts
        .get(2)
        .map(|m| m.as_str().to_ascii_lowercase())
        .as_deref()
    {
        Some("alpha") => 0,
        Some("beta") => 1,
        Some("rc") => 2,
        _ => 3,
    };
    let revision = parts
        .get(3)
        .and_then(|n| n.as_str().parse().ok())
        .unwrap_or_default();
    Some((numbers, stage, revision))
}
/// 비교할 수 없는 게시자 버전은 None. 릴리스는 같은 버전의 rc보다 높다.
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let (a, s, r) = parse_version(a)?;
    let (b, t, q) = parse_version(b)?;
    for i in 0..a.len().max(b.len()) {
        let order = a.get(i).unwrap_or(&0.).total_cmp(b.get(i).unwrap_or(&0.));
        if order != Ordering::Equal {
            return Some(order);
        }
    }
    Some(s.cmp(&t).then(r.total_cmp(&q)))
}
pub fn same_version(a: &str, b: &str) -> bool {
    !a.trim().is_empty()
        && !b.trim().is_empty()
        && (compare_versions(a, b) == Some(Ordering::Equal)
            || a.trim().to_lowercase() == b.trim().to_lowercase())
}
fn identity(s: &str) -> String {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]").unwrap());
    OTHER.replace_all(&s.to_lowercase(), "").into_owned()
}
fn project(s: Option<&str>) -> Option<String> {
    let u = Url::parse(s?).ok()?;
    let path = u.path().trim_end_matches('/');
    if !matches!(u.scheme(), "http" | "https") || path.is_empty() {
        return None;
    }
    let host = u.host_str()?;
    if host == "github.com" {
        let mut parts = path.split('/').filter(|s| !s.is_empty());
        let user = parts.next()?;
        let repo = parts.next()?.to_lowercase();
        return Some(
            format!(
                "github.com/{user}/{}",
                repo.strip_suffix(".git").unwrap_or(&repo)
            )
            .to_lowercase(),
        );
    }
    Some(format!("{host}{path}"))
}
pub fn find_catalog_mod<'a>(m: &InstalledMod, items: &'a [CatalogMod]) -> Option<&'a CatalogMod> {
    let id = identity(&m.id);
    if let Some(alias) = Recommendation::ALL
        .into_iter()
        .map(|k| k.info())
        .find(|a| identity(a.installed_id) == id)
    {
        return items.iter().find(|e| e.id == alias.slug);
    }
    if let Some(home) = project(m.home_page.as_deref()) {
        let mut matching = items
            .iter()
            .filter(|e| project(e.project_url.as_deref()).as_ref() == Some(&home));
        if let Some(item) = matching.next()
            && matching.next().is_none()
        {
            return Some(item);
        }
    }
    for name in [id, identity(&m.name)] {
        if name.is_empty() {
            continue;
        }
        let mut matching = items
            .iter()
            .filter(|e| identity(&e.id) == name || identity(&e.name) == name);
        if let Some(item) = matching.next() {
            return matching.next().is_none().then_some(item);
        }
    }
    None
}
pub fn installed_catalog_mods<'a>(
    mods: &'a [InstalledMod],
    items: &'a [CatalogMod],
) -> HashMap<&'a str, &'a InstalledMod> {
    mods.iter()
        .filter(|m| m.installed)
        .filter_map(|m| Some((find_catalog_mod(m, items)?.id.as_str(), m)))
        .collect()
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Update<'a> {
    Unlisted,
    Unknown(&'a CatalogMod),
    Available(&'a CatalogMod),
    Current(&'a CatalogMod),
}
pub fn check_update<'a>(m: &InstalledMod, items: &'a [CatalogMod]) -> Update<'a> {
    let Some(e) = find_catalog_mod(m, items) else {
        return Update::Unlisted;
    };
    match compare_versions(&e.version, &m.version) {
        None => Update::Unknown(e),
        Some(Ordering::Greater) => Update::Available(e),
        _ => Update::Current(e),
    }
}
pub struct Updates<'a> {
    pub results: Option<HashMap<&'a str, Update<'a>>>,
    pub available: usize,
}
/// 수동 확인 전 또는 조회 오류 시 결과를 표시하지 않는다.
pub fn updates<'a>(
    mods: &'a [InstalledMod],
    items: Option<&'a [CatalogMod]>,
    failed: bool,
) -> Updates<'a> {
    let results = items.filter(|_| !failed).map(|items| {
        mods.iter()
            .map(|m| (m.path.as_str(), check_update(m, items)))
            .collect::<HashMap<_, _>>()
    });
    let available = results.as_ref().map_or(0, |r| {
        r.values()
            .filter(|v| matches!(v, Update::Available(_)))
            .count()
    });
    Updates { results, available }
}
pub mod app_mods;
pub mod imports;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresetKind {
    Tweaks,
    KeyViewer,
}
pub type PresetValues = [bool; 3];
pub use crate::engine::Inspection;
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    #[default]
    Game,
    Umm,
}
pub struct GameLog {
    pub exists: bool,
    pub text: String,
    pub path: Option<String>,
}
impl LogSource {
    pub fn query(self, path: Option<&str>) -> Option<(serde_json::Value, crate::QueryPolicy)> {
        let action = match self {
            Self::Game => "gamelog",
            Self::Umm => "logtail",
        };
        Some((
            serde_json::json!({"action":action,"gamePath":path.filter(|s|!s.is_empty())?}),
            crate::QueryPolicy {
                stale_ms: 0,
                retries: 1,
            },
        ))
    }
}
impl From<crate::engine::EngineResponse> for GameLog {
    fn from(r: crate::engine::EngineResponse) -> Self {
        Self {
            exists: r.log_exists.unwrap_or_default(),
            text: r.log_text.unwrap_or_default(),
            path: r.log_path,
        }
    }
}
