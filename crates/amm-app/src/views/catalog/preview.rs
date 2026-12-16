//! Debug-only fixtures matching the native screenshot matrix in screens.md.
use super::*;
use amm_domain::{
    Action,
    catalog::action::Action as CatalogAction,
    engine::{InstalledMod, LaunchState},
    onboarding::Recommendation,
};
use serde_json::json;
const VERSIONS: [&str; 11] = [
    "1.0.0.45 beta45",
    "1.5.2.0",
    "0.1.3",
    "0.1.9",
    "3.1.1",
    "0.2.3",
    "1.2.2.0",
    "1.0.5",
    "1.7.0",
    "0.4.1",
    "1.6.0",
];

pub(crate) fn name() -> Option<String> {
    std::env::var("AMM_PREVIEW")
        .ok()
        .filter(|p| matches!(p.split_once('-'), Some(("50" | "51" | "52", _))))
}

pub(super) fn downloading() -> Option<&'static str> {
    match name().as_deref() {
        Some("50-progress") => Some("jalib"),
        Some("51-progress") => Some(Recommendation::Chatter.info().slug),
        _ => None,
    }
}

pub(crate) fn init(s: &mut Shell, cx: &mut Context<Shell>) {
    let Some(p) = name() else { return };
    s.preview = true;
    s.page = crate::pages::Page::Catalog;
    s.app.catalog.open = true;
    let installed = |key: Recommendation, v: &str| {
        let m = key.info();
        InstalledMod {
            id: m.installed_id.into(),
            name: m.name.into(),
            version: v.into(),
            path: format!("/Preview/{}", m.slug),
            status: "installed".into(),
            installed: true,
            enabled: true,
            manager_version: None,
            home_page: None,
            requirements: vec![],
        }
    };
    if let Some(status) = s.app.game.status.as_mut() {
        if let Some(launch) = status.launch.as_mut() {
            launch.state = LaunchState::Set;
        }
        status.detected = p != "52-detail-missing";
        status.game_running = p == "52-detail-running";
        status.mods = vec![
            installed(Recommendation::Chatter, "0.1.1"),
            installed(Recommendation::Jrp, "1.5.2.0"),
        ];
    }
    s.sync_installation();
    if p == "52-list-hold" || p == "52-list-error" {
        s.app.catalog.list.failed = p == "52-list-error";
        return;
    }
    list(s, cx);
    if downloading().is_some() {
        s.busy = Some("catalog.downloading");
    }
    if p.starts_with("51-") || p.starts_with("52-") {
        let id = Recommendation::Chatter.info().slug;
        s.app.catalog.browser.select(Some(id.into()));
        s.view.catalog.title = Some(cx.focus_handle());
        detail(s, id, &p);
        if p == "51-confirm" {
            let item = s.app.catalog.details[id]
                .data
                .as_ref()
                .unwrap()
                .download(s.app.catalog.browser.version_id.as_deref())
                .unwrap();
            let download = mods::action::Action::DownloadFromCatalog {
                slug: item.id,
                version: item.version,
                url: item.url,
            };
            s.dispatch(Action::Mods(download), cx);
        }
    } else if p == "50-search" || p == "50-empty" {
        let search = if p == "50-search" {
            "keyboard"
        } else {
            "no-match"
        };
        s.dispatch(Action::Catalog(CatalogAction::Search(search.into())), cx);
    }
}

/// The list arrives as the real answer would: through `update`, so Mods gets it too.
pub(super) fn list(s: &mut Shell, cx: &mut Context<Shell>) {
    let data = Recommendation::ALL
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            let m = key.info();
            let tag = if i == 0 {
                json!({"id":6,"name":"Dependency"})
            } else {
                json!({"id":2,"name":"Quality Of Life"})
            };
            json!({
                "id":i+1, "name":m.name, "slug":m.slug, "description":m.name,
                "version":VERSIONS[i], "creatorUsername":"Preview",
                "sourceUploadedAt":"2026-09-21T00:00:00Z", "likes":3+i,
                "downloadCount":119+i*17, "tags":[tag], "isPinned":i<3
            })
        })
        .collect();
    let items = catalog::parse_list(serde_json::Value::Array(data)).unwrap();
    s.dispatch(Action::Catalog(CatalogAction::Refresh), cx);
    let request = s.app.catalog.list.loading.unwrap_or_default();
    let loaded = CatalogAction::ListLoaded {
        request,
        result: Ok(items),
    };
    s.dispatch(Action::Catalog(loaded), cx);
}

pub(super) fn detail(s: &mut Shell, id: &str, p: &str) {
    let failed = p == "52-detail-error";
    s.app.catalog.details.entry(id.into()).or_default().failed = failed;
    if failed || p == "52-detail-hold" {
        return;
    }
    let item = s
        .app
        .catalog
        .items()
        .iter()
        .find(|m| m.id == id)
        .unwrap()
        .clone();
    let mut versions = vec![item.version.clone()];
    if id == Recommendation::Chatter.info().slug {
        versions.extend(["0.1.2".into(), "0.1.1".into()]);
    }
    if p == "52-detail-empty" {
        versions.clear();
    }
    let versions = versions
        .into_iter()
        .enumerate()
        .map(|(i, v)| catalog::Version {
            id: v.clone(),
            url: catalog::download_url(id, Some(&v)),
            notes: if i == 0 {
                "Latest release".into()
            } else {
                format!("Release {v}")
            },
            version: v,
            released_at: item.uploaded_at - 86400000 * i as i64,
            source: "hosted".into(),
            project_url: None,
        })
        .collect();
    let detail = Detail {
        latest_version: item.version.clone(),
        item,
        versions,
    };
    s.app
        .catalog
        .details
        .entry(id.into())
        .or_default()
        .finish(Ok(detail), 0);
    s.app.catalog.browser.version_id = match p {
        "51-historical" | "51-progress" | "51-confirm" => Some("0.1.2".into()),
        "52-detail-installed" => Some("0.1.1".into()),
        _ => None,
    }
}
