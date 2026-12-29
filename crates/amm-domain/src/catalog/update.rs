use super::{
    QUERY,
    action::Action,
    artwork,
    effect::Effect,
    state::{Artwork, State},
};
use crate::env::Env;

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    let mut effects = match action {
        Action::Open => {
            state.open = true;
            let mut effects = vec![];
            if state.list.stale(env.now_ms) {
                effects.extend(refresh(state));
            }
            if let Some(slug) = state.browser.selected_id.clone() {
                effects.extend(load_detail(state, slug, false, env));
            }
            effects
        }
        Action::Close => {
            state.open = false;
            // Pictures are the page's biggest cache, and they only ever accumulate:
            // leaving the page drops every one (fetched bytes included), so a long
            // session cannot hoard them. Coming back asks for the shown cards again.
            state.images.clear();
            vec![]
        }
        Action::Refresh => refresh(state),
        Action::Search(text) => {
            if text != state.browser.filter().search {
                let mut filter = state.browser.filter().clone();
                filter.search = text;
                state.browser.set_filter(filter);
                state.scroll_epoch = state.scroll_epoch.wrapping_add(1);
            }
            vec![]
        }
        Action::SortBy(sort) => {
            let mut filter = state.browser.filter().clone();
            filter.sort = sort;
            state.browser.set_filter(filter);
            state.scroll_epoch = state.scroll_epoch.wrapping_add(1);
            vec![]
        }
        Action::FilterTag(tag) => {
            let mut filter = state.browser.filter().clone();
            filter.tag = tag;
            state.browser.set_filter(filter);
            state.scroll_epoch = state.scroll_epoch.wrapping_add(1);
            vec![]
        }
        Action::ClearFilters => {
            state.browser.clear_filters();
            state.scroll_epoch = state.scroll_epoch.wrapping_add(1);
            vec![]
        }
        Action::ShowMore => {
            let total = state.browser.filter().items(state.items()).len();
            state.browser.reveal_more(total);
            vec![]
        }
        Action::OpenDetail(slug) => {
            state.browser.select(Some(slug.clone()));
            load_detail(state, slug, false, env)
        }
        Action::CloseDetail => {
            state.browser.select(None);
            vec![]
        }
        Action::PickVersion(id) => {
            state.browser.version_id = Some(id);
            vec![]
        }
        Action::RetryDetail => match state.browser.selected_id.clone() {
            Some(slug) => load_detail(state, slug, true, env),
            None => vec![],
        },
        Action::ListLoaded { request, result } => {
            // Another refresh has been asked for since.
            if state.list.loading != Some(request) {
                return vec![];
            }
            if let Ok(items) = &result {
                state
                    .images
                    .retain(|url, art| !matches!(art, Artwork::Failed) && has_image(items, url));
                state
                    .details
                    .retain(|slug, _| items.iter().any(|m| &m.id == slug));
                if state.browser.selected(items).is_none() {
                    state.browser.select(None);
                }
                state.list_epoch = state.list_epoch.wrapping_add(1);
            }
            state.list.finish(result, env.now_ms);
            vec![]
        }
        Action::DetailLoaded {
            slug,
            request,
            result,
        } => {
            if let Some(query) = state.details.get_mut(&slug)
                && query.loading == Some(request)
            {
                query.finish(result.map(|detail| *detail), env.now_ms);
            }
            vec![]
        }
        Action::ArtworkLoaded { url, result } => {
            if !matches!(state.images.get(&url), Some(Artwork::Loading)) {
                return vec![];
            }
            return match result {
                Ok(bytes) => {
                    state
                        .images
                        .insert(url.clone(), Artwork::Fetched(bytes.clone()));
                    vec![Effect::DecodeArtwork { url, bytes }]
                }
                Err(_) => {
                    state.images.insert(url, Artwork::Failed);
                    vec![]
                }
            };
        }
        Action::ArtworkDecoded { url, ok } => {
            if matches!(state.images.get(&url), Some(Artwork::Fetched(_))) {
                state
                    .images
                    .insert(url, if ok { Artwork::Shown } else { Artwork::Failed });
            }
            return vec![];
        }
        Action::ForgetArtworks(urls) => {
            // Only a shown picture is forgotten: one still loading, or holding its
            // bytes, is already on its way back to the view. Forgotten pictures that
            // are shown again are asked for by `fetch_artwork` below, this same pass.
            for url in &urls {
                if matches!(state.images.get(url), Some(Artwork::Shown)) {
                    state.images.remove(url);
                }
            }
            vec![]
        }
    };
    effects.extend(fetch_artwork(state));
    effects
}

fn has_image(items: &[super::CatalogMod], url: &str) -> bool {
    items.iter().any(|i| i.image_url.as_deref() == Some(url))
}

/// Read the list again, unless a read is already on its way. The first cards come back.
fn refresh(state: &mut State) -> Vec<Effect> {
    if state.list.loading.is_some() {
        return vec![];
    }
    state.list.failed = false;
    state.browser.refresh();
    state.scroll_epoch = state.scroll_epoch.wrapping_add(1);
    state.requests = state.requests.wrapping_add(1);
    state.list.loading = Some(state.requests);
    vec![Effect::FetchList {
        request: state.requests,
        retries: QUERY.retries,
    }]
}

/// Read one mod's detail, unless it is fresh or on its way. `force` also reads a fresh one.
fn load_detail(state: &mut State, slug: String, force: bool, env: &Env) -> Vec<Effect> {
    let query = state.details.entry(slug.clone()).or_default();
    if query.loading.is_some() || (!force && !query.stale(env.now_ms)) {
        return vec![];
    }
    query.failed = false;
    state.requests = state.requests.wrapping_add(1);
    query.loading = Some(state.requests);
    vec![Effect::FetchDetail {
        slug,
        request: state.requests,
        retries: QUERY.retries,
    }]
}

/// Ask for the pictures on screen that nobody asked for yet: the shown cards' (one more batch
/// each time the list grows), or the opened mod's. A failed picture is not asked for again
/// until the list is read again.
fn fetch_artwork(state: &mut State) -> Vec<Effect> {
    if !state.open {
        return vec![];
    }
    let items = state.items();
    let shown: Vec<String> = state
        .browser
        .filter()
        .items(items)
        .into_iter()
        .take(state.browser.limit())
        .filter_map(|m| m.image_url.clone())
        .collect();
    let urls: Vec<String> = if let Some(summary) = state.browser.selected(items) {
        let item = state
            .details
            .get(&summary.id)
            .and_then(|q| q.data.as_ref())
            .map_or(summary, |d| &d.item);
        item.image_url.iter().cloned().collect()
    } else {
        shown.clone()
    };
    // Only the shown cards' pictures (and the opened mod's) stay: pictures from a
    // search or sort that has since moved on are dropped instead of accumulating
    // for the whole session. A failed picture is kept either way: it is asked for
    // again only after the list is read again (see the `ListLoaded` retain).
    {
        use std::collections::HashSet;
        let keep: HashSet<&str> = shown.iter().chain(&urls).map(String::as_str).collect();
        state
            .images
            .retain(|url, art| matches!(art, Artwork::Failed) || keep.contains(url.as_str()));
    }
    let mut effects = vec![];
    for url in urls {
        if artwork::allowed(&url) && !state.images.contains_key(&url) {
            state.images.insert(url.clone(), Artwork::Loading);
            effects.push(Effect::FetchArtwork { url });
        }
    }
    effects
}
