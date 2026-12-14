mod artwork;
mod detail;
mod download;
mod list;
mod markdown;
#[cfg(debug_assertions)]
pub(crate) mod preview;
mod search;

use crate::{
    shell::Shell,
    ui::{theme::*, *},
};
use amm_models::{
    catalog::{self, Browser, CatalogMod, Detail, QUERY},
    engine::InstalledMod,
    mods,
};
use gpui::{prelude::*, *};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct State {
    browser: Browser,
    list: Query<Vec<CatalogMod>>,
    details: HashMap<String, Query<Detail>>,
    images: artwork::Cache,
    scroll: ScrollHandle,
    search: Option<Entity<search::Input>>,
    title: Option<FocusHandle>,
    return_id: Option<String>,
    preview: bool,
}

struct Query<T> {
    data: Option<T>,
    fetched: Option<Instant>,
    task: Option<Task<()>>,
    failed: bool,
}
impl<T> Default for Query<T> {
    fn default() -> Self {
        Self {
            data: None,
            fetched: None,
            task: None,
            failed: false,
        }
    }
}
impl<T> Query<T> {
    fn stale(&self) -> bool {
        self.task.is_none()
            && self
                .fetched
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(QUERY.stale_ms))
    }
    fn finish(&mut self, result: Result<T, String>) {
        self.task = None;
        self.failed = result.is_err();
        match result {
            Ok(data) => {
                self.data = Some(data);
                self.fetched = Some(Instant::now());
            }
            Err(error) => eprintln!("TUF: {error}"),
        }
    }
}

async fn query<T, F: Future<Output = Result<T, String>>>(
    mut request: impl FnMut() -> F,
) -> Result<T, String> {
    let mut result = request().await;
    for _ in 0..QUERY.retries {
        if result.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        result = request().await;
    }
    result
}

pub(crate) fn enter(s: &mut Shell, cx: &mut Context<Shell>) {
    if !s.catalog.preview && s.catalog.list.stale() {
        refresh(s, cx);
    }
    if let Some(id) = s.catalog.browser.selected_id.clone() {
        load_detail(s, id, false, cx)
    }
}

fn refresh(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.catalog.preview || s.catalog.list.task.is_some() {
        return;
    }
    s.catalog.list.failed = false;
    s.catalog.browser.refresh();
    s.catalog.scroll.set_offset(Point::default());
    s.catalog.list.task = Some(s.read_async(
        cx,
        query(|| async {
            catalog::parse_list(amm_core::downloads::catalog().await?).map_err(|e| e.to_string())
        }),
        |s, result, _| {
            if let Ok(items) = &result {
                s.catalog.images.prune(items);
                s.mods.set_catalog(items.clone());
                s.catalog
                    .details
                    .retain(|key, _| items.iter().any(|m| &m.id == key));
                if s.catalog.browser.selected(items).is_none() {
                    s.catalog.browser.select(None);
                }
            }
            s.catalog.list.finish(result);
        },
    ));
    cx.notify()
}

fn load_detail(s: &mut Shell, id: String, force: bool, cx: &mut Context<Shell>) {
    #[cfg(debug_assertions)]
    if s.catalog.preview {
        preview::detail(s, &id, "51-detail");
        cx.notify();
        return;
    }
    let q = s.catalog.details.entry(id.clone()).or_default();
    if q.task.is_some() || (!force && !q.stale()) {
        return;
    }
    q.failed = false;
    let slug = id.clone();
    let key = id.clone();
    let task = s.read_async(
        cx,
        async move {
            query(|| async {
                catalog::parse_detail(&slug, amm_core::downloads::catalog_details(&slug).await?)
                    .map_err(|e| e.to_string())
            })
            .await
        },
        move |s, result, _| {
            if let Some(entry) = s.catalog.details.get_mut(&key) {
                entry.finish(result);
            }
        },
    );
    s.catalog.details.get_mut(&id).unwrap().task = Some(task);
    cx.notify()
}

fn select_mod(s: &mut Shell, id: String, w: &mut Window, cx: &mut Context<Shell>) {
    s.catalog.return_id = Some(id.clone());
    s.catalog.browser.select(Some(id.clone()));
    let title = cx.focus_handle();
    w.focus(&title);
    s.catalog.title = Some(title);
    load_detail(s, id, false, cx);
    cx.notify()
}

fn date(s: &Shell, t: i64) -> String {
    if t <= 0 {
        return "—".into();
    }
    let ms = if t < 1_000_000_000_000 { t * 1000 } else { t };
    let Some(ts) = chrono::DateTime::from_timestamp_millis(ms) else {
        return "—".into();
    };
    ts.with_timezone(&chrono::Local)
        .format(match s.locale.language() {
            "ko" => "%Y. %-m. %-d.",
            "zh" => "%Y/%-m/%-d",
            "es" => "%-d/%-m/%Y",
            _ => "%-m/%-d/%Y",
        })
        .to_string()
}
fn count(s: &Shell, key: &str, n: impl ToString) -> String {
    s.locale.format(key, &[("count", &n.to_string())])
}
fn version(s: &Shell, key: &str, v: &str) -> String {
    s.locale.format(key, &[("version", v)])
}
fn fallback(value: &str) -> &str {
    if value.is_empty() { "—" } else { value }
}
fn pinned(s: &Shell) -> Div {
    div()
        .flex_shrink_0()
        .text_size(u(10.))
        .line_height(u(18.))
        .rounded(u(4.))
        .px(u(6.))
        .bg(rgba(0x7ccf0015))
        .text_color(rgb(BRAND_TEXT))
        .child(s.t("catalog.pinned"))
}
fn tags(item: &CatalogMod) -> Div {
    row()
        .flex_wrap()
        .gap(u(4.))
        .children(item.tags.iter().map(|tag| {
            div()
                .text_size(u(10.))
                .line_height(u(18.))
                .rounded(u(5.))
                .border_1()
                .border_color(rgba(INPUT))
                .px(u(7.))
                .text_color(rgb(MUTED))
                .truncate()
                .child(tag.name.clone())
        }))
}
fn deprecation(s: &Shell, v: &str) -> Div {
    row()
        .gap(u(6.))
        .text_color(rgb(WARNING))
        .text_size(u(12.))
        .child(icon("alert", 16., WARNING))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(version(s, "catalog.deprecated", v)),
        )
}

pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    search::setup(s, cx);
    let items = s.catalog.list.data.as_deref().unwrap_or_default();
    let installed =
        serde_json::from_value::<Vec<InstalledMod>>(s.status["mods"].clone()).unwrap_or_default();
    let ids: Vec<_> = if let Some(m) = s.catalog.browser.selected(items) {
        let item = s
            .catalog
            .details
            .get(&m.id)
            .and_then(|q| q.data.as_ref())
            .map_or(m, |d| &d.item);
        vec![item.image_url.clone()]
    } else {
        s.catalog
            .browser
            .filter()
            .items(items)
            .into_iter()
            .take(s.catalog.browser.limit())
            .map(|m| m.image_url.clone())
            .collect()
    };
    artwork::load(s, ids.into_iter().flatten(), cx);
    let items = s.catalog.list.data.as_deref().unwrap_or_default();
    let matches = mods::installed_catalog_mods(&installed, items);
    let main = if let Some(item) = s.catalog.browser.selected(items) {
        detail::render(s, item, matches.get(item.id.as_str()).copied(), window, cx)
    } else {
        list::render(s, &matches, window, cx)
    };
    column()
        .size_full()
        .child(main)
        .children(download::progress(s, cx))
        .into_any_element()
}
