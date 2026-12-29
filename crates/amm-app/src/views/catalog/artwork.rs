use super::*;
use catalog::state::Artwork;
use std::{io::Cursor, sync::Arc};
use tokio::sync::Semaphore;
use tokio_util::task::AbortOnDropHandle;

// A 4096² original can cost 64 MiB before resizing. Hold the permit inside
// the blocking task so cancellation cannot release it mid-decode.
static DECODERS: Semaphore = Semaphore::const_new(2);

/// Make a downloaded picture drawable (the store's answer to `DecodeArtwork`). Decoding is work
/// for another thread: the picture is shown when it is done, and the state is told whether it
/// worked.
pub(crate) fn decode_artwork(
    s: &mut Store,
    url: String,
    request: u32,
    bytes: Arc<[u8]>,
    cx: &mut Context<Store>,
) -> tokio::task::AbortHandle {
    let work = AbortOnDropHandle::new(s.io.spawn(async move {
        let permit = DECODERS.acquire().await.map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            decode(&bytes)
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
    }));
    let job = work.abort_handle();
    cx.spawn(async move |this, cx| {
        let result = work
            .await
            .unwrap_or_else(|e| Err(format!("task_failed: {e}")));
        let _ = this.update(cx, |s, cx| {
            if s.app.catalog.images.get(&url) != Some(&Artwork::Decoding(request)) {
                return;
            }
            let ok = match result {
                Ok(image) => {
                    if let Some(old) = s.view.catalog.images.insert(url.clone(), image) {
                        cx.drop_image(old, None);
                    }
                    true
                }
                Err(error) => {
                    eprintln!("TUF: {error}");
                    false
                }
            };
            dispatch(s, Action::ArtworkDecoded { url, request, ok }, cx);
        });
    })
    .detach();
    job
}

/// Prune on every root render, including the first one after leaving the page.
pub(crate) fn release_unused(s: &mut Store, window: &mut Window) {
    s.view.catalog.images.retain(|url, image| {
        let keep = s.app.catalog.images.get(url) == Some(&Artwork::Shown);
        if !keep {
            let _ = window.drop_image(image.clone());
        }
        keep
    });
}

fn decode(bytes: &[u8]) -> anyhow::Result<Arc<RenderImage>> {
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
