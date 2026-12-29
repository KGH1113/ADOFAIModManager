//! The catalog page: renders `app.catalog` and sends `Catalog` actions. What is listed, searched,
//! fetched and which picture is wanted is decided in `amm_domain::catalog`. Markdown and
//! picture decoding live here: they only make something drawable from the state.
mod artwork;
pub(crate) use artwork::decode_artwork;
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
use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    time::Duration,
};
pub use view_state::ViewState;

fn dispatch(s: &mut Store, action: Action, cx: &mut Context<Store>) {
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

/// Drops every decoded picture and its sprite-atlas tile. The root calls this while
/// another page is shown: `sync` only runs here, so without it the pictures (and their
/// tiles) would stay resident for the whole session after one visit to this page.
pub(crate) fn release_images(s: &mut Store, window: &mut Window) {
    for (_, image) in s.view.catalog.images.drain() {
        let _ = window.drop_image(image);
    }
}

/// What the installed-mod matching depends on: the installed mods and their identity
/// fields, in order. The catalog list it matches against is keyed by `list_epoch`.
fn installed_signature(mods: &[InstalledMod]) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for m in mods {
        m.installed.hash(&mut hash);
        m.id.hash(&mut hash);
        m.name.hash(&mut hash);
        m.version.hash(&mut hash);
        m.home_page.hash(&mut hash);
    }
    hash.finish()
}

/// Bring what only the window keeps in line with the state: a list that goes back to the top,
/// a new list's card text, and only the pictures that are still wanted. Also fills the
/// per-render caches (filtered list, tags, installed matches) the list draws from, so a
/// scroll frame does not re-filter, re-sort and re-match the whole catalog.
fn sync(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) {
    // The inner pass runs under split borrows and hands back the shown pictures the
    // view no longer holds, asked for again once this render is done.
    let missing = sync_inner(s, window);
    if !missing.is_empty() {
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |s, cx| dispatch(s, Action::ForgetArtworks(missing), cx));
        })
        .detach();
    }
}

fn sync_inner(s: &mut Store, window: &mut Window) -> Vec<String> {
    let signature = installed_signature(s.app.game.mods());
    let (app, view) = (&s.app.catalog, &mut s.view.catalog);
    if view.scroll_epoch != app.scroll_epoch {
        view.scroll_epoch = app.scroll_epoch;
        view.scroll.set_offset(Point::default());
    }
    if view.list_epoch != app.list_epoch {
        view.list_epoch = app.list_epoch;
        view.summaries.clear();
        view.filtered = None;
        view.tags = None;
        view.matches = None;
    }
    let items = app.items();
    let filter = app.browser.filter().clone();
    if !view
        .filtered
        .as_ref()
        .is_some_and(|(epoch, f, _)| *epoch == app.list_epoch && *f == filter)
    {
        let index: HashMap<*const CatalogMod, u32> = items
            .iter()
            .enumerate()
            .map(|(i, m)| (m as *const CatalogMod, i as u32))
            .collect();
        let indices = filter
            .items(items)
            .iter()
            .copied()
            .map(|m| index[&(m as *const CatalogMod)])
            .collect();
        view.filtered = Some((app.list_epoch, filter, indices));
    }
    if !view
        .tags
        .as_ref()
        .is_some_and(|(epoch, _)| *epoch == app.list_epoch)
    {
        view.tags = Some((
            app.list_epoch,
            catalog::tags(items).into_iter().cloned().collect(),
        ));
    }
    if !view
        .matches
        .as_ref()
        .is_some_and(|(epoch, sig, _)| *epoch == app.list_epoch && *sig == signature)
    {
        let mods = s.app.game.mods();
        let found = mods::installed_catalog_mods(mods, items);
        let pairs = found
            .iter()
            .filter_map(|(id, installed)| {
                let item = items.iter().position(|m| &m.id == *id)?;
                let m = mods.iter().position(|x| std::ptr::eq(x, *installed))?;
                Some((item as u32, m as u32))
            })
            .collect();
        view.matches = Some((app.list_epoch, signature, pairs));
    }
    // The pictures still wanted: the shown cards' (one batch shown at a time) plus the
    // opened mod's. Everything else also leaves the sprite atlas: dropping only the CPU
    // copy would leak one GPU tile per picture for the life of the process.
    let indices = &view.filtered.as_ref().unwrap().2;
    // Only the rows actually rendered keep their pictures: the list windows its
    // cards (see `list::row_range`), so the decoded set stays bound by the viewport
    // instead of growing with every batch shown.
    let shown = indices.len().min(app.browser.limit());
    let rows_total = shown.div_ceil(list::COLS);
    let range = list::row_range(
        f32::from(view.scroll.offset().y),
        f32::from(view.scroll.bounds().size.height),
        list::pitch(window, list::narrow(window)),
        rows_total,
    );
    let (from, to) = (
        (range.start * list::COLS).min(shown),
        (range.end * list::COLS).min(shown),
    );
    let mut wanted: HashSet<String> = indices[from..to]
        .iter()
        .filter_map(|&i| items[i as usize].image_url.clone())
        .collect();
    if let Some(summary) = app.browser.selected(items) {
        let item = app
            .details
            .get(&summary.id)
            .and_then(|q| q.data.as_ref())
            .map_or(summary, |d| &d.item);
        if let Some(url) = &item.image_url {
            wanted.insert(url.clone());
        }
    }
    let stale: Vec<String> = view
        .images
        .keys()
        .filter(|url| !wanted.contains(*url))
        .cloned()
        .collect();
    for url in stale {
        if let Some(image) = view.images.remove(&url) {
            let _ = window.drop_image(image);
        }
    }
    if app.browser.selected_id.is_none() {
        let shown = indices[from..to].iter().map(|&i| &items[i as usize]);
        summarize(&mut view.summaries, shown);
    }
    // Shown pictures the view let go of (scrolled out of the rendered rows) are
    // forgotten in the state, so coming back to them fetches them again instead
    // of leaving letter placeholders.
    wanted
        .iter()
        .filter(|url| {
            !view.images.contains_key(*url)
                && matches!(
                    app.images.get(url.as_str()),
                    Some(amm_domain::catalog::state::Artwork::Shown)
                )
        })
        .cloned()
        .collect()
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
    sync(s, window, cx);
    let items = s.app.catalog.items();
    let installed = s.app.game.mods();
    // `sync` already paid the matching cost for this exact state; rebuild the lookup
    // from its index pairs instead of matching again.
    let matches: HashMap<&str, &InstalledMod> = match &s.view.catalog.matches {
        Some((epoch, _, pairs)) if *epoch == s.app.catalog.list_epoch => pairs
            .iter()
            .filter_map(|&(i, j)| {
                let (m, im) = (items.get(i as usize)?, installed.get(j as usize)?);
                Some((m.id.as_str(), im))
            })
            .collect(),
        _ => mods::installed_catalog_mods(installed, items),
    };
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
