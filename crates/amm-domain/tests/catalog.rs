use amm_domain::{catalog::*, engine::InstalledMod, mods::*};
use serde_json::json;
use std::cmp::Ordering::*;
fn remote(id: &str, name: &str, v: &str) -> CatalogMod {
    parse_list(json!([{"id":1,"slug":id,"name":name,"version":v}]))
        .unwrap()
        .remove(0)
}
fn local(id: &str, v: &str) -> InstalledMod {
    serde_json::from_value(json!({"id":id,"name":id,"version":v,"path":format!("/Mods/{id}"),"status":"installed","installed":true,"enabled":true})).unwrap()
}
fn ids<'a>(items: &'a [CatalogMod], search: &str, sort: Sort, tag: Option<i64>) -> Vec<&'a str> {
    Filter {
        search: search.into(),
        sort,
        tag,
    }
    .items(items)
    .into_iter()
    .map(|e| e.id.as_str())
    .collect()
}
fn history() -> Detail {
    parse_detail("chatter",json!({"mod":{"id":1,"slug":"chatter","name":"Chatter","version":"0.1.3","versions":[{"id":1,"version":"0.1.3","releasedAt":"2026-10-22"},{"id":2,"version":"0.1.2","releasedAt":"2026-09-01","notes":"Earlier release"}]}})).unwrap()
}
#[test]
fn maps_tuf_fields_and_searches_author_and_description() {
    let items=parse_list(json!([{"id":1,"slug":"one","name":"First"},{"id":2,"slug":"new","name":"New","sourceUploadedAt":"2026-09-30T00:00:00Z","creatorUsername":"Author","description":"Keyboard"}])).unwrap();
    assert_eq!(ids(&items, "", Sort::Newest, None), ["new", "one"]);
    for q in [" author ", "keyboard"] {
        assert_eq!(ids(&items, q, Sort::Newest, None), ["new"]);
    }
}
#[test]
fn uses_the_tuf_endpoint_even_when_the_registered_url_is_a_website() {
    let m=parse_list(json!([{"id":1,"slug":"jrp","name":"JRP","version":"1.5.2","downloadUrl":"https://github.com/example/mod/releases"}])).unwrap().remove(0);
    assert_eq!(m.url, "https://api.tuforums.com/v2/mods/jrp/1.5.2/download");
    assert_eq!(
        download_url("my/mod", Some("1.0 Beta45")),
        "https://api.tuforums.com/v2/mods/my%2Fmod/1.0%20Beta45/download"
    );
    assert_eq!(
        download_url("pacl2", None),
        "https://api.tuforums.com/v2/mods/pacl2/download"
    );
}
#[test]
fn rejects_missing_tuf_identity_and_malformed_metadata() {
    for bad in [
        json!({"id":1,"name":"missing"}),
        json!({"id":"1","slug":"x","name":"Test"}),
        json!({"id":1,"slug":"","name":"Test"}),
        json!({"id":1,"slug":"x","name":"Test","likes":-1}),
    ] {
        assert!(parse_list(json!([bad])).is_err());
    }
}
#[test]
fn maps_public_card_metadata_and_removes_unsafe_links_and_tag_colors() {
    let m=parse_list(json!([{"id":1,"slug":"test","name":"Test","creatorUsername":"username","assignees":[{"name":"Display name"}],"isPinned":true,"likes":8,"downloadCount":578,"imageUrl":"javascript:alert(1)","projectUrl":"https://user:password@example.com","tags":[{"id":1,"name":"Gameplay","color":"#ff7070"},{"id":2,"name":"Overlay","color":"url(https://example.com)"}]}])).unwrap().remove(0);
    assert!(
        m.pinned
            && m.author == "Display name"
            && m.likes == 8.
            && m.download_count == 578.
            && m.image_url.is_none()
            && m.project_url.is_none()
    );
    assert_eq!(m.tags[0].color.as_deref(), Some("#ff7070"));
    assert!(m.tags[1].color.is_none());
}
#[test]
fn combines_text_and_tag_filtering_while_keeping_pinned_entries_first_in_every_sort() {
    let items=parse_list(json!([{"id":1,"slug":"pinned","name":"Pinned","isPinned":true,"likes":1,"downloadCount":1,"sourceUploadedAt":"2026-01-01","tags":[{"id":2,"name":"Overlay"}]},{"id":2,"slug":"alpha","name":"Alpha","likes":10,"downloadCount":8,"sourceUploadedAt":"2026-01-03","tags":[{"id":2,"name":"Overlay"}]},{"id":3,"slug":"beta","name":"Beta","likes":8,"downloadCount":10,"sourceUploadedAt":"2026-01-02","tags":[{"id":3,"name":"Editor"}]}])).unwrap();
    for sort in [Sort::Downloads, Sort::Oldest] {
        assert_eq!(ids(&items, "", sort, None), ["pinned", "beta", "alpha"]);
    }
    for sort in [Sort::Likes, Sort::Name] {
        assert_eq!(ids(&items, "", sort, None), ["pinned", "alpha", "beta"]);
    }
    assert_eq!(ids(&items, "alpha", Sort::Newest, Some(2)), ["alpha"]);
    assert!(ids(&items, "alpha", Sort::Newest, Some(3)).is_empty());
    assert_eq!(items[1].id, "alpha");
    assert_eq!(
        tags(&items).iter().map(|t| t.id).collect::<Vec<_>>(),
        [3, 2]
    );
}
#[test]
fn keeps_each_historical_release_identity_notes_and_pinned_tuf_download_url() {
    let d=parse_detail("mod",json!({"mod":{"id":1,"slug":"mod","name":"Mod","version":"2.0","versions":[{"id":10,"version":"1.0 Beta45","releasedAt":"2025-01-01","notes":"Old release","downloadUrl":"https://github.com/org/repo/releases/tag/v1"},{"id":20,"version":"2.0","releasedAt":"2026-01-01","notes":"New release"}],"latestVersion":{"id":20,"version":"2.0"}}})).unwrap();
    assert_eq!(d.latest_version, "2.0");
    assert_eq!(d.versions.len(), 2);
    let v = &d.versions[1];
    assert_eq!(
        (&*v.id, &*v.version, &*v.notes),
        ("10", "1.0 Beta45", "Old release")
    );
    assert_eq!(
        v.url,
        "https://api.tuforums.com/v2/mods/mod/1.0%20Beta45/download"
    );
    assert_eq!(
        v.project_url.as_deref(),
        Some("https://github.com/org/repo/releases/tag/v1")
    );
}
#[test]
fn retains_the_current_release_when_tuf_has_no_historical_version_records() {
    let mut v = json!({"mod":{"id":1,"slug":"one","name":"One"}});
    assert!(parse_detail("one", v.clone()).unwrap().versions.is_empty());
    v["mod"]["version"] = json!("1.0");
    assert_eq!(parse_detail("one", v).unwrap().versions[0].version, "1.0");
}
#[test]
fn detects_existing_info_json_metadata_including_aliases_and_disabled_mods() {
    let items = [
        remote("jrp", "JRP", "2.0"),
        remote("custom-tool", "Custom Tool", "1.0"),
    ];
    let mut mods = [
        local("JipperResourcePack", "1.0"),
        local("CustomTool", "1.0"),
    ];
    mods[0].enabled = false;
    let map = installed_catalog_mods(&mods, &items);
    assert_eq!(map["jrp"], &mods[0]);
    assert_eq!(map["custom-tool"], &mods[1]);
    mods[0].installed = false;
    assert!(installed_catalog_mods(&mods[..1], &items).is_empty());
}
#[test]
fn matches_a_renamed_mod_by_its_info_json_homepage_without_matching_generic_homepages() {
    let mut a = remote("renamed", "Renamed", "1.0");
    a.project_url = Some("https://github.com/Author/Tool".into());
    let mut m = local("OldId", "1.0");
    m.home_page = Some("https://github.com/".into());
    assert!(find_catalog_mod(&m, std::slice::from_ref(&a)).is_none());
    m.home_page = Some("https://github.com/author/tool/releases/".into());
    assert_eq!(find_catalog_mod(&m, std::slice::from_ref(&a)), Some(&a));
    let b = CatalogMod {
        id: "fork".into(),
        ..a.clone()
    };
    assert!(find_catalog_mod(&m, &[a, b]).is_none());
}
#[test]
fn does_not_mark_ambiguous_or_empty_names_installed_and_distinguishes_selected_versions() {
    let mut m = local("local", "1.0");
    m.name = "Shared".into();
    assert!(
        find_catalog_mod(
            &m,
            &[remote("a", "Shared", "1.0"), remote("b", "Shared", "1.0")]
        )
        .is_none()
    );
    assert!(find_catalog_mod(&local("!", "1"), &[remote("x", "!", "1")]).is_none());
    assert!(same_version("v1.0.0", "1.0") && same_version("nightly", "nightly"));
    assert!(!same_version("1.0", "2.0") && !same_version("", ""));
}
#[test]
fn orders_numeric_versions_optional_v_prefixes_trailing_zeros_and_prereleases() {
    for (a, b, c) in [
        ("v1.10.0", "1.9.9", Greater),
        ("1.5.2", "1.5.2.0", Equal),
        ("1.0", "1.0 beta45", Greater),
        ("1.0 Beta46", "1.0 beta45", Greater),
        ("v2.0-alpha.1+build", "2.0rc", Less),
    ] {
        assert_eq!(compare_versions(a, b), Some(c))
    }
    assert_eq!(compare_versions("nightly", "1.0"), None);
}
#[test]
fn matches_aliases_detects_updates_and_never_offers_downgrades() {
    let items = [remote("jrp", "JipperResourcePack", "1.5.2")];
    let check = |v| check_update(&local("JipperResourcePack", v), &items);
    assert!(matches!(check("1.4"), Update::Available(_)));
    for v in ["1.5.2.0", "2.0"] {
        assert!(matches!(check(v), Update::Current(_)))
    }
    assert!(matches!(check("nightly"), Update::Unknown(_)));
}
#[test]
fn matches_normalized_names_but_leaves_absent_or_ambiguous_mods_unmatched() {
    let c = [remote("enhanced-countdown", "Enhanced Countdown", "0.2.3")];
    assert!(matches!(
        check_update(&local("EnhancedCountdown", "0.2.0"), &c),
        Update::Available(_)
    ));
    assert_eq!(check_update(&local("Other", "1"), &c), Update::Unlisted);
    assert_eq!(
        check_update(
            &local("Ambiguous", "1"),
            &[remote("a", "Ambiguous", "2"), remote("b", "Ambiguous", "3")]
        ),
        Update::Unlisted
    );
}
#[test]
fn does_not_collapse_distinct_non_latin_mod_names() {
    let mut m = local("LocalMod", "1");
    m.name = "내 모드".into();
    assert_eq!(
        check_update(&m, &[remote("other", "다른 모드", "2.0")]),
        Update::Unlisted
    );
}
#[test]
fn detects_a_preinstalled_mod_from_local_metadata_and_only_blocks_its_installed_version() {
    let mut m = local("KeyboardChatterBlocker", "v0.1.3.0");
    m.enabled = false;
    let d = history();
    let items = [remote("keyboardchatterblocker", "Chatter", "0.1.3")];
    let mods = [m];
    let v = &installed_catalog_mods(&mods, &items)["keyboardchatterblocker"].version;
    assert!(!items[0].can_download(Some(v), true, false, false));
    assert!(
        !d.download(None)
            .unwrap()
            .can_download(Some(v), true, false, false)
    );
    assert!(
        d.download(Some("2"))
            .unwrap()
            .can_download(Some(v), true, false, false)
    );
}
#[test]
fn reveals_cards_in_batches_preserves_the_window_after_details_and_resets_it_for_search() {
    let mut b = Browser::default();
    assert_eq!(b.limit(), 18);
    b.reveal_more(45);
    b.select(Some("two".into()));
    b.select(None);
    assert_eq!(b.limit(), 36);
    b.reveal_more(45);
    assert_eq!(b.limit().min(45), 45);
    b.set_filter(Filter {
        search: "abc".into(),
        ..Default::default()
    });
    assert_eq!(b.limit(), 18);
    b.reveal_more(45);
    b.refresh();
    assert_eq!(b.limit(), 18);
}
#[test]
fn filters_by_creator_and_tag_sorts_cards_and_preserves_filters_after_returning_from_details() {
    let mut b = Browser::default();
    let items=parse_list(json!([{"id":1,"slug":"one","name":"First","creatorUsername":"Author","tags":[{"id":1,"name":"Overlay"}],"downloadCount":120},{"id":2,"slug":"two","name":"Second","creatorUsername":"Author","tags":[{"id":1,"name":"Overlay"}],"downloadCount":340},{"id":3,"slug":"three","name":"Third","downloadCount":800}])).unwrap();
    let f = Filter {
        search: "author".into(),
        tag: Some(1),
        sort: Sort::Downloads,
    };
    b.set_filter(f.clone());
    assert_eq!(b.filter().items(&items)[0].id, "two");
    b.select(Some("one".into()));
    assert_eq!(b.selected(&items).unwrap().name, "First");
    b.select(None);
    assert_eq!(b.filter(), &f);
    b.clear_filters();
    assert_eq!(b.filter().items(&items)[0].id, "three");
}

#[test]
fn retries_failed_version_history_without_losing_the_selected_mod() {
    let mut b = Browser::default();
    assert!(b.detail_query().is_none());
    b.select(Some("chatter".into()));
    let (id, p) = b.detail_query().unwrap();
    assert!(parse_detail(id, json!({})).is_err());
    assert_eq!(p.retries, 1);
    assert_eq!(b.detail_query().unwrap().0, "chatter");
    assert_eq!(history().selected(None).unwrap().version, "0.1.3");
}
#[test]
fn validates_tuf_catalog_data_and_downloads_through_the_native_command() {
    let m=parse_list(json!([{"id":1,"slug":"pacl2","name":"PACL2","version":"2.5.301","downloadUrl":"https://example.com/page"}])).unwrap();
    assert_eq!(
        m[0].url,
        "https://api.tuforums.com/v2/mods/pacl2/2.5.301/download"
    );
}

#[test]
fn loads_version_history_and_downloads_the_selected_historical_version_through_tuf() {
    let m = history().download(Some("2")).unwrap();
    assert_eq!(m.version, "0.1.2");
    assert_eq!(
        m.url,
        "https://api.tuforums.com/v2/mods/chatter/0.1.2/download"
    );
}
#[test]
fn rejects_mismatched_or_malformed_detail_responses_and_preserves_detail_errors() {
    assert!(
        parse_detail(
            "requested",
            json!({"mod":{"id":1,"slug":"wrong","name":"Wrong"}})
        )
        .is_err()
    );
    assert!(
        parse_detail(
            "mod",
            json!({"mod":{"id":1,"slug":"mod","name":"Mod","versions":[{"version":"1.0"}]}})
        )
        .is_err()
    );
}
#[test]
fn uses_tuf_versions_for_recommendations_and_their_updates_without_adding_pinned_mods() {
    let m = parse_list(
        json!([{"id":1,"slug":"jrp","name":"JRP","version":"99.0","description":"Resource pack"}]),
    )
    .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].description, "Resource pack");
    assert_eq!(
        m[0].url,
        "https://api.tuforums.com/v2/mods/jrp/99.0/download"
    );
    assert_eq!(
        check_update(&local("JipperResourcePack", "1.5.2.0"), &m),
        Update::Available(&m[0])
    );
}
#[test]
fn shows_update_lookup_failures_and_allows_retry() {
    let mods = [local("JipperResourcePack", "2")];
    let items = [remote("jrp", "JRP", "2.0")];
    assert!(updates(&mods, Some(&items), true).results.is_none());
    let results = updates(&mods, Some(&items), false);
    assert_eq!(results.available, 0);
    assert_eq!(results.results.unwrap().len(), 1);
}

#[test]
fn distinguishes_summary_and_detail_validation_and_accepts_nullable_metadata() {
    let mut item = json!({"slug":"a","id":-1.0,"name":"","version":null,"likes":0.5,"tags":null,"assignees":[{"name":null}],"versions":[{"id":4,"version":""}]});
    assert_eq!(parse_list(json!([item])).unwrap()[0].likes, 0.5);
    assert!(parse_detail("a", json!({"mod":item})).is_err());
    item["versions"] = json!(null);
    item["latestVersion"] = json!({"id":3,"version":"v1"});
    assert_eq!(
        parse_detail("a", json!({"mod":item}))
            .unwrap()
            .versions
            .len(),
        1
    );
    for bad in [
        json!([1, "a", "A"]),
        json!({"id":1,"slug":"a","name":"A","tags":[[1,"Tag"]]}),
    ] {
        assert!(parse_detail("a", json!({"mod":bad})).is_err())
    }
}

#[test]
fn applies_host_collation_case_folding_and_date_parser() {
    let locale = Locale {
        compare: |a, b| b.cmp(a),
        lowercase: |s| s.to_lowercase().replace('é', "e"),
        timestamp_ms: |s| if s == Some("local") { 111 } else { 0 },
    };
    let items=locale.parse_list(json!([{"id":1,"slug":"a","name":"A","sourceUploadedAt":"local","tags":[{"id":1,"name":"a"}]},{"id":2,"slug":"b","name":"Bé","tags":[{"id":2,"name":"b"}]}])).unwrap();
    assert_eq!(items[0].uploaded_at, 111);
    assert_eq!(locale.tags(&items)[0].name, "b");
    let mut filter = Filter {
        sort: Sort::Name,
        ..Default::default()
    };
    assert_eq!(filter.items_with(&items, locale)[0].name, "Bé");
    filter.search = "BE".into();
    assert_eq!(filter.items_with(&items, locale).len(), 1);
    let d = locale
        .parse_detail(
            "a",
            json!({"mod":{"id":1,"slug":"a","name":"A","version":"1","sourceUploadedAt":"local"}}),
        )
        .unwrap();
    assert_eq!(d.versions[0].released_at, 111);
}

/// The catalog feature through `amm_domain::update`, the way the app runs it.
mod scenarios {
    use amm_domain::{
        Action, AppState, Effect, Env, Platform,
        catalog::{
            self, Sort,
            action::Action as Catalog,
            effect::Effect as Fetch,
            state::{Artwork, Query},
        },
        mods, update,
    };
    use serde_json::json;
    use std::sync::Arc;

    const T0: u64 = 1_000_000;
    const ART: &str = "https://api.tuforums.com/cdn/images/mod_icon/a/original";

    fn env(now_ms: u64) -> Env {
        Env {
            now_ms,
            platform: Platform::Macos,
            preview: false,
        }
    }

    fn catalog(app: &mut AppState, now_ms: u64, action: Catalog) -> Vec<Fetch> {
        update(app, Action::Catalog(action), &env(now_ms))
            .into_iter()
            .filter_map(|e| match e {
                Effect::Catalog(e) => Some(e),
                _ => None,
            })
            .collect()
    }

    fn entries(count: usize) -> Vec<catalog::CatalogMod> {
        let list = (0..count)
            .map(|i| {
                json!({"id":i+1,"slug":format!("mod-{i}"),"name":format!("Mod {i}"),
                    "sourceUploadedAt":format!("2026-01-{:02}", 28 - i % 28),
                    "imageUrl": (i < 2).then(|| format!("{ART}{i}"))})
            })
            .collect::<Vec<_>>();
        catalog::parse_list(json!(list)).unwrap()
    }

    fn fetch_list(effects: &[Fetch]) -> Option<(u32, u8)> {
        effects.iter().find_map(|e| match e {
            Fetch::FetchList { request, retries } => Some((*request, *retries)),
            _ => None,
        })
    }

    fn fetched_urls(effects: &[Fetch]) -> Vec<&str> {
        effects
            .iter()
            .filter_map(|e| match e {
                Fetch::FetchArtwork { url, .. } => Some(url.as_str()),
                _ => None,
            })
            .collect()
    }

    fn loading(app: &AppState, url: &str) -> u32 {
        let Artwork::Loading(request) = app.catalog.images[url] else {
            panic!("not loading {url}");
        };
        request
    }

    /// The page is open and a list of `count` mods has arrived.
    fn loaded(count: usize) -> AppState {
        let mut app = AppState::default();
        let (request, _) = fetch_list(&catalog(&mut app, T0, Catalog::Open)).unwrap();
        catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request,
                result: Ok(entries(count)),
            },
        );
        app
    }

    #[test]
    fn refresh_retains_the_last_good_list_until_a_new_response_arrives() {
        let mut list = Query::default();
        assert!(list.stale(T0));
        list.finish(Ok("first"), T0);
        assert!(!list.stale(T0));
        assert!(list.stale(T0 + catalog::QUERY.stale_ms));
        list.finish(Err("offline".into()), T0 + catalog::QUERY.stale_ms);
        assert!(list.failed && list.stale(T0 + catalog::QUERY.stale_ms));
        assert_eq!(list.data, Some("first"));
        list.finish(Ok("second"), T0 + catalog::QUERY.stale_ms);
        assert!(!list.failed && !list.stale(T0 + catalog::QUERY.stale_ms));
        assert_eq!(list.data, Some("second"));
        list.loading = Some(1);
        assert!(!list.stale(u64::MAX), "a read on its way is not stale");
    }

    #[test]
    fn restricts_artwork_origin() {
        assert!(catalog::artwork::allowed(
            "https://api.tuforums.com/cdn/images/mod_icon/id/original"
        ));
        for raw in [
            "https://api.tuforums.com.example.org/img",
            "https://user@api.tuforums.com/img",
            "http://api.tuforums.com/img",
            "https://api.tuforums.com:9000/",
            "not a url",
        ] {
            assert!(!catalog::artwork::allowed(raw), "{raw}");
        }
    }

    #[test]
    fn opening_the_page_reads_the_list_once_and_a_fresh_list_is_kept() {
        let mut app = AppState::default();
        let effects = catalog(&mut app, T0, Catalog::Open);
        assert_eq!(fetch_list(&effects), Some((1, catalog::QUERY.retries)));
        assert_eq!(app.catalog.list.loading, Some(1));
        // Coming back while the read is on its way asks for nothing.
        assert!(fetch_list(&catalog(&mut app, T0, Catalog::Open)).is_none());
        catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request: 1,
                result: Ok(entries(3)),
            },
        );
        assert_eq!(app.catalog.items().len(), 3);
        assert!(!app.catalog.list.failed);
        // Within five minutes the list is reused; after that it is read again.
        catalog(&mut app, T0, Catalog::Close);
        assert!(fetch_list(&catalog(&mut app, T0 + 1000, Catalog::Open)).is_none());
        catalog(&mut app, T0, Catalog::Close);
        let later = T0 + catalog::QUERY.stale_ms;
        assert!(fetch_list(&catalog(&mut app, later, Catalog::Open)).is_some());
    }

    #[test]
    fn a_failed_list_keeps_the_old_one_and_can_be_read_again() {
        let mut app = loaded(3);
        let (request, _) = fetch_list(&catalog(&mut app, T0, Catalog::Refresh)).unwrap();
        catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request,
                result: Err("offline".into()),
            },
        );
        assert!(app.catalog.list.failed);
        assert_eq!(app.catalog.items().len(), 3);
        assert!(fetch_list(&catalog(&mut app, T0, Catalog::Refresh)).is_some());
        assert!(!app.catalog.list.failed, "reading again clears the error");
    }

    #[test]
    fn a_list_that_nobody_waits_for_is_dropped() {
        let mut app = AppState::default();
        catalog(&mut app, T0, Catalog::Open);
        catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request: 99,
                result: Ok(entries(3)),
            },
        );
        assert!(app.catalog.list.data.is_none());
        assert_eq!(app.catalog.list.loading, Some(1));
    }

    #[test]
    fn a_new_list_is_handed_to_mods_for_their_update_badges() {
        let mut app = AppState::default();
        catalog(&mut app, T0, Catalog::Open);
        let items = entries(2);
        let effects = update(
            &mut app,
            Action::Catalog(Catalog::ListLoaded {
                request: 1,
                result: Ok(items.clone()),
            }),
            &env(T0),
        );
        // Mods took the list into its own state, for the update badges.
        assert_eq!(app.mods.catalog.as_ref(), Some(&items));
        assert!(effects.iter().all(|e| !matches!(e, Effect::Mods(_))));
        // An outdated list reaches nobody.
        let effects = update(
            &mut app,
            Action::Catalog(Catalog::ListLoaded {
                request: 7,
                result: Ok(entries(5)),
            }),
            &env(T0),
        );
        assert!(effects.iter().all(|e| !matches!(e, Effect::Mods(_))));
        assert_eq!(app.mods.catalog.as_ref(), Some(&items));
    }

    #[test]
    fn filters_go_back_to_the_first_cards_and_the_top() {
        let mut app = loaded(40);
        let top = app.catalog.scroll_epoch;
        catalog(&mut app, T0, Catalog::ShowMore);
        assert_eq!(app.catalog.browser.limit(), 36);
        catalog(&mut app, T0, Catalog::Search("mod 3".into()));
        assert_eq!(app.catalog.browser.limit(), 18);
        assert_eq!(app.catalog.scroll_epoch, top + 1);
        // The same text again changes nothing.
        catalog(&mut app, T0, Catalog::Search("mod 3".into()));
        assert_eq!(app.catalog.scroll_epoch, top + 1);
        catalog(&mut app, T0, Catalog::SortBy(Sort::Name));
        catalog(&mut app, T0, Catalog::FilterTag(None));
        assert_eq!(app.catalog.scroll_epoch, top + 3);
        catalog(&mut app, T0, Catalog::ClearFilters);
        let filter = app.catalog.browser.filter();
        assert!(filter.search.is_empty() && filter.sort == Sort::Name);
        assert_eq!(app.catalog.scroll_epoch, top + 4);
    }

    #[test]
    fn more_cards_are_shown_only_while_there_are_more() {
        let mut app = loaded(20);
        catalog(&mut app, T0, Catalog::ShowMore);
        assert_eq!(app.catalog.browser.limit(), 36);
        catalog(&mut app, T0, Catalog::ShowMore);
        assert_eq!(app.catalog.browser.limit(), 36, "all 20 are shown");
        // Refreshing starts with the first cards again.
        catalog(&mut app, T0, Catalog::Refresh);
        assert_eq!(app.catalog.browser.limit(), 18);
    }

    #[test]
    fn a_detail_is_read_once_and_forced_again_by_retry() {
        let mut app = loaded(3);
        let effects = catalog(&mut app, T0, Catalog::OpenDetail("mod-1".into()));
        let Some(Fetch::FetchDetail { slug, request, .. }) = effects.first().cloned() else {
            panic!("{effects:?}");
        };
        assert_eq!(slug, "mod-1");
        assert_eq!(app.catalog.browser.selected_id.as_deref(), Some("mod-1"));
        let detail = catalog::parse_detail(
            "mod-1",
            json!({"mod":{"id":2,"slug":"mod-1","name":"Mod 1","version":"1.0",
                "versions":[{"id":1,"version":"1.0"},{"id":2,"version":"0.9"}]}}),
        )
        .unwrap();
        catalog(
            &mut app,
            T0,
            Catalog::DetailLoaded {
                slug: slug.clone(),
                request,
                result: Ok(Box::new(detail)),
            },
        );
        let query = &app.catalog.details["mod-1"];
        assert!(query.data.is_some() && !query.failed && query.loading.is_none());
        // Fresh: opening it again asks for nothing. Retry reads it again.
        assert!(catalog(&mut app, T0, Catalog::OpenDetail("mod-1".into())).is_empty());
        assert_eq!(catalog(&mut app, T0, Catalog::RetryDetail).len(), 1);
        catalog(&mut app, T0, Catalog::PickVersion("2".into()));
        assert_eq!(app.catalog.browser.version_id.as_deref(), Some("2"));
        // Another mod forgets the chosen version.
        catalog(&mut app, T0, Catalog::OpenDetail("mod-2".into()));
        assert!(app.catalog.browser.version_id.is_none());
    }

    #[test]
    fn a_failed_detail_keeps_the_page_and_a_late_answer_is_dropped() {
        let mut app = loaded(3);
        catalog(&mut app, T0, Catalog::OpenDetail("mod-0".into()));
        let request = app.catalog.details["mod-0"].loading.unwrap();
        catalog(
            &mut app,
            T0,
            Catalog::DetailLoaded {
                slug: "mod-0".into(),
                request,
                result: Err("offline".into()),
            },
        );
        assert!(app.catalog.details["mod-0"].failed);
        let retry = catalog(&mut app, T0, Catalog::RetryDetail);
        assert_eq!(retry.len(), 1);
        assert!(!app.catalog.details["mod-0"].failed);
        // The first request's answer comes late, after retry asked again.
        catalog(
            &mut app,
            T0,
            Catalog::DetailLoaded {
                slug: "mod-0".into(),
                request,
                result: Err("late".into()),
            },
        );
        assert!(!app.catalog.details["mod-0"].failed);
        assert!(app.catalog.details["mod-0"].loading.is_some());
    }

    #[test]
    fn a_new_list_drops_what_it_no_longer_has() {
        let mut app = loaded(3);
        catalog(&mut app, T0, Catalog::OpenDetail("mod-2".into()));
        assert!(app.catalog.details.contains_key("mod-2"));
        let (request, _) = fetch_list(&catalog(&mut app, T0, Catalog::Refresh)).unwrap();
        catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request,
                result: Ok(entries(2)),
            },
        );
        assert!(!app.catalog.details.contains_key("mod-2"));
        assert!(
            app.catalog.browser.selected_id.is_none(),
            "back on the list"
        );
    }

    #[test]
    fn pictures_are_asked_for_once_and_only_while_the_page_is_open() {
        let mut app = AppState::default();
        let (request, _) = fetch_list(&catalog(&mut app, T0, Catalog::Open)).unwrap();
        // The page is closed again before the list arrives.
        catalog(&mut app, T0, Catalog::Close);
        let effects = catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request,
                result: Ok(entries(3)),
            },
        );
        assert!(fetched_urls(&effects).is_empty() && app.catalog.images.is_empty());
        let effects = catalog(&mut app, T0, Catalog::Open);
        assert_eq!(
            fetched_urls(&effects),
            [format!("{ART}0"), format!("{ART}1")]
        );
        // Nothing asks twice.
        assert!(fetched_urls(&catalog(&mut app, T0, Catalog::ShowMore)).is_empty());
        // A card from the first batch only: the others' pictures are not asked for.
        assert!(matches!(
            app.catalog.images[&format!("{ART}0")],
            Artwork::Loading(_)
        ));
    }

    #[test]
    fn a_picture_goes_from_loading_to_decoding_to_shown_or_failed() {
        let mut app = loaded(3);
        let (a, b) = (format!("{ART}0"), format!("{ART}1"));
        let (first, second) = (loading(&app, &a), loading(&app, &b));
        let bytes: Arc<[u8]> = Arc::from(vec![1u8, 2, 3]);
        let effects = catalog(
            &mut app,
            T0,
            Catalog::ArtworkLoaded {
                url: a.clone(),
                request: first,
                result: Ok(bytes),
            },
        );
        assert!(
            matches!(effects.as_slice(), [Fetch::DecodeArtwork {request, bytes, ..}] if *request == first && bytes.as_ref() == [1,2,3])
        );
        catalog(
            &mut app,
            T0,
            Catalog::ArtworkLoaded {
                url: b.clone(),
                request: second,
                result: Err("offline".into()),
            },
        );
        assert_eq!(app.catalog.images[&a], Artwork::Decoding(first));
        assert!(matches!(app.catalog.images[&b], Artwork::Failed));
        // The view could not decode a picture it was given: it is Failed, not asked for again.
        catalog(
            &mut app,
            T0,
            Catalog::ArtworkDecoded {
                url: a.clone(),
                request: first,
                ok: false,
            },
        );
        assert!(matches!(app.catalog.images[&a], Artwork::Failed));
        // A picture nobody asked for is ignored.
        catalog(
            &mut app,
            T0,
            Catalog::ArtworkLoaded {
                url: "https://api.tuforums.com/other".into(),
                request: first,
                result: Ok(Arc::from(vec![0u8])),
            },
        );
        assert!(
            !app.catalog
                .images
                .contains_key("https://api.tuforums.com/other")
        );
    }

    #[test]
    fn returning_to_the_same_url_cannot_revive_an_old_download_or_decode() {
        let mut app = loaded(3);
        let (a, b) = (format!("{ART}0"), format!("{ART}1"));
        let (decoding, downloading) = (loading(&app, &a), loading(&app, &b));
        let downloaded = |url: &str, request| Catalog::ArtworkLoaded {
            url: url.into(),
            request,
            result: Ok(Arc::from([42])),
        };
        catalog(&mut app, T0, downloaded(&a, decoding));
        catalog(&mut app, T0, Catalog::Close);
        assert!(app.catalog.images.is_empty());
        assert_eq!(
            fetched_urls(&catalog(&mut app, T0, Catalog::Open)),
            [a.as_str(), b.as_str()]
        );
        let (first, second) = (loading(&app, &a), loading(&app, &b));
        assert!(catalog(&mut app, T0, downloaded(&b, downloading)).is_empty());
        assert_eq!(loading(&app, &b), second);
        catalog(&mut app, T0, downloaded(&a, first));
        let decoded = |request| Catalog::ArtworkDecoded {
            url: a.clone(),
            request,
            ok: true,
        };
        catalog(&mut app, T0, decoded(decoding));
        assert_eq!(app.catalog.images[&a], Artwork::Decoding(first));
        catalog(&mut app, T0, decoded(first));
        assert_eq!(app.catalog.images[&a], Artwork::Shown);
    }

    #[test]
    fn artwork_follows_the_viewport_and_never_queues_the_whole_list() {
        let mut app = AppState::default();
        let (request, _) = fetch_list(&catalog(&mut app, T0, Catalog::Open)).unwrap();
        let mut items = entries(360);
        for (i, m) in items.iter_mut().enumerate() {
            m.image_url = Some(format!("{ART}{i}"));
        }
        let initial = catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request,
                result: Ok(items),
            },
        );
        assert_eq!(fetched_urls(&initial).len(), 4);
        for _ in 1..20 {
            assert!(catalog(&mut app, T0, Catalog::ShowMore).is_empty());
        }
        // Draining the queue fills only the neighborhood of the current rows.
        for start in [0, 90, 180, 354, 0] {
            catalog(&mut app, T0, Catalog::VisibleCards(start..start + 6));
            loop {
                assert!(app.catalog.images.len() <= catalog::BATCH_SIZE);
                let pending: Vec<_> = app
                    .catalog
                    .images
                    .iter()
                    .filter_map(|(url, art)| {
                        if let Artwork::Loading(request) = art {
                            Some((url.clone(), *request))
                        } else {
                            None
                        }
                    })
                    .collect();
                assert!(pending.len() <= 4);
                let Some((url, request)) = pending.into_iter().next() else {
                    break;
                };
                let effects = catalog(
                    &mut app,
                    T0,
                    Catalog::ArtworkLoaded {
                        url: url.clone(),
                        request,
                        result: Ok(Arc::from([1])),
                    },
                );
                assert!(
                    fetched_urls(&effects).is_empty(),
                    "decoding still occupies a slot"
                );
                catalog(
                    &mut app,
                    T0,
                    Catalog::ArtworkDecoded {
                        url,
                        request,
                        ok: true,
                    },
                );
            }
            for i in start..start + 6 {
                assert_eq!(app.catalog.images[&format!("{ART}{i}")], Artwork::Shown);
            }
        }
        catalog(&mut app, T0, Catalog::Search("nothing matches".into()));
        assert!(app.catalog.images.is_empty());
        assert!(app.catalog.filtered().is_empty());
        assert_eq!(
            fetched_urls(&catalog(&mut app, T0, Catalog::ClearFilters)).len(),
            4
        );
    }

    #[test]
    fn failed_pictures_are_asked_for_again_only_after_the_list_is_read_again() {
        let mut app = loaded(3);
        let a = format!("{ART}0");
        let request = loading(&app, &a);
        catalog(
            &mut app,
            T0,
            Catalog::ArtworkLoaded {
                url: a.clone(),
                request,
                result: Err("offline".into()),
            },
        );
        assert!(fetched_urls(&catalog(&mut app, T0, Catalog::ShowMore)).is_empty());
        let (request, _) = fetch_list(&catalog(&mut app, T0, Catalog::Refresh)).unwrap();
        let effects = catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request,
                result: Ok(entries(3)),
            },
        );
        assert_eq!(fetched_urls(&effects), [a.as_str()]);
    }

    #[test]
    fn only_the_https_artwork_of_the_tuf_host_is_fetched() {
        let mut app = AppState::default();
        catalog(&mut app, T0, Catalog::Open);
        let list = catalog::parse_list(json!([
            {"id":1,"slug":"a","name":"A","imageUrl":"https://example.com/a.png"},
            {"id":2,"slug":"b","name":"B","imageUrl":"https://api.tuforums.com/b.png"}
        ]))
        .unwrap();
        let effects = catalog(
            &mut app,
            T0,
            Catalog::ListLoaded {
                request: 1,
                result: Ok(list),
            },
        );
        assert_eq!(fetched_urls(&effects), ["https://api.tuforums.com/b.png"]);
    }

    #[test]
    fn the_opened_mods_picture_comes_from_its_detail() {
        let mut app = loaded(3);
        catalog(&mut app, T0, Catalog::OpenDetail("mod-2".into()));
        let request = app.catalog.details["mod-2"].loading.unwrap();
        let detail = catalog::parse_detail(
            "mod-2",
            json!({"mod":{"id":3,"slug":"mod-2","name":"Mod 2","version":"1.0",
                "imageUrl":"https://api.tuforums.com/detail.png"}}),
        )
        .unwrap();
        let effects = catalog(
            &mut app,
            T0,
            Catalog::DetailLoaded {
                slug: "mod-2".into(),
                request,
                result: Ok(Box::new(detail)),
            },
        );
        assert_eq!(
            fetched_urls(&effects),
            ["https://api.tuforums.com/detail.png"]
        );
    }

    #[test]
    fn a_release_to_download_is_the_item_at_the_chosen_version() {
        let mut app = loaded(2);
        let url = catalog::download_url("mod-1", Some("0.9"));
        let release = app.catalog.release("mod-1", "0.9", &url).unwrap();
        assert_eq!(
            (
                release.id.as_str(),
                release.version.as_str(),
                release.url.as_str()
            ),
            ("mod-1", "0.9", url.as_str())
        );
        assert!(app.catalog.release("missing", "1", "u").is_none());
        // Mods is asked through its own action; the catalog does not touch its state.
        let effects = update(
            &mut app,
            Action::Mods(mods::action::Action::DownloadFromCatalog {
                slug: "mod-1".into(),
                version: "0.9".into(),
                url,
            }),
            &env(T0),
        );
        // Mods handles it itself; with no game detected it starts nothing (its own tests start
        // the download), and the catalog state is untouched.
        assert!(effects.is_empty());
    }
}
