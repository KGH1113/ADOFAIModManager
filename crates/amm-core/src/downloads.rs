use std::{collections::HashMap, future::Future, time::Duration};
use tempfile::{Builder, TempPath};
use tokio::{io::AsyncWriteExt, sync::Mutex};
use tokio_util::sync::CancellationToken;

pub const CATALOG_URL: &str = "https://api.tuforums.com/v2/mods";
const MAX_ZIP: u64 = 512 * 1024 * 1024;
const MAX_CATALOG: usize = 8 * 1024 * 1024;
const ATTEMPTS: u32 = 3;

#[derive(Default)]
pub struct Downloads {
    pub files: Mutex<HashMap<String, TempPath>>,
    pub pending: std::sync::Mutex<HashMap<String, CancellationToken>>,
}

pub fn https_url(raw: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(raw).map_err(|_| "Invalid download link")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Only HTTPS links without credentials are supported.".into());
    }
    Ok(url)
}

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

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(120))
        .user_agent("ADOFAIModManager/0.3.2")
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())
}

/// Why one attempt at a request failed.
enum Failure {
    /// The connection dropped, timed out, or the server was briefly unavailable.
    Retry(String),
    /// Trying again would fail the same way.
    Fatal(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Fatal(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Self::Fatal(message.into())
    }
}

/// reqwest's message stops at "error sending request for url (...)"; its
/// sources say what actually happened, such as a reset connection.
fn describe(error: &reqwest::Error) -> String {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        let text = cause.to_string();
        if !message.contains(&text) {
            message.push_str(": ");
            message.push_str(&text);
        }
        source = cause.source();
    }
    message
}

fn classify(error: reqwest::Error) -> Failure {
    let transient = error.is_connect()
        || error.is_timeout()
        || error.is_request()
        || error.is_body()
        || error.status().is_some_and(|status| {
            status.is_server_error()
                || status == reqwest::StatusCode::REQUEST_TIMEOUT
                || status == reqwest::StatusCode::TOO_MANY_REQUESTS
        });
    let message = describe(&error);
    if transient {
        Failure::Retry(message)
    } else {
        Failure::Fatal(message)
    }
}

/// Runs `attempt` up to `ATTEMPTS` times, waiting 0.4 s and then 0.8 s after
/// failures that may clear up on their own. Some networks reset a share of
/// connections to GitHub, so one bad handshake should not end a download.
async fn retry<T, F, Fut>(mut attempt: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, Failure>>,
{
    let mut tries = 0;
    loop {
        tries += 1;
        match attempt().await {
            Ok(value) => return Ok(value),
            Err(Failure::Fatal(message)) => return Err(message),
            Err(Failure::Retry(message)) if tries == ATTEMPTS => {
                return Err(format!("Failed after {ATTEMPTS} attempts: {message}"));
            }
            Err(Failure::Retry(_)) => {
                tokio::time::sleep(Duration::from_millis(400 << (tries - 1))).await;
            }
        }
    }
}

/// Reads a small JSON response, so one request is one retryable attempt.
async fn read_catalog(request: reqwest::RequestBuilder, limit: usize) -> Result<Vec<u8>, Failure> {
    let response = request
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(classify)?;
    read_limited(response, limit).await
}

async fn read_limited(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, Failure> {
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(classify)? {
        if data.len() + chunk.len() > limit {
            return Err("The server response is too large.".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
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
            read_catalog(
                client
                    .get(CATALOG_URL)
                    .query(&[("limit", 100), ("offset", offset)]),
                MAX_CATALOG - total_bytes,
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
    let data = retry(|| read_catalog(client.get(url.clone()), MAX_CATALOG)).await?;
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
    let release = match retry(|| download_once(client, url.clone())).await? {
        Fetched::Archive(path) => return Ok(path),
        Fetched::Release(release) => release,
    };
    // Some TUF entries point at a GitHub release page instead of a file.
    let asset = retry(|| release_asset(client, release.clone(), platform)).await?;
    match retry(|| download_once(client, asset.clone())).await? {
        Fetched::Archive(path) => Ok(path),
        Fetched::Release(_) => Err(NOT_ZIP.into()),
    }
}

const NOT_ZIP: &str = "This link did not return a ZIP archive. Open the website instead.";

/// What one request to a download link produced.
enum Fetched {
    Archive(TempPath),
    /// A GitHub release page, as the API address that lists its files.
    Release(reqwest::Url),
}

/// Maps `https://github.com/{owner}/{repo}/releases/tag/{tag}` to the GitHub
/// API address for that release. Other pages, such as a repository root or the
/// release list, do not name one version and are left alone.
fn github_release_api(url: &reqwest::Url) -> Option<reqwest::Url> {
    if url.host_str() != Some("github.com") || url.port().is_some() {
        return None;
    }
    let parts: Vec<_> = url.path_segments()?.collect();
    let [owner, repo, "releases", "tag", tag] = parts.as_slice() else {
        return None;
    };
    let api = reqwest::Url::parse(&format!(
        "https://api.github.com/repos/{owner}/{repo}/releases/tags/{tag}"
    ))
    .ok()?;
    // Rejects empty, `.` and `..` parts; the parser would fold the dots away.
    let expected = ["repos", *owner, *repo, "releases", "tags", *tag];
    let exact = expected.iter().all(|part| !part.is_empty()) && api.path_segments()?.eq(expected);
    exact.then_some(api)
}

#[derive(serde::Deserialize)]
struct Release {
    assets: Vec<ReleaseAsset>,
}

#[derive(serde::Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

async fn release_asset(
    client: &reqwest::Client,
    release: reqwest::Url,
    platform: &str,
) -> Result<reqwest::Url, Failure> {
    let response = client
        .get(release)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(classify)?;
    match response.status() {
        reqwest::StatusCode::NOT_FOUND => {
            return Err(
                "This mod's GitHub release could not be found. Open the website instead.".into(),
            );
        }
        // Unauthenticated GitHub API use is capped per hour; retrying now cannot help.
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS => {
            return Err("GitHub is limiting requests from this network. Try again later, or open the website instead.".into());
        }
        _ => {}
    }
    let response = response.error_for_status().map_err(classify)?;
    let data = read_limited(response, MAX_CATALOG).await?;
    let release: Release =
        serde_json::from_slice(&data).map_err(|_| "GitHub's release response is invalid.")?;
    Ok(pick_release_asset(&release.assets, platform)?)
}

/// Chooses the ZIP named for `platform`, or else the only ZIP that names no
/// platform. Any other release needs a person to pick the file.
fn pick_release_asset(assets: &[ReleaseAsset], platform: &str) -> Result<reqwest::Url, String> {
    let zips: Vec<_> = assets
        .iter()
        .filter(|asset| asset.name.to_ascii_lowercase().ends_with(".zip"))
        .map(|asset| (asset, platforms_named(&asset.name)))
        .collect();
    if zips.is_empty() {
        return Err("This release has no ZIP file. Open the website instead.".into());
    }
    let mut candidates: Vec<_> = zips
        .iter()
        .filter(|(_, platforms)| platforms.contains(&platform))
        .collect();
    if candidates.is_empty() {
        candidates = zips
            .iter()
            .filter(|(_, platforms)| platforms.is_empty())
            .collect();
    }
    let asset = match candidates.as_slice() {
        [(asset, _)] => asset,
        [] => {
            let name = match platform {
                "windows" => "Windows",
                "macos" => "macOS",
                "linux" => "Linux",
                other => other,
            };
            return Err(format!(
                "This release has no ZIP file for {name}. Open the website instead."
            ));
        }
        _ => {
            return Err(
                "This release has more than one ZIP file. Open the website to choose one.".into(),
            );
        }
    };
    let url = https_url(&asset.browser_download_url)?;
    if url.host_str() != Some("github.com") {
        return Err("GitHub listed a release file on another website.".into());
    }
    Ok(url)
}

/// Platforms an asset name mentions as a separate word, as in
/// `TUFHelper_3.2.0.OSX.zip` or `Element-windows.zip`.
fn platforms_named(name: &str) -> Vec<&'static str> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|word| match word.to_ascii_lowercase().as_str() {
            "windows" | "win" | "win32" | "win64" => Some("windows"),
            "macos" | "osx" | "mac" | "darwin" => Some("macos"),
            "linux" => Some("linux"),
            _ => None,
        })
        .collect()
}

/// Each attempt writes a fresh temporary file; a failed one is deleted on drop.
async fn download_once(client: &reqwest::Client, url: reqwest::Url) -> Result<Fetched, Failure> {
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(classify)?;
    if let Some(release) = github_release_api(response.url()) {
        return Ok(Fetched::Release(release));
    }
    if response.content_length().unwrap_or(0) > MAX_ZIP {
        return Err("The mod archive is larger than 512 MB.".into());
    }
    // The engine's archive boundary requires .zip, including for owned downloads.
    let temp = Builder::new()
        .prefix("adofai-mod-")
        .suffix(".zip")
        .tempfile()
        .map_err(|e| e.to_string())?;
    let (file, path) = temp.into_parts();
    let mut file = tokio::fs::File::from_std(file);
    let mut total = 0;
    let mut signature = Vec::with_capacity(4);
    while let Some(chunk) = response.chunk().await.map_err(classify)? {
        total += chunk.len() as u64;
        if total > MAX_ZIP {
            return Err("The mod archive is larger than 512 MB.".into());
        }
        if signature.len() < 4 {
            signature.extend(chunk.iter().take(4 - signature.len()));
        }
        if signature.len() == 4 && !is_zip(&signature) {
            return Err(NOT_ZIP.into());
        }
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    if !is_zip(&signature) {
        return Err("The downloaded file is not a ZIP archive.".into());
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    Ok(Fetched::Archive(path))
}

fn is_zip(bytes: &[u8]) -> bool {
    matches!(
        bytes,
        [0x50, 0x4b, 3, 4] | [0x50, 0x4b, 5, 6] | [0x50, 0x4b, 7, 8]
    )
}

pub async fn image(url: &str) -> Result<Vec<u8>, String> {
    let url = https_url(url)?;
    let client = client()?;
    retry(|| read_catalog(client.get(url.clone()), MAX_CATALOG)).await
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
        use tokio::process::Command;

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
                repository.join("Resources/UMMPayload/UnityModManager.dll"),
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

    /// Serves one scripted reply per connection: `None` reads the request and
    /// hangs up without answering, like a dropped connection.
    fn serve(
        replies: Vec<Option<&'static [u8]>>,
    ) -> (reqwest::Url, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mod.zip", listener.local_addr().unwrap());
        let accepted = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = accepted.clone();
        std::thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                    line.clear();
                }
                if let Some(reply) = reply {
                    stream.write_all(reply).unwrap();
                }
            }
        });
        (reqwest::Url::parse(&url).unwrap(), accepted)
    }

    const ZIP_REPLY: &[u8] =
        b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nPK\x03\x04data";
    const UNAVAILABLE_REPLY: &[u8] =
        b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    const NOT_FOUND_REPLY: &[u8] =
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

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

    #[test]
    fn github_release_tag_pages_map_to_their_api_address() {
        for (page, api) in [
            (
                "https://github.com/coyami-ke/TUFHelper/releases/tag/v3.2.0",
                "https://api.github.com/repos/coyami-ke/TUFHelper/releases/tags/v3.2.0",
            ),
            (
                "https://github.com/adofaiex/Iridium/releases/tag/r212_final?x=1#notes",
                "https://api.github.com/repos/adofaiex/Iridium/releases/tags/r212_final",
            ),
            (
                "https://github.com/tjwogud/PlanetTweaks2/releases/tag/v1.1.1%3E",
                "https://api.github.com/repos/tjwogud/PlanetTweaks2/releases/tags/v1.1.1%3E",
            ),
        ] {
            let url = reqwest::Url::parse(page).unwrap();
            assert_eq!(github_release_api(&url).unwrap().as_str(), api);
        }
        for page in [
            "https://github.com/rdzip",
            "https://github.com/Cocoa2219/CustomEvents",
            "https://github.com/papertoy1127/ADOFAI-Sucrose/releases",
            "https://github.com/thijnmens/AdofaiWeb/releases/latest",
            "https://github.com/org/repo/releases/download/v1/mod.zip",
            "https://github.com/org/repo/releases/tag/",
            "https://github.com/org/repo/releases/tag/v1/extra",
            "https://github.com/org/repo/releases/tag/%2E%2E",
            "https://github.com:8443/org/repo/releases/tag/v1",
            "https://example.com/org/repo/releases/tag/v1",
        ] {
            let url = reqwest::Url::parse(page).unwrap();
            assert!(github_release_api(&url).is_none(), "{page}");
        }
    }

    fn release(names: &[&str]) -> Release {
        let assets: Vec<_> = names
            .iter()
            .map(|name| {
                serde_json::json!({
                    "name": name,
                    "size": 1,
                    "browser_download_url":
                        format!("https://github.com/org/repo/releases/download/v1/{name}"),
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({ "tag_name": "v1", "assets": assets })).unwrap()
    }

    fn pick(names: &[&str], platform: &str) -> Result<String, String> {
        pick_release_asset(&release(names).assets, platform)
            .map(|url| url.path_segments().unwrap().next_back().unwrap().to_owned())
    }

    #[test]
    fn release_assets_follow_the_platform_and_never_guess() {
        let tufhelper = [
            "TUFHelper_3.2.0.Linux.zip",
            "TUFHelper_3.2.0.OSX.zip",
            "TUFHelper_3.2.0.Windows.zip",
        ];
        assert_eq!(pick(&tufhelper, "windows").unwrap(), tufhelper[2]);
        assert_eq!(pick(&tufhelper, "macos").unwrap(), tufhelper[1]);
        assert_eq!(pick(&tufhelper, "linux").unwrap(), tufhelper[0]);

        let element = [
            "Element-macos.zip",
            "Element-windows.zip",
            "Element.update.json",
        ];
        assert_eq!(pick(&element, "macos").unwrap(), element[0]);
        assert_eq!(pick(&element, "windows").unwrap(), element[1]);
        assert!(pick(&element, "linux").unwrap_err().contains("for Linux"));

        for platform in ["windows", "macos", "linux"] {
            assert_eq!(
                pick(&["EZ2FAI.2.4.0.zip"], platform).unwrap(),
                "EZ2FAI.2.4.0.zip"
            );
            // A shared build is the fallback when nothing names this platform.
            assert_eq!(
                pick(&["Mod.ZIP", "Mod-win64.zip"], platform).unwrap(),
                if platform == "windows" {
                    "Mod-win64.zip"
                } else {
                    "Mod.ZIP"
                }
            );
        }

        // Two builds for different game versions: a person has to choose.
        let iridium = ["Iridium_2.1.1+adofai_v2.zip", "Iridium_2.1.1+adofai_v3.zip"];
        assert!(
            pick(&iridium, "windows")
                .unwrap_err()
                .contains("more than one")
        );
        assert!(
            pick(&["Mod.7z", "Mod.update.json"], "macos")
                .unwrap_err()
                .contains("no ZIP file.")
        );
        // "Macro" is not "mac".
        assert_eq!(
            pick(&["MacroTools.zip"], "linux").unwrap(),
            "MacroTools.zip"
        );

        let mut elsewhere = release(&["Mod.zip"]);
        elsewhere.assets[0].browser_download_url = "https://example.com/Mod.zip".into();
        assert!(pick_release_asset(&elsewhere.assets, "macos").is_err());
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

    #[test]
    fn downloads_require_https_and_real_zip_signatures() {
        assert!(https_url("http://example.com/mod.zip").is_err());
        assert!(https_url("https://user:pass@example.com/mod.zip").is_err());
        assert!(https_url("https://example.com/mod.zip").is_ok());
        assert!(is_zip(&[0x50, 0x4b, 3, 4]));
        assert!(!is_zip(b"<htm"));
    }
}
