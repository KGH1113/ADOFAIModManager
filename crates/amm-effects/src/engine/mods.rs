//! The engine's mod commands: list, toggle, remove, inspect, install, and move the mods out
//! of the macOS app bundle.
use crate::{
    Runtime,
    engine::{Action, EngineRequest},
    engine_request,
};
use amm_domain::{
    engine::{EngineResponse, Inspection, ResponseError, parse_for},
    installation::Failure,
    mods::{
        action::{ModList, Moved},
        failure_message,
        imports::Archive,
    },
};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// A reply that is not a success is a failure with a code the page can explain.
pub fn checked(
    action: &str,
    result: Result<Value, String>,
) -> Result<EngineResponse, Box<Failure>> {
    let at = now();
    let reply = result.map_err(|e| Box::new(Failure::desktop(&e, at)))?;
    parse_for(action, reply, at).map_err(|e| match e {
        ResponseError::Failed(f) => f,
        ResponseError::Schema(e) => Box::new(Failure::desktop(&e.to_string(), at)),
        ResponseError::MissingPayload => Box::new(Failure::desktop("operation.failed", at)),
    })
}

async fn call(
    runtime: &Runtime,
    action: &'static str,
    request: EngineRequest,
) -> Result<EngineResponse, Box<Failure>> {
    checked(action, engine_request(runtime, request).await)
}

fn request(action: Action, game_path: &str) -> EngineRequest {
    let mut request = EngineRequest::only(action);
    request.game_path = Some(game_path.into());
    request
}

fn archive(action: Action, game_path: &str, source: &Archive) -> EngineRequest {
    let mut request = request(action, game_path);
    match source {
        Archive::Path(file) => request.zip_path = Some(file.clone()),
        Archive::Token(token) => request.download_token = Some(token.clone()),
    }
    request
}

pub async fn list(runtime: &Runtime, game_path: &str) -> Result<ModList, String> {
    let request = request(Action::Mods, game_path);
    let data = call(runtime, "mods", request).await;
    data.map(ModList::from).map_err(|f| failure_message(&f))
}

pub async fn set_enabled(
    runtime: &Runtime,
    game_path: &str,
    mod_id: &str,
    enabled: bool,
) -> Result<ModList, String> {
    let mut request = request(Action::Setmodenabled, game_path);
    request.mod_id = Some(mod_id.into());
    request.enabled = Some(enabled);
    let data = call(runtime, "setmodenabled", request).await;
    data.map(ModList::from).map_err(|f| failure_message(&f))
}

pub async fn remove(runtime: &Runtime, game_path: &str, path: &str) -> Result<ModList, String> {
    let mut request = request(Action::Removemod, game_path);
    request.path = Some(path.into());
    let data = call(runtime, "removemod", request).await;
    data.map(ModList::from).map_err(|f| failure_message(&f))
}

pub async fn inspect(
    runtime: &Runtime,
    game_path: &str,
    source: &Archive,
) -> Result<Inspection, String> {
    let request = archive(Action::Inspectmod, game_path, source);
    let data = call(runtime, "inspectmod", request).await;
    match data {
        Ok(data) => data
            .mod_inspection
            .ok_or_else(|| "operation.failed".to_string()),
        Err(f) => Err(failure_message(&f)),
    }
}

pub async fn install(
    runtime: &Runtime,
    game_path: &str,
    source: &Archive,
) -> Result<ModList, String> {
    let request = archive(Action::Installmod, game_path, source);
    let data = call(runtime, "installmod", request).await;
    data.map(ModList::from).map_err(|f| failure_message(&f))
}

/// Move the mods inside the app bundle to the game's Mods folder. A failure keeps its
/// details: the move guide explains them.
pub async fn move_app_mods(runtime: &Runtime, game_path: &str) -> Result<Moved, Box<Failure>> {
    let request = request(Action::Moveappmods, game_path);
    let data = call(runtime, "moveappmods", request).await?;
    Ok(Moved {
        result: data.app_mods_move.clone(),
        list: data.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_domain::installation::{Code, failure::FileState};
    use serde_json::json;

    #[test]
    fn missing_inspection_and_transport_failures_never_pass_as_success() {
        let invalid = checked("inspectmod", Ok(json!({"ok":true,"detected":true}))).unwrap_err();
        assert_eq!(failure_message(&invalid), "operation.failed");
        let timeout = checked("installmod", Err("engine_timeout: example".into())).unwrap_err();
        assert_eq!(
            failure_message(&timeout),
            "umm.failure.engine_timeout.reason"
        );
        let failed = checked(
            "moveappmods",
            Ok(json!({
                "ok":false,"detected":true,"errorCode":"app_management","errorDetail":"blocked",
                "errorPath":"/fixture/Mods","rolledBack":false
            })),
        )
        .unwrap_err();
        assert_eq!(failed.code, Code::AppManagement);
        assert_eq!(failed.state, FileState::Partial);
        assert_eq!(failed.path.as_deref(), Some("/fixture/Mods"));
        assert_eq!(failed.detail.as_deref(), Some("blocked"));
    }

    #[test]
    fn passes_captured_archive_identity_and_uses_forcepayload_for_repair() {
        let token = archive(
            Action::Installmod,
            "/captured/game",
            &Archive::Token("owned-archive".into()),
        );
        assert!(matches!(token.action, Action::Installmod));
        assert_eq!(token.game_path.as_deref(), Some("/captured/game"));
        assert_eq!(token.download_token.as_deref(), Some("owned-archive"));
        assert!(token.zip_path.is_none());
        let file = archive(Action::Inspectmod, "/game", &Archive::Path("/a.zip".into()));
        assert!(matches!(file.action, Action::Inspectmod));
        assert_eq!(file.zip_path.as_deref(), Some("/a.zip"));
        assert!(file.download_token.is_none());
        assert_eq!(
            amm_domain::installation::Action::Repair.request(
                "/game",
                None,
                amm_domain::installation::WriteOption::Auto
            ),
            json!({"action":"install","gamePath":"/game","forcePayload":true})
        );
    }
}
