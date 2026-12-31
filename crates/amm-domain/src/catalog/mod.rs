//! TUF 카탈로그 변환, 검색, 상세 버전 선택.
// `Action`/`State` already name older types here, so the new ones are reached through their modules.
pub mod action;
pub mod artwork;
pub mod effect;
pub mod schema;
pub mod state;
pub mod update;
use crate::{QueryPolicy, mods::same_version};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
pub use schema::Tag;
use serde_json::Value;
use std::{cmp::Ordering, collections::HashMap, fmt::Write};
use url::Url;

pub const QUERY: QueryPolicy = QueryPolicy {
    stale_ms: 300_000,
    retries: 1,
};
pub const BATCH_SIZE: usize = 18;

/// WebView의 기본 로캘과 시간대는 OS에 따라 달라진다.
/// 앱의 정렬, 소문자 변환 및 시간대 정책을 주입할 수 있다.
#[derive(Clone, Copy)]
pub struct Locale {
    pub compare: fn(&str, &str) -> Ordering,
    pub lowercase: fn(&str) -> String,
    pub timestamp_ms: fn(Option<&str>) -> i64,
}
impl Default for Locale {
    fn default() -> Self {
        Self {
            compare: name_cmp,
            lowercase: str::to_lowercase,
            timestamp_ms: timestamp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Download,
}

/// encodeURIComponent와 같은 경로 조각 이스케이프.
pub fn download_url(slug: &str, version: Option<&str>) -> String {
    let mut url = String::from("https://api.tuforums.com/v2/mods/");
    for part in std::iter::once(slug).chain(version.filter(|s| !s.is_empty())) {
        for b in part.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                url.push(b as char)
            } else {
                write!(url, "%{b:02X}").unwrap()
            }
        }
        url.push('/');
    }
    url.push_str("download");
    url
}
pub fn secure_url(value: Option<&str>) -> Option<String> {
    let u = Url::parse(value?).ok()?;
    (u.scheme() == "https" && u.username().is_empty() && u.password().is_none()).then(|| u.into())
}
fn timestamp(s: Option<&str>) -> i64 {
    let s = s.unwrap_or_default().trim();
    if let Ok(date) = DateTime::parse_from_rfc3339(s).or_else(|_| DateTime::parse_from_rfc2822(s)) {
        return date.timestamp_millis();
    }
    if let Ok(date) = s
        .parse::<NaiveDateTime>()
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f"))
    {
        return date.and_utc().timestamp_millis();
    }
    s.parse::<NaiveDate>()
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map_or(0, |d| d.and_utc().timestamp_millis())
}
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogMod {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub uploaded_at: i64,
    pub hidden: bool,
    pub action: Action,
    pub url: String,
    pub image_url: Option<String>,
    pub project_url: Option<String>,
    pub deprecated_after: Option<String>,
    pub pinned: bool,
    pub likes: f64,
    pub download_count: f64,
    pub tags: Vec<Tag>,
}
impl From<schema::Entry> for CatalogMod {
    fn from(e: schema::Entry) -> Self {
        Self::map(e, Locale::default())
    }
}
impl CatalogMod {
    fn map(e: schema::Entry, locale: Locale) -> Self {
        let mut author = e
            .assignees
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| v.name)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        if author.is_empty() {
            author = e.creator_username.unwrap_or_default()
        }
        let mut tags = e.tags.unwrap_or_default();
        for t in &mut tags {
            t.color = t.color.take().filter(|c| {
                c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
            })
        }
        Self {
            url: download_url(&e.slug, e.version.as_deref()),
            id: e.slug,
            name: e.name,
            version: e.version.unwrap_or_default(),
            description: e.description.unwrap_or_default(),
            author,
            uploaded_at: (locale.timestamp_ms)(e.source_uploaded_at.as_deref()),
            hidden: false,
            action: Action::Download,
            image_url: secure_url(e.image_url.as_deref()),
            project_url: secure_url(e.project_url.as_deref()),
            deprecated_after: e.deprecated_after,
            pinned: e.is_pinned.unwrap_or_default(),
            likes: e.likes.unwrap_or_default(),
            download_count: e.download_count.unwrap_or_default(),
            tags,
        }
    }
}
impl CatalogMod {
    pub fn can_download(
        &self,
        installed: Option<&str>,
        detected: bool,
        running: bool,
        locked: bool,
    ) -> bool {
        detected
            && !running
            && !locked
            && !self.url.is_empty()
            && !installed.is_some_and(|v| same_version(v, &self.version))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub id: String,
    pub version: String,
    pub notes: String,
    pub released_at: i64,
    pub url: String,
    pub source: String,
    pub project_url: Option<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub item: CatalogMod,
    pub latest_version: String,
    pub versions: Vec<Version>,
}
impl Detail {
    pub fn selected(&self, id: Option<&str>) -> Option<&Version> {
        self.versions
            .iter()
            .find(|v| Some(v.id.as_str()) == id)
            .or_else(|| {
                self.versions
                    .iter()
                    .find(|v| v.version == self.latest_version)
            })
            .or_else(|| self.versions.first())
    }
    pub fn download(&self, id: Option<&str>) -> Option<CatalogMod> {
        let v = self.selected(id)?;
        Some(CatalogMod {
            version: v.version.clone(),
            url: v.url.clone(),
            ..self.item.clone()
        })
    }
}
impl From<schema::Detail> for Detail {
    fn from(dto: schema::Detail) -> Self {
        Self::map(dto, Locale::default())
    }
}
impl Detail {
    fn map(dto: schema::Detail, locale: Locale) -> Self {
        let e = dto.entry;
        let mut releases = dto.versions.unwrap_or_default();
        let latest = dto
            .latest_version
            .as_ref()
            .map(|v| v.version.clone())
            .or_else(|| e.version.clone());
        if let Some(v) = dto.latest_version
            && !releases.iter().any(|r| r.version == v.version)
        {
            releases.push(v)
        }
        if releases.is_empty()
            && let Some(version) = e.version.clone().filter(|s| !s.is_empty())
        {
            releases.push(schema::Version {
                id: e.id,
                version,
                released_at: e.source_uploaded_at.clone(),
                download_url: e.download_url.clone(),
                github_url: None,
                notes: None,
                source: None,
            })
        }
        let item = CatalogMod::map(e, locale);
        let mut versions: Vec<_> = releases
            .into_iter()
            .map(|r| Version {
                id: r.id.to_string(),
                url: download_url(&item.id, Some(&r.version)),
                version: r.version,
                notes: r.notes.unwrap_or_default(),
                released_at: (locale.timestamp_ms)(r.released_at.as_deref()),
                source: r.source.unwrap_or_default(),
                project_url: secure_url(r.github_url.as_deref())
                    .or_else(|| secure_url(r.download_url.as_deref()))
                    .or_else(|| item.project_url.clone()),
            })
            .collect();
        versions.sort_by_key(|v| std::cmp::Reverse(v.released_at));
        let latest_version = latest
            .or_else(|| versions.first().map(|v| v.version.clone()))
            .unwrap_or_default();
        Self {
            item,
            latest_version,
            versions,
        }
    }
}
/// 기본 로캘로 전체 목록을 검증하고 고정 항목 우선, 최신 순으로 반환한다.
pub fn parse_list(value: Value) -> serde_json::Result<Vec<CatalogMod>> {
    Locale::default().parse_list(value)
}
/// 요청한 slug와 응답의 slug가 다르면 실패한다.
pub fn parse_detail(id: &str, value: Value) -> serde_json::Result<Detail> {
    Locale::default().parse_detail(id, value)
}

impl Locale {
    pub fn parse_list(self, value: Value) -> serde_json::Result<Vec<CatalogMod>> {
        let mut items: Vec<_> = serde_json::from_value::<Vec<schema::Entry>>(value)?
            .into_iter()
            .map(|e| CatalogMod::map(e, self))
            .collect();
        items.sort_by(|a, b| Sort::Newest.compare(a, b, self));
        Ok(items)
    }
    pub fn parse_detail(self, id: &str, value: Value) -> serde_json::Result<Detail> {
        let dto = serde_json::from_value::<schema::Envelope>(value)?.detail;
        if dto.entry.slug != id {
            return Err(serde::de::Error::custom("catalog slug mismatch"));
        }
        Ok(Detail::map(dto, self))
    }
}
#[derive(Clone, Debug, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
    Downloads,
    Likes,
    Name,
}
fn name_cmp(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| b.cmp(a))
}
impl Sort {
    fn compare(self, a: &CatalogMod, b: &CatalogMod, locale: Locale) -> Ordering {
        b.pinned.cmp(&a.pinned).then_with(|| {
            let newest = b.uploaded_at.cmp(&a.uploaded_at);
            match self {
                Self::Newest => newest,
                Self::Oldest => newest.reverse(),
                Self::Name => (locale.compare)(&a.name, &b.name),
                Self::Downloads => b
                    .download_count
                    .partial_cmp(&a.download_count)
                    .unwrap()
                    .then(newest),
                Self::Likes => b.likes.partial_cmp(&a.likes).unwrap().then(newest),
            }
        })
    }
}
#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Filter {
    pub search: String,
    pub sort: Sort,
    pub tag: Option<i64>,
}
impl Filter {
    pub fn items<'a>(&self, items: &'a [CatalogMod]) -> Vec<&'a CatalogMod> {
        self.items_with(items, Locale::default())
    }
    pub fn items_with<'a>(&self, items: &'a [CatalogMod], locale: Locale) -> Vec<&'a CatalogMod> {
        self.indices(items, locale)
            .into_iter()
            .map(|i| &items[i])
            .collect()
    }
    fn indices(&self, items: &[CatalogMod], locale: Locale) -> Vec<usize> {
        let term = (locale.lowercase)(self.search.trim());
        let mut filtered: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                !m.hidden
                    && self.tag.is_none_or(|id| m.tags.iter().any(|t| t.id == id))
                    && (term.is_empty()
                        || [&m.name, &m.author, &m.description]
                            .iter()
                            .any(|s| (locale.lowercase)(s).contains(&term)))
            })
            .map(|(i, _)| i)
            .collect();
        filtered.sort_by(|&a, &b| self.sort.compare(&items[a], &items[b], locale));
        filtered
    }
}
pub fn tags(items: &[CatalogMod]) -> Vec<&Tag> {
    Locale::default().tags(items)
}
impl Locale {
    pub fn tags(self, items: &[CatalogMod]) -> Vec<&Tag> {
        let mut entries = Vec::new();
        let mut indices = HashMap::new();
        for t in items.iter().flat_map(|m| &m.tags) {
            if let Some(&i) = indices.get(&t.id) {
                entries[i] = t
            } else {
                indices.insert(t.id, entries.len());
                entries.push(t)
            }
        }
        entries.sort_by(|a, b| (self.compare)(&a.name, &b.name));
        entries
    }
}
/// 상세 화면으로 이동하는 동안 검색 조건과 목록 크기를 유지한다.
#[derive(Debug, Default, Clone)]
pub struct Browser {
    filter: Filter,
    extra: usize,
    pub selected_id: Option<String>,
    pub version_id: Option<String>,
}
impl Browser {
    pub fn filter(&self) -> &Filter {
        &self.filter
    }
    pub fn set_filter(&mut self, filter: Filter) {
        if self.filter != filter {
            self.filter = filter;
            self.refresh()
        }
    }
    pub fn clear_filters(&mut self) {
        self.set_filter(Filter {
            sort: self.filter.sort,
            ..Default::default()
        })
    }
    pub fn refresh(&mut self) {
        self.extra = 0
    }
    pub fn reveal_more(&mut self, total: usize) {
        if self.selected_id.is_none() && self.limit() < total {
            self.extra += BATCH_SIZE
        }
    }
    pub fn limit(&self) -> usize {
        BATCH_SIZE + self.extra
    }
    pub fn select(&mut self, id: Option<String>) {
        if self.selected_id != id {
            self.selected_id = id;
            self.version_id = None;
        }
    }
    pub fn selected<'a>(&self, items: &'a [CatalogMod]) -> Option<&'a CatalogMod> {
        items
            .iter()
            .find(|m| Some(&m.id) == self.selected_id.as_ref())
    }
    pub fn detail_query(&self) -> Option<(&str, QueryPolicy)> {
        Some((self.selected_id.as_deref()?, QUERY))
    }
}
