//! GitHub release pages: which API address lists a release's files, and which file to take.
use crate::net::http::{Failure, MAX_SMALL, classify, https_url, read_limited};
use std::time::Duration;

/// Maps `https://github.com/{owner}/{repo}/releases/tag/{tag}` to the GitHub
/// API address for that release. Other pages, such as a repository root or the
/// release list, do not name one version and are left alone.
pub fn release_api(url: &reqwest::Url) -> Option<reqwest::Url> {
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

pub async fn release_asset(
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
    let data = read_limited(response, MAX_SMALL).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(release_api(&url).unwrap().as_str(), api);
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
            assert!(release_api(&url).is_none(), "{page}");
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
}
