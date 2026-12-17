use super::*;
use std::{io::Cursor, sync::Arc};
use tokio_util::task::AbortOnDropHandle;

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
            let ok = match result {
                Ok(image) => {
                    s.view.catalog.images.insert(url.clone(), image);
                    true
                }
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
