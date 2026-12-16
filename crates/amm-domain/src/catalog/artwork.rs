//! Which pictures the catalog may fetch.

/// Artwork comes from the TUF API's own host and nowhere else, over HTTPS without credentials
/// or a port.
pub fn allowed(raw: &str) -> bool {
    url::Url::parse(raw).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str() == Some("api.tuforums.com")
            && url.port().is_none()
    })
}
