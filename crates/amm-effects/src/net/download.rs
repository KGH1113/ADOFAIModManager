//! Streams one link to a temporary ZIP file, and keeps the finished files and running downloads.
use super::http::{Failure, classify};
use std::collections::HashMap;
use tempfile::{Builder, TempPath};
use tokio::{io::AsyncWriteExt, sync::Mutex};
use tokio_util::sync::CancellationToken;

const MAX_ZIP: u64 = 512 * 1024 * 1024;
pub const NOT_ZIP: &str = "This link did not return a ZIP archive. Open the website instead.";

#[derive(Default)]
pub struct Downloads {
    pub files: Mutex<HashMap<String, TempPath>>,
    pub pending: std::sync::Mutex<HashMap<String, CancellationToken>>,
}

/// What one request to a download link produced.
pub enum Fetched {
    Archive(TempPath),
    /// A web page that lists files rather than being one, as the address that lists them.
    Page(reqwest::Url),
}

/// Each attempt writes a fresh temporary file; a failed one is deleted on drop.
pub async fn download_once(
    client: &reqwest::Client,
    url: reqwest::Url,
    page: fn(&reqwest::Url) -> Option<reqwest::Url>,
) -> Result<Fetched, Failure> {
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(classify)?;
    if let Some(listing) = page(response.url()) {
        return Ok(Fetched::Page(listing));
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

pub fn is_zip(bytes: &[u8]) -> bool {
    matches!(
        bytes,
        [0x50, 0x4b, 3, 4] | [0x50, 0x4b, 5, 6] | [0x50, 0x4b, 7, 8]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::http::https_url;

    #[test]
    fn downloads_require_https_and_real_zip_signatures() {
        assert!(https_url("http://example.com/mod.zip").is_err());
        assert!(https_url("https://user:pass@example.com/mod.zip").is_err());
        assert!(https_url("https://example.com/mod.zip").is_ok());
        assert!(is_zip(&[0x50, 0x4b, 3, 4]));
        assert!(!is_zip(b"<htm"));
    }
}
