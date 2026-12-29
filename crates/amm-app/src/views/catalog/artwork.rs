use super::*;
use std::{
    io::Cursor,
    sync::{Arc, LazyLock},
};
use tokio::sync::Semaphore;
use tokio_util::task::AbortOnDropHandle;

/// How many pictures decode at once. Decoding holds a full-size bitmap per picture
/// (tens of megabytes for a large original), so a scroll that asks for a batch of
/// eighteen must not decode all eighteen at the same time.
static LIMIT: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

/// Make a downloaded picture drawable (the store's answer to `DecodeArtwork`). Decoding is work
/// for another thread: the picture is shown when it is done, and the state is told whether it
/// worked.
pub(crate) fn decode_artwork(
    s: &mut Store,
    url: String,
    bytes: Arc<[u8]>,
    cx: &mut Context<Store>,
) {
    let work = AbortOnDropHandle::new(s.io.spawn(async move {
        let _permit = LIMIT.acquire().await.map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || decode(&bytes))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }));
    cx.spawn(async move |this, cx| {
        let result = work
            .await
            .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
        let _ = this.update(cx, |s, cx| {
            // The picture may have been pruned while it decoded (scrolled away, page
            // left): keep only what the state still wants, instead of refilling the
            // cache behind its back.
            let ok = match result {
                Ok(image) if s.app.catalog.images.contains_key(&url) => {
                    s.view.catalog.images.insert(url.clone(), image);
                    true
                }
                Ok(_) => false,
                Err(error) => {
                    eprintln!("TUF: {error}");
                    false
                }
            };
            dispatch(s, Action::ArtworkDecoded { url, ok }, cx);
        });
    })
    .detach();
}

fn decode(bytes: &[u8]) -> anyhow::Result<Arc<RenderImage>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    // The pictures are shown at a few dozen pixels and thumbnailed to 128, so an
    // original beyond this is only decode-time memory, never display quality.
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let mut pixels = reader.decode()?.thumbnail(128, 128).into_rgba8();
    // GPUI textures use BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2)
    }
    Ok(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

pub(super) fn render(s: &Store, item: &CatalogMod, size: f32) -> Div {
    let image = item
        .image_url
        .as_ref()
        .and_then(|url| s.view.catalog.images.get(url))
        .cloned();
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
    use super::decode;
    #[test]
    fn a_download_that_is_not_a_picture_fails_to_decode() {
        assert!(decode(&[1, 2, 3]).is_err());
    }
}
