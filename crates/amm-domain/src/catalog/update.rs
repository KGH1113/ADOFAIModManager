use super::{
    BATCH_SIZE, QUERY,
    action::Action,
    artwork,
    effect::Effect,
    state::{Artwork, State},
};
use crate::env::Env;

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    let previous = (state.list_epoch, state.scroll_epoch);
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
            state.browser.reveal_more(state.filtered.len());
            vec![]
        }
        Action::VisibleCards(range) => {
            if !state.open || state.browser.selected_id.is_some() {
                return vec![];
            }
            state.visible_cards = range;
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
        Action::ArtworkLoaded {
            url,
            request,
            result,
        } => {
            if state.images.get(&url) != Some(&Artwork::Loading(request)) {
                return vec![];
            }
            match result {
                Ok(bytes) => {
                    state.images.insert(url.clone(), Artwork::Decoding(request));
                    return vec![Effect::DecodeArtwork {
                        url,
                        request,
                        bytes,
                    }];
                }
                Err(_) => {
                    state.images.insert(url, Artwork::Failed);
                    vec![]
                }
            }
        }
        Action::ArtworkDecoded { url, request, ok } => {
            if state.images.get(&url) != Some(&Artwork::Decoding(request)) {
                return vec![];
            }
            state
                .images
                .insert(url, if ok { Artwork::Shown } else { Artwork::Failed });
            vec![]
        }
    };
    if previous != (state.list_epoch, state.scroll_epoch) {
        state.filtered = state
            .browser
            .filter()
            .indices(state.items(), Default::default());
        state.visible_cards = 0..0;
    }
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

// Keep a small number of downloads and decodes in flight together. Limiting the
// downloader alone would let compressed files queue up behind a slow decoder.
const MAX_PENDING: usize = 4;

fn fetch_artwork(state: &mut State) -> Vec<Effect> {
    if !state.open {
        return vec![];
    }

    // Request visible cards before spending download slots on the rows above.
    let nearby = state.nearby();
    let above = state
        .visible_cards
        .start
        .min(BATCH_SIZE / 3)
        .min(nearby.len());
    let (before, rest) = nearby.split_at(above);
    let mut urls: Vec<_> = rest
        .iter()
        .chain(before.iter().rev())
        .filter_map(|&i| state.items()[i].image_url.clone())
        .collect();
    let count = if let Some(summary) = state.browser.selected(state.items()) {
        let item = state
            .details
            .get(&summary.id)
            .and_then(|q| q.data.as_ref())
            .map_or(summary, |d| &d.item);
        // Preserve nearby cards on the way back, but only load the detail while open.
        if let Some(url) = &item.image_url {
            urls.insert(0, url.clone());
            1
        } else {
            0
        }
    } else {
        urls.len()
    };
    state
        .images
        .retain(|url, art| *art == Artwork::Failed || urls.contains(url));

    let mut pending = state
        .images
        .values()
        .filter(|art| matches!(art, Artwork::Loading(_) | Artwork::Decoding(_)))
        .count();
    let mut effects = vec![];
    for url in urls.into_iter().take(count) {
        if pending >= MAX_PENDING {
            break;
        }
        if !state.images.contains_key(&url) && artwork::allowed(&url) {
            state.requests = state.requests.wrapping_add(1);
            let request = state.requests;
            state.images.insert(url.clone(), Artwork::Loading(request));
            effects.push(Effect::FetchArtwork { url, request });
            pending += 1;
        }
    }
    effects
}
