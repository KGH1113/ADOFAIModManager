//! The TUF forums API: the mod list, one mod's details and release history, the download
//! address, artwork, and the download of a mod's ZIP.
use crate::{
    github,
    net::{
        download::{Fetched, NOT_ZIP, download_once},
        http::{MAX_SMALL, client, https_url, read_small, retry},
    },
};
use std::sync::LazyLock;
use tempfile::TempPath;
use tokio::sync::Semaphore;

pub const CATALOG_URL: &str = "https://api.tuforums.com/v2/mods";

fn platform_download_url(raw: &str, platform: &str) -> Result<reqwest::Url, String> {
    let mut url = https_url(raw)?;
    let parts: Vec<_> = url
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let is_tuf_download = url.host_str() == Some("api.tuforums.com")
        && url.port().is_none()
        && matches!(parts.len(), 4 | 5)
        && parts[0] == "v2"
        && parts[1] == "mods"
        && parts.last() == Some(&"download");
    if is_tuf_download {
        if !matches!(platform, "windows" | "macos" | "linux") {
            return Err("TUF mod downloads require Windows, macOS, or Linux.".into());
        }
        // Always target this machine, including links with a stale platform query.
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| key != "platform")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        url.set_query(None);
        url.query_pairs_mut()
            .extend_pairs(pairs)
            .append_pair("platform", platform);
    }
    Ok(url)
}

#[derive(serde::Deserialize)]
struct CatalogPage {
    mods: Vec<serde_json::Value>,
    offset: usize,
    #[serde(rename = "hasMore")]
    has_more: bool,
}

fn parse_catalog_page(data: &[u8], expected_offset: usize) -> Result<CatalogPage, String> {
    let page: CatalogPage =
        serde_json::from_slice(data).map_err(|_| "Catalog response is invalid.")?;
    if page.offset != expected_offset || (page.has_more && page.mods.is_empty()) {
        return Err("Catalog pagination did not advance.".into());
    }
    Ok(page)
}

pub async fn catalog() -> Result<serde_json::Value, String> {
    let client = client()?;
    let mut mods = Vec::new();
    let mut offset = 0usize;
    let mut total_bytes = 0usize;
    loop {
        let data = retry(|| {
            read_small(
                client
                    .get(CATALOG_URL)
                    .query(&[("limit", 100), ("offset", offset)]),
                MAX_SMALL - total_bytes,
            )
        })
        .await?;
        total_bytes += data.len();
        let page = parse_catalog_page(&data, offset)?;
        offset += page.mods.len();
        mods.extend(page.mods);
        if !page.has_more {
            break;
        }
    }
    Ok(serde_json::Value::Array(mods))
}

fn catalog_detail_url(slug: &str) -> Result<reqwest::Url, String> {
    if slug.is_empty()
        || slug.len() > 256
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err("Invalid catalog mod identifier.".into());
    }
    let mut url = https_url(CATALOG_URL)?;
    url.path_segments_mut()
        .map_err(|_| "Invalid catalog URL.")?
        .push(slug);
    Ok(url)
}

pub async fn catalog_details(slug: &str) -> Result<serde_json::Value, String> {
    let client = client()?;
    let url = catalog_detail_url(slug)?;
    let data = retry(|| read_small(client.get(url.clone()), MAX_SMALL)).await?;
    serde_json::from_slice(&data).map_err(|_| "Catalog detail response is invalid.".into())
}

pub async fn download(url: &str) -> Result<TempPath, String> {
    let platform = std::env::consts::OS;
    let url = platform_download_url(url, platform)?;
    download_from(&client()?, url, platform).await
}

async fn download_from(
    client: &reqwest::Client,
    url: reqwest::Url,
    platform: &str,
) -> Result<TempPath, String> {
    let release = match retry(|| download_once(client, url.clone(), github::release_api)).await? {
        Fetched::Archive(path) => return Ok(path),
        Fetched::Page(release) => release,
    };
    // Some TUF entries point at a GitHub release page instead of a file.
    let asset = retry(|| github::release_asset(client, release.clone(), platform)).await?;
    match retry(|| download_once(client, asset.clone(), github::release_api)).await? {
        Fetched::Archive(path) => Ok(path),
        Fetched::Page(_) => Err(NOT_ZIP.into()),
    }
}

/// At most four pictures are downloaded at a time.
pub async fn image(url: &str) -> Result<Vec<u8>, String> {
    static LIMIT: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(4));
    let _permit = LIMIT.acquire().await.map_err(|e| e.to_string())?;
    let url = https_url(url)?;
    let client = client()?;
    retry(|| read_small(client.get(url.clone()), MAX_SMALL)).await
}
pub fn download_url(slug: &str, version: &str) -> Result<String, String> {
    let mut url = catalog_detail_url(slug)?;
    {
        let mut path = url.path_segments_mut().map_err(|_| "Invalid path")?;
        if !version.is_empty() {
            path.push(version);
        }
        path.push("download");
    }
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{download::is_zip, http::testing::*};

    #[test]
    fn detail_urls_stay_within_the_public_mod_endpoint() {
        assert_eq!(
            catalog_detail_url("enhanced-countdown").unwrap().as_str(),
            "https://api.tuforums.com/v2/mods/enhanced-countdown"
        );
        for slug in [
            "",
            "..",
            "../tags",
            "mod/download",
            "mod?secret=x",
            "mod#fragment",
            "https://example.com",
        ] {
            assert!(catalog_detail_url(slug).is_err());
        }
    }

    #[test]
    fn tuf_downloads_target_the_current_platform_and_preserve_other_query_values() {
        for platform in ["windows", "macos", "linux"] {
            for path in ["mod/download", "mod/1.0%20beta/download"] {
                let url = platform_download_url(
                    &format!("{CATALOG_URL}/{path}?platform=windows&other=a%20b&platform=linux"),
                    platform,
                )
                .unwrap();
                let pairs: Vec<_> = url.query_pairs().collect();
                assert_eq!(pairs.iter().filter(|(key, _)| key == "platform").count(), 1);
                assert!(
                    pairs
                        .iter()
                        .any(|(key, value)| key == "platform" && value == platform)
                );
                assert!(
                    pairs
                        .iter()
                        .any(|(key, value)| key == "other" && value == "a b")
                );
                assert!(url.path().ends_with(path));
            }
        }
        assert!(platform_download_url(&format!("{CATALOG_URL}/mod/download"), "android").is_err());
        assert!(
            platform_download_url("http://api.tuforums.com/v2/mods/mod/download", "macos").is_err()
        );
    }

    #[test]
    fn platform_queries_do_not_change_direct_assets_or_unrelated_endpoints() {
        for raw in [
            "https://github.com/org/repo/releases/download/v1/mod.zip?token=x",
            "https://example.com/v2/mods/mod/download",
            "https://api.tuforums.com/v2/mods",
            "https://api.tuforums.com/v2/mods/mod",
            "https://api.tuforums.com:8443/v2/mods/mod/download",
        ] {
            assert_eq!(
                platform_download_url(raw, "macos").unwrap(),
                https_url(raw).unwrap()
            );
        }
    }

    #[test]
    fn parses_tuf_pages_and_rejects_stalled_or_malformed_pagination() {
        let first = parse_catalog_page(
            br#"{"mods":[{"id":1,"slug":"a"}],"offset":0,"hasMore":true}"#,
            0,
        )
        .unwrap();
        let last = parse_catalog_page(
            br#"{"mods":[{"id":2,"slug":"b"}],"offset":1,"hasMore":false}"#,
            first.mods.len(),
        )
        .unwrap();
        assert!(first.has_more);
        assert!(!last.has_more);
        let mods: Vec<_> = first.mods.into_iter().chain(last.mods).collect();
        assert_eq!(mods.len(), 2);
        assert_eq!(mods[1]["slug"], "b");
        assert!(parse_catalog_page(br#"{"mods":[],"offset":0,"hasMore":true}"#, 0).is_err());
        assert!(parse_catalog_page(br#"{"mods":[],"offset":0,"hasMore":false}"#, 100).is_err());
        assert!(parse_catalog_page(br#"{"mods":[],"offset":0}"#, 0).is_err());
    }

    #[tokio::test]
    #[ignore = "requires the live public TUF API"]
    async fn live_tuf_catalog_contains_recommendations() {
        let data = catalog().await.unwrap();
        let mods = data.as_array().unwrap();
        for slug in ["jalib", "jrp", "pacl2", "youtubestream"] {
            assert!(mods.iter().any(|m| m["slug"] == slug));
        }
        let slugs: std::collections::HashSet<_> =
            mods.iter().map(|m| m["slug"].as_str().unwrap()).collect();
        assert_eq!(mods.len(), slugs.len());
        println!("Fetched {} unique TUF mods across all pages", mods.len());
    }

    #[tokio::test]
    #[ignore = "requires the live public TUF API"]
    async fn live_tuf_details_include_historical_releases() {
        let data = catalog_details("keyboardchatterblocker").await.unwrap();
        let item = &data["mod"];
        assert_eq!(item["slug"], "keyboardchatterblocker");
        let versions = item["versions"].as_array().unwrap();
        assert!(versions.iter().any(|version| version["version"] == "0.1.2"));
        assert!(versions.len() > 1);
    }

    #[tokio::test]
    #[ignore = "downloads a mod from the live public TUF API"]
    async fn live_tuf_download_returns_zip() {
        let archive = download("https://api.tuforums.com/v2/mods/youtubestream/download")
            .await
            .unwrap();
        let data = tokio::fs::read(&archive).await.unwrap();
        assert!(data.len() > 4 && is_zip(&data[..4]));
        println!("Downloaded {} bytes through the TUF endpoint", data.len());
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "downloads official ZIPs and requires the published macOS engine"]
    async fn official_downloads_pass_native_engine_inspection() {
        use std::process::Stdio;
        use tokio::{io::AsyncWriteExt, process::Command};

        let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let rid = if cfg!(target_arch = "x86_64") {
            "osx-x64"
        } else {
            "osx-arm64"
        };
        let engine = repository.join(format!("build/engine-{rid}/UMMInstallerEngine"));
        let fixture = tempfile::tempdir().unwrap();
        let game = fixture.path().join("ADanceOfFireAndIce.app");
        let managed = game.join("Contents/Resources/Data/Managed");
        std::fs::create_dir_all(&managed).unwrap();
        for name in ["UnityEngine.CoreModule.dll", "Assembly-CSharp.dll"] {
            std::fs::copy(
                repository.join("resources/UMMPayload/UnityModManager.dll"),
                managed.join(name),
            )
            .unwrap();
        }
        for (url, identifier) in [
            (
                "https://github.com/Jongye0l/JALib/releases/download/v1.0.0.45/JALib.zip",
                "JALib",
            ),
            (
                "https://github.com/Jongye0l/JipperResourcePack/releases/download/v1.5.2.0/JipperResourcePack.zip",
                "JipperResourcePack",
            ),
        ] {
            let archive = download(url).await.unwrap();
            let request = serde_json::json!({
                "action": "inspectmod", "gamePath": game, "zipPath": archive.to_path_buf(),
            });
            let mut child = Command::new(&engine)
                .env("ADOFAI_MOD_MANAGER_DATA", fixture.path().join("app-data"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut input = child.stdin.take().unwrap();
            input
                .write_all(request.to_string().as_bytes())
                .await
                .unwrap();
            drop(input);
            let output = child.wait_with_output().await.unwrap();
            let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(output.status.success(), "{response}");
            assert_eq!(response["modInspection"]["id"], identifier, "{response}");
            assert!(response["ok"].as_bool().unwrap());
            println!("Official {identifier} download passed native ZIP inspection");
        }
        assert!(!fixture.path().join("Mods").exists());
    }

    #[tokio::test]
    async fn downloads_retry_dropped_connections_and_server_errors() {
        let (url, accepted) = serve(vec![None, Some(UNAVAILABLE_REPLY), Some(ZIP_REPLY)]);
        let archive = download_from(&reqwest::Client::new(), url, "windows")
            .await
            .unwrap();
        assert_eq!(std::fs::read(&archive).unwrap(), b"PK\x03\x04data");
        assert_eq!(accepted.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn downloads_report_the_underlying_cause_after_the_last_attempt() {
        let (url, accepted) = serve(vec![None, None, None]);
        let error = download_from(&reqwest::Client::new(), url, "windows")
            .await
            .unwrap_err();
        assert!(error.starts_with("Failed after 3 attempts: "), "{error}");
        assert!(
            error.contains("connection closed before message completed"),
            "{error}"
        );
        assert_eq!(accepted.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn downloads_do_not_retry_permanent_failures() {
        // A retry would receive the ZIP and succeed.
        let (url, accepted) = serve(vec![Some(NOT_FOUND_REPLY), Some(ZIP_REPLY)]);
        let error = download_from(&reqwest::Client::new(), url, "windows")
            .await
            .unwrap_err();
        assert!(error.contains("404 Not Found"), "{error}");
        assert!(!error.contains("attempts"), "{error}");
        assert_eq!(accepted.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    #[ignore = "downloads a mod from the live public TUF and GitHub APIs"]
    async fn live_tuf_release_page_download_returns_the_platform_zip() {
        // TUF redirects this version to its GitHub release page, not a file.
        let archive = download("https://api.tuforums.com/v2/mods/tufhelper/3.2.0/download")
            .await
            .unwrap();
        let data = tokio::fs::read(&archive).await.unwrap();
        assert!(data.len() > 4 && is_zip(&data[..4]));
        println!(
            "Downloaded {} bytes through a GitHub release page",
            data.len()
        );
    }
}
