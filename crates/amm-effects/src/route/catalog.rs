use crate::{Deps, Sink, tuf_api};
use amm_domain::{
    Action,
    catalog::{self, action::Action as CatalogAction, effect::Effect},
};
use std::{future::Future, time::Duration};

pub async fn run(effect: Effect, _deps: &Deps, sink: Sink) {
    match effect {
        Effect::FetchList { request, retries } => {
            let result = retried(retries, || async {
                catalog::parse_list(tuf_api::catalog().await?).map_err(|e| e.to_string())
            })
            .await;
            sink(Action::Catalog(CatalogAction::ListLoaded {
                request,
                result: logged(result),
            }));
        }
        Effect::FetchDetail {
            slug,
            request,
            retries,
        } => {
            let result = retried(retries, || async {
                catalog::parse_detail(&slug, tuf_api::catalog_details(&slug).await?)
                    .map(Box::new)
                    .map_err(|e| e.to_string())
            })
            .await;
            sink(Action::Catalog(CatalogAction::DetailLoaded {
                slug,
                request,
                result: logged(result),
            }));
        }
        Effect::FetchArtwork { url, request } => {
            let result = tuf_api::image(&url).await.map(Into::into);
            sink(Action::Catalog(CatalogAction::ArtworkLoaded {
                url,
                request,
                result: logged(result),
            }));
        }
        // The store decodes the picture: its image type belongs to the window.
        Effect::DecodeArtwork { .. } => {}
    }
}

/// Ask again, a second later, after a failure. `retries` more times at most.
async fn retried<T, F: Future<Output = Result<T, String>>>(
    retries: u8,
    mut request: impl FnMut() -> F,
) -> Result<T, String> {
    let mut result = request().await;
    for _ in 0..retries {
        if result.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        result = request().await;
    }
    result
}

fn logged<T>(result: Result<T, String>) -> Result<T, String> {
    if let Err(error) = &result {
        eprintln!("TUF: {error}");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::retried;

    #[tokio::test]
    async fn failed_request_retries_once_and_stops_on_success() {
        let mut calls = 0;
        let result = retried(1, || {
            calls += 1;
            std::future::ready(if calls == 1 {
                Err("offline".into())
            } else {
                Ok(calls)
            })
        })
        .await;
        assert_eq!(result, Ok(2));
        assert_eq!(calls, 2);
    }
}
