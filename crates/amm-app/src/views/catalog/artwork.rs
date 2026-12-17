use super::*;
use amm_domain::catalog::state::Artwork;
use std::{io::Cursor, sync::Arc};

/// Make the downloaded pictures drawable. Decoding is work for another thread: the picture
/// is shown when it is done, and the state is told whether it worked.
pub(super) fn decode_fetched(s: &mut Shell, cx: &mut Context<Shell>) {
    let fetched: Vec<_> = s
        .app
        .catalog
        .images
        .iter()
        .filter_map(|(url, art)| match art {
            Artwork::Fetched(bytes) if !s.view.catalog.decoding.contains(url) => {
                Some((url.clone(), bytes.clone()))
            }
            _ => None,
        })
        .collect();
    for (url, bytes) in fetched {
        s.view.catalog.decoding.insert(url.clone());
        s.read_async(
            cx,
            async move {
                tokio::task::spawn_blocking(move || decode(&bytes))
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())
            },
            move |s, result, cx| {
                s.view.catalog.decoding.remove(&url);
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
            },
        )
        .detach();
    }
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

pub(super) fn render(s: &Shell, item: &CatalogMod, size: f32) -> Div {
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
