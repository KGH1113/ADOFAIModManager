//! Scenes of the catalog (`50-*` list, `51-*` detail and download, `52-*` states). They fill
//! `app.catalog` the way the answers would: the list goes through `update`, so Mods gets it too.
use super::{Profile, Scene, mods::catalog_confirmation, settle};
use amm_domain::{
    Action, AppState, Page,
    catalog::{self, Detail, action::Action as CatalogAction},
    engine::{InstalledMod, LaunchState},
    mods::imports::Download,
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

/// The catalog scene `AMM_PREVIEW` names.
pub fn name(preview: &str) -> Option<String> {
    matches!(preview.split_once('-'), Some(("50" | "51" | "52", _))).then(|| preview.to_owned())
}

/// The mod whose download a `*-progress` scene shows.
fn downloading(p: &str) -> Option<&'static str> {
    match p {
        "50-progress" => Some("jalib"),
        "51-progress" => Some(Recommendation::Chatter.info().slug),
        _ => None,
    }
}

pub fn init(scene: &mut Scene, profile: &Profile, p: &str) {
    let app = &mut scene.app;
    app.ui.page = Page::Catalog;
    app.catalog.open = true;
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
    if let Some(status) = app.game.status.as_mut() {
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
    app.game.resync();
    if p == "52-list-hold" || p == "52-list-error" {
        app.catalog.list.failed = p == "52-list-error";
        return;
    }
    list(app);
    if let Some(slug) = downloading(p) {
        // The row of a download in progress: the same state a real download would leave.
        app.mods.imports.download = Some(Download {
            id: slug.into(),
            request_id: "preview".into(),
        });
        app.ui.busy = Some("catalog.downloading");
    }
    if p.starts_with("51-") || p.starts_with("52-") {
        let id = Recommendation::Chatter.info().slug;
        app.catalog.browser.select(Some(id.into()));
        scene.seed.catalog_title_focus = true;
        detail(app, id, p);
        if p == "51-confirm" {
            let item = app.catalog.details[id]
                .data
                .as_ref()
                .unwrap()
                .download(app.catalog.browser.version_id.as_deref())
                .unwrap();
            // As the store would answer a click on the download button.
            if !app.locked() && app.game.detected() && !app.game.game_running() {
                let fallback = app
                    .game
                    .app_path()
                    .or(profile.prefs.game_path.as_deref())
                    .map(str::to_owned);
                catalog_confirmation(app, fallback.as_deref(), &item);
            }
        }
    } else if p == "50-search" || p == "50-empty" {
        let search = if p == "50-search" {
            "keyboard"
        } else {
            "no-match"
        };
        settle(app, Action::Catalog(CatalogAction::Search(search.into())));
    }
}

/// The list arrives as the real answer would: through `update`, so Mods gets it too.
fn list(app: &mut AppState) {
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
    settle(app, Action::Catalog(CatalogAction::Refresh));
    let request = app.catalog.list.loading.unwrap_or_default();
    let loaded = CatalogAction::ListLoaded {
        request,
        result: Ok(items),
    };
    settle(app, Action::Catalog(loaded));
}

fn detail(app: &mut AppState, id: &str, p: &str) {
    let failed = p == "52-detail-error";
    app.catalog.details.entry(id.into()).or_default().failed = failed;
    if failed || p == "52-detail-hold" {
        return;
    }
    let item = app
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
    app.catalog
        .details
        .entry(id.into())
        .or_default()
        .finish(Ok(detail), 0);
    app.catalog.browser.version_id = match p {
        "51-historical" | "51-progress" | "51-confirm" => Some("0.1.2".into()),
        "52-detail-installed" => Some("0.1.1".into()),
        _ => None,
    }
}
