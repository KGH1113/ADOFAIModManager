//! The catalog page: renders `app.catalog` and sends `Catalog` actions. What is listed, searched,
//! fetched and which picture is wanted is decided in `amm_domain::catalog`. Markdown and
//! picture decoding live here: they only make something drawable from the state.
mod artwork;
pub(crate) use artwork::{decode_artwork, release_unused};
mod detail;
mod download;
mod list;
mod markdown;
mod search;
mod view_state;

use crate::{
    store::Store,
    ui::{theme::*, *},
};
use amm_domain::{
    catalog::{self, CatalogMod, Detail, action::Action},
    engine::InstalledMod,
    mods,
};
use gpui::{prelude::*, *};
use std::{collections::HashMap, time::Duration};
pub use view_state::ViewState;

fn dispatch(s: &mut Store, action: Action, cx: &mut Context<Store>) {
    s.dispatch(amm_domain::Action::Catalog(action), cx);
}

/// Parse card text once while its row is near the viewport.
fn summarize<'a>(cache: &mut HashMap<String, String>, items: impl Iterator<Item = &'a CatalogMod>) {
    for m in items {
        cache
            .entry(m.id.clone())
            .or_insert_with(|| markdown::summary(&m.description));
    }
}

/// Rebuild lookups only when their sources change, never for a scroll or a spinner frame.
fn sync(s: &mut Store) {
    let (app, view) = (&s.app.catalog, &mut s.view.catalog);
    let new_list = view.list_epoch != app.list_epoch;
    if new_list || view.scroll_epoch != app.scroll_epoch {
        view.scroll_epoch = app.scroll_epoch;
        view.scroll = None;
        view.summaries.clear();
    }
    if new_list {
        view.list_epoch = app.list_epoch;
        view.tags = catalog::tags(app.items()).into_iter().cloned().collect();
    }
    if new_list || view.game_revision != s.app.game.revision {
        view.game_revision = s.app.game.revision;
        view.installed = s
            .app
            .game
            .mods()
            .iter()
            .enumerate()
            .filter(|(_, m)| m.installed)
            .filter_map(|(i, m)| Some((mods::find_catalog_mod(m, app.items())?.id.clone(), i)))
            .collect();
    }
}

fn installed<'a>(s: &'a Store, item: &CatalogMod) -> Option<&'a InstalledMod> {
    let &index = s.view.catalog.installed.get(&item.id)?;
    s.app.game.mods().get(index)
}

/// A card's title or "details": remember it for the focus on the way back, then open it.
fn open_detail(s: &mut Store, id: String, w: &mut Window, cx: &mut Context<Store>) {
    s.view.catalog.return_id = Some(id.clone());
    let title = cx.focus_handle();
    w.focus(&title);
    s.view.catalog.title = Some(title);
    dispatch(s, Action::OpenDetail(id), cx);
}

fn date(s: &Store, t: i64) -> String {
    if t <= 0 {
        return "—".into();
    }
    let Some(ts) = chrono::DateTime::from_timestamp_millis(t) else {
        return "—".into();
    };
    ts.with_timezone(&chrono::Local)
        .format(match s.app.settings.locale.language() {
            "ko" => "%Y. %-m. %-d.",
            "zh" => "%Y/%-m/%-d",
            "es" => "%-d/%-m/%Y",
            _ => "%-m/%-d/%Y",
        })
        .to_string()
}
fn count(s: &Store, key: &str, n: impl ToString) -> String {
    s.app
        .settings
        .locale
        .format(key, &[("count", &n.to_string())])
}
fn version(s: &Store, key: &str, v: &str) -> String {
    s.app.settings.locale.format(key, &[("version", v)])
}
fn fallback(value: &str) -> &str {
    if value.is_empty() { "—" } else { value }
}
fn pinned(s: &Store) -> Div {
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
fn deprecation(s: &Store, v: &str) -> Div {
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

pub fn render(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    search::setup(s, cx);
    sync(s);
    let items = s.app.catalog.items();
    let main = if let Some(item) = s.app.catalog.browser.selected(items) {
        detail::render(s, item, installed(s, item), window, cx)
    } else {
        list::render(s, window, cx)
    };
    column()
        .size_full()
        .child(main)
        .children(download::progress(s, cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::summarize;
    use amm_domain::catalog;
    use std::collections::HashMap;

    #[test]
    fn card_summary_follows_the_slug_without_overwriting_the_detail_markdown() {
        let items = catalog::parse_list(serde_json::json!([
            {"id":1,"slug":"A","name":"Example","description":"**A**"},
            {"id":2,"slug":"B","name":"Example","description":"[B](https://example.org)"}
        ]))
        .unwrap();
        let mut summaries = HashMap::new();
        summarize(&mut summaries, items.iter());
        assert_eq!(summaries["A"], "A");
        assert_eq!(summaries["B"], "B");
        assert_eq!(items[0].description, "**A**");
    }
}
