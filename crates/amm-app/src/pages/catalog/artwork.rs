use super::*;
use std::{
    io::Cursor,
    sync::{Arc, LazyLock},
};
use tokio::sync::Semaphore;

static LIMIT: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(4));
#[derive(Default)]
pub(super) struct Cache(HashMap<String, Query<Arc<RenderImage>>>);

impl Cache {
    pub(super) fn prune(&mut self, items: &[CatalogMod]) {
        self.0.retain(|url, entry| {
            !entry.failed && items.iter().any(|i| i.image_url.as_ref() == Some(url))
        });
    }
}

fn allowed(raw: &str) -> bool {
    amm_effects::net::downloads::https_url(raw)
        .is_ok_and(|url| url.host_str() == Some("api.tuforums.com") && url.port().is_none())
}

fn decode(bytes: Vec<u8>) -> anyhow::Result<Arc<RenderImage>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut pixels = reader.decode()?.thumbnail(128, 128).into_rgba8();
    // GPUI textures use BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2)
    }
    Ok(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

pub(super) fn load(s: &mut Shell, urls: impl Iterator<Item = String>, cx: &mut Context<Shell>) {
    for url in urls {
        if !allowed(&url) || s.catalog.images.0.contains_key(&url) {
            continue;
        }
        let src = url.clone();
        let key = url.clone();
        let task = s.read_async(
            cx,
            async move {
                let _permit = LIMIT.acquire().await.map_err(|e| e.to_string())?;
                let bytes = amm_effects::net::downloads::image(&src).await?;
                tokio::task::spawn_blocking(move || decode(bytes))
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())
            },
            move |s, r, _| {
                if let Some(q) = s.catalog.images.0.get_mut(&key) {
                    q.finish(r)
                }
            },
        );
        s.catalog.images.0.insert(
            url,
            Query {
                task: Some(task),
                ..Default::default()
            },
        );
    }
}

pub(super) fn render(s: &Shell, item: &CatalogMod, size: f32) -> Div {
    let image = item
        .image_url
        .as_ref()
        .and_then(|url| s.catalog.images.0.get(url))
        .and_then(|q| q.data.clone());
    let frame = row()
        .justify_center()
        .bg(rgb(ACCENT))
        .size(u(size))
        .flex_shrink_0()
        .rounded(u(size * 0.23))
        .overflow_hidden();
    if let Some(image) = image {
        frame.child(img(image).size_full().object_fit(ObjectFit::Cover))
    } else {
        frame
            .text_color(rgb(MUTED))
            .text_size(u(size * 0.45))
            .child(item.name.chars().take(1).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::{allowed, decode};
    #[test]
    fn restricts_artwork_origin() {
        assert!(allowed(
            "https://api.tuforums.com/cdn/images/mod_icon/id/original"
        ));
        for raw in [
            "https://api.tuforums.com.example.org/img",
            "https://user@api.tuforums.com/img",
            "http://api.tuforums.com/img",
            "https://api.tuforums.com:9000/",
        ] {
            assert!(!allowed(raw))
        }
        assert!(decode(vec![1, 2, 3]).is_err());
    }
}
