//! What every request here shares: HTTPS-only addresses, one client, retries and size limits.
use std::{future::Future, time::Duration};

pub const MAX_SMALL: usize = 8 * 1024 * 1024;
const ATTEMPTS: u32 = 3;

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

pub fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(120))
        .user_agent(concat!("ADOFAIModManager/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())
}

/// Why one attempt at a request failed.
pub enum Failure {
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

pub fn classify(error: reqwest::Error) -> Failure {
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
pub async fn retry<T, F, Fut>(mut attempt: F) -> Result<T, String>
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

/// Reads a small response, so one request is one retryable attempt.
pub async fn read_small(
    request: reqwest::RequestBuilder,
    limit: usize,
) -> Result<Vec<u8>, Failure> {
    let response = request
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(classify)?;
    read_limited(response, limit).await
}

pub async fn read_limited(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, Failure> {
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(classify)? {
        if data.len() + chunk.len() > limit {
            return Err("The server response is too large.".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

/// A tiny scripted server for the tests of everything that goes over HTTP.
#[cfg(test)]
pub mod testing {
    /// Serves one scripted reply per connection: `None` reads the request and
    /// hangs up without answering, like a dropped connection.
    pub fn serve(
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

    pub const ZIP_REPLY: &[u8] =
        b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nPK\x03\x04data";
    pub const UNAVAILABLE_REPLY: &[u8] =
        b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    pub const NOT_FOUND_REPLY: &[u8] =
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
}
