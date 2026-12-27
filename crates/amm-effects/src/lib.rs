pub mod engine;
pub mod github;
pub mod net;
pub mod os;
pub mod route;
pub mod storage;
pub mod tuf_api;
pub mod updater;

use engine::{Action, EngineRequest};
use net::download::Downloads;
use std::sync::Arc;
use tokio::sync::{OwnedRwLockWriteGuard, RwLock};
use tokio_util::sync::CancellationToken;

/// What the effects need to run. No window or GPUI types.
#[derive(Clone, Default)]
pub struct Deps {
    pub runtime: Arc<Runtime>,
    /// Where `settings.json` is written.
    pub settings: storage::settings_file::Saver,
}

/// How an effect sends the `Action` it produced back to the store. It may be called
/// several times (progress) and from any thread.
pub type Sink = Arc<dyn Fn(amm_domain::Action) + Send + Sync>;

/// Runs one effect. This is the only list of how the app talks to the outside world:
/// each feature's own file in `route/` shows what its effects do.
pub async fn run(effect: amm_domain::Effect, deps: &Deps, sink: Sink) {
    use amm_domain::Effect;
    match effect {
        Effect::Ui(e) => route::ui::run(e, deps, sink).await,
        Effect::Settings(e) => route::settings::run(e, deps, sink).await,
        Effect::Game(e) => route::game::run(e, deps, sink).await,
        Effect::Mods(e) => route::mods::run(e, deps, sink).await,
        Effect::Catalog(e) => route::catalog::run(e, deps, sink).await,
        Effect::Logs(e) => route::logs::run(e, deps, sink).await,
        Effect::Presets(e) => {
            if let Some(action) = route::presets::run(e).await {
                sink(amm_domain::Action::Presets(action));
            }
        }
        Effect::Onboarding(e) => route::onboarding::run(e, deps, sink).await,
        Effect::AppUpdate(e) => route::app_update::run(e, deps, sink).await,
        // Timers, links and quitting need the window, so the store runs them.
        Effect::After { .. } | Effect::OpenUrl(_) | Effect::Quit => {}
    }
}

#[derive(Default)]
pub struct Runtime {
    activity: Arc<RwLock<()>>,
    engine: tokio::sync::Mutex<()>,
    downloads: Downloads,
}

impl Runtime {
    /// Keep this guard until the installer has finished. The UI also has to
    /// check for pending confirmations, which have no active engine process.
    pub fn try_update(&self) -> Option<OwnedRwLockWriteGuard<()>> {
        self.activity.clone().try_write_owned().ok()
    }
}

pub async fn engine_request(
    state: &Runtime,
    request: EngineRequest,
) -> Result<serde_json::Value, String> {
    let _activity = state.activity.read().await;
    let _guard = state.engine.lock().await;
    // Hold the owned archive until the engine finishes, even if the UI asks to discard it.
    let files = state.downloads.files.lock().await;
    let downloaded = match &request.download_token {
        Some(token) => Some(
            files
                .get(token)
                .ok_or("This download has expired. Download the mod again.")?
                .to_path_buf(),
        ),
        None => None,
    };
    engine::run(request, downloaded).await
}

/// Tokio can drop a download future on cancellation. Release its request id
/// in that case too, without having to spawn a cleanup task from Drop.
struct Pending<'a>(&'a Downloads, &'a str);
impl Drop for Pending<'_> {
    fn drop(&mut self) {
        self.0.pending.lock().unwrap().remove(self.1);
    }
}

pub async fn download_mod(
    state: &Runtime,
    url: String,
    request_id: String,
) -> Result<String, String> {
    let _activity = state.activity.read().await;
    let cancellation = CancellationToken::new();
    {
        let mut pending = state.downloads.pending.lock().unwrap();
        if pending.contains_key(&request_id) {
            return Err("A download with this identifier is already running.".into());
        }
        pending.insert(request_id.clone(), cancellation.clone());
    }
    let _registration = Pending(&state.downloads, &request_id);
    let result = tokio::select! {
        _ = cancellation.cancelled() => Err("cancelled".to_string()),
        result = tuf_api::download(&url) => result,
    };
    let path = result?;
    let token = uuid::Uuid::new_v4().to_string();
    state
        .downloads
        .files
        .lock()
        .await
        .insert(token.clone(), path);
    Ok(token)
}

pub async fn cancel_download(state: &Runtime, request_id: String) -> Result<(), String> {
    if let Some(cancellation) = state.downloads.pending.lock().unwrap().get(&request_id) {
        cancellation.cancel();
    }
    Ok(())
}

pub async fn discard_download(state: &Runtime, token: String) -> Result<(), String> {
    state.downloads.files.lock().await.remove(&token);
    Ok(())
}

/// Runs one UMM install with administrator rights. Only installs may be elevated,
/// and only on Windows, where folder permissions are the usual reason to need it.
pub async fn engine_request_elevated(
    state: &Runtime,
    request: EngineRequest,
) -> Result<serde_json::Value, String> {
    if !matches!(request.action, Action::Install) || request.download_token.is_some() {
        return Err("Only UMM installs can run with administrator rights.".into());
    }
    let _activity = state.activity.read().await;
    let _guard = state.engine.lock().await;
    #[cfg(windows)]
    return engine::run_elevated(request).await;
    #[cfg(not(windows))]
    {
        Err("elevation_unsupported: Administrator installs are only available on Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn update_guard_excludes_queued_jobs_and_downloads() {
        let runtime = Runtime::default();
        let active = runtime.activity.read().await;
        assert!(runtime.try_update().is_none());
        drop(active);
        let guard = runtime.try_update().unwrap();
        assert!(runtime.activity.try_read().is_err());
        drop(guard);
        assert!(runtime.activity.try_read().is_ok());
    }

    #[tokio::test]
    async fn download_ids_and_tokens_are_scoped() {
        let runtime = Runtime::default();
        let token = CancellationToken::new();
        runtime
            .downloads
            .pending
            .lock()
            .unwrap()
            .insert("id".into(), token.clone());
        let registration = Pending(&runtime.downloads, "id");
        assert!(
            download_mod(&runtime, String::new(), "id".into())
                .await
                .unwrap_err()
                .contains("already running")
        );
        cancel_download(&runtime, "id".into()).await.unwrap();
        assert!(token.is_cancelled());
        drop(registration);
        assert!(runtime.downloads.pending.lock().unwrap().is_empty());
        let mut request = EngineRequest::only(Action::Inspectmod);
        request.download_token = Some("expired".into());
        assert!(
            engine_request(&runtime, request)
                .await
                .unwrap_err()
                .contains("expired")
        );
        assert!(
            engine_request_elevated(&runtime, EngineRequest::only(Action::Status))
                .await
                .is_err()
        );
    }
}
