//! The catalog page: renders `app.catalog` and sends `Catalog` actions. What is listed, searched,
//! fetched and which picture is wanted is decided in `amm_domain::catalog`. Markdown and
//! picture decoding live here: they only make something drawable from the state.
mod artwork;
pub(crate) use artwork::decode_artwork;
mod detail;
mod download;
mod list;
mod markdown;
#[cfg(debug_assertions)]
pub(crate) mod preview;
mod search;
mod view_state;

use crate::{
    shell::Shell,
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

fn dispatch(s: &mut Shell, action: Action, cx: &mut Context<Shell>) {
    s.dispatch(amm_domain::Action::Catalog(action), cx);
}

/// Parse card text once per list: it does not depend on filters or language, and doing it in
/// every scroll or spinner frame would be wasted work. Only the cards shown are parsed.
fn summarize<'a>(cache: &mut HashMap<String, String>, items: impl Iterator<Item = &'a CatalogMod>) {
    for m in items {
        cache
            .entry(m.id.clone())
            .or_insert_with(|| markdown::summary(&m.description));
    }
}

/// Bring what only the window keeps in line with the state: a list that goes back to the top,
/// a new list's card text, and only the pictures that are still wanted.
fn sync(s: &mut Shell) {
    let (app, view) = (&s.app.catalog, &mut s.view.catalog);
    if view.scroll_epoch != app.scroll_epoch {
        view.scroll_epoch = app.scroll_epoch;
        view.scroll.set_offset(Point::default());
    }
    if view.list_epoch != app.list_epoch {
        view.list_epoch = app.list_epoch;
        view.summaries.clear();
    }
    view.images.retain(|url, _| app.images.contains_key(url));
    if app.browser.selected_id.is_none() {
        let shown = app
            .browser
            .filter()
            .items(app.items())
            .into_iter()
            .take(app.browser.limit());
        summarize(&mut view.summaries, shown);
    }
}

/// A card's title or "details": remember it for the focus on the way back, then open it.
fn open_detail(s: &mut Shell, id: String, w: &mut Window, cx: &mut Context<Shell>) {
    s.view.catalog.return_id = Some(id.clone());
    let title = cx.focus_handle();
    w.focus(&title);
    s.view.catalog.title = Some(title);
    dispatch(s, Action::OpenDetail(id), cx);
}

fn date(s: &Shell, t: i64) -> String {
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
fn count(s: &Shell, key: &str, n: impl ToString) -> String {
    s.app
        .settings
        .locale
        .format(key, &[("count", &n.to_string())])
}
fn version(s: &Shell, key: &str, v: &str) -> String {
    s.app.settings.locale.format(key, &[("version", v)])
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
    sync(s);
    let items = s.app.catalog.items();
    let installed = s.app.game.mods().to_vec();
    let matches = mods::installed_catalog_mods(&installed, items);
    let main = if let Some(item) = s.app.catalog.browser.selected(items) {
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
