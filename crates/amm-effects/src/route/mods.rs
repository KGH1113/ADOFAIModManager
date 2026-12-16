use crate::{Deps, Sink, engine::mods, net::downloads};
use amm_domain::{
    Action,
    catalog::{self, CatalogMod},
    mods::{Action as ModsAction, Effect},
};
use std::time::Duration;

pub async fn run(effect: Effect, deps: &Deps, sink: Sink) {
    let runtime = &deps.runtime;
    match effect {
        Effect::LoadList { game_path, seq } => {
            let result = mods::list(runtime, &game_path).await.map(Box::new);
            sink(Action::Mods(ModsAction::Listed {
                seq,
                game_path,
                result,
            }));
        }
        Effect::SetEnabled {
            game_path,
            mod_id,
            enabled,
        } => {
            let result = mods::set_enabled(runtime, &game_path, &mod_id, enabled).await;
            sink(Action::Mods(ModsAction::Changed(result.map(Box::new))));
        }
        Effect::RemoveMod { game_path, path } => {
            let result = mods::remove(runtime, &game_path, &path).await;
            sink(Action::Mods(ModsAction::Changed(result.map(Box::new))));
        }
        Effect::Download { url, request_id } => {
            let result = crate::download_mod(runtime, url, request_id).await;
            sink(Action::Mods(ModsAction::Downloaded(result)));
        }
        Effect::Inspect { game_path, source } => {
            let result = mods::inspect(runtime, &game_path, &source).await;
            sink(Action::Mods(ModsAction::Inspected(result)));
        }
        Effect::Install { game_path, source } => {
            let result = mods::install(runtime, &game_path, &source).await;
            sink(Action::Mods(ModsAction::Installed(result.map(Box::new))));
        }
        Effect::Discard(token) => {
            let result = crate::discard_download(runtime, token).await;
            sink(Action::Mods(ModsAction::Discarded(result)));
        }
        // The download answers with its own failure, so cancelling sends nothing back.
        Effect::CancelDownload(request_id) => {
            let _ = crate::cancel_download(runtime, request_id).await;
        }
        Effect::MoveAppMods { game_path } => {
            let result = mods::move_app_mods(runtime, &game_path).await;
            sink(Action::Mods(ModsAction::Moved(result.map(Box::new))));
        }
        Effect::CheckUpdates { seq } => {
            let mut result = fetch_catalog().await;
            for _ in 0..catalog::QUERY.retries {
                if result.is_ok() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                result = fetch_catalog().await;
            }
            sink(Action::Mods(ModsAction::UpdatesChecked { seq, result }));
        }
        // The store runs these. They need the window, the toasts or the pages that moved later.
        Effect::ChooseArchive
        | Effect::NavigateInstall
        | Effect::RefreshStatus
        | Effect::ChooseGame
        | Effect::ShowFolder(_)
        | Effect::OpenGameFolder(_)
        | Effect::Copy(_)
        | Effect::OpenSystem { .. }
        | Effect::OpenUrl(_) => {}
    }
}

async fn fetch_catalog() -> Result<Vec<CatalogMod>, String> {
    let raw = downloads::catalog().await?;
    catalog::parse_list(raw).map_err(|e| e.to_string())
}
