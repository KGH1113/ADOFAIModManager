//! The game status read: the engine request, its retries and the Steam account auto-select.
use crate::{
    Runtime,
    engine::{Action, EngineRequest},
    engine_request,
};
use amm_domain::{
    engine::{EngineResponse, parse},
    game::action::Target,
    game::{installation::Installation, state::STATUS_QUERY},
};
use serde_json::Value;

/// Read the status of the game in `target`, trying again when the engine fails.
pub async fn read(runtime: &Runtime, target: &Target) -> Result<EngineResponse, String> {
    let mut retries = STATUS_QUERY.retries;
    loop {
        match load(runtime, target).await {
            Err(_) if retries > 0 => retries -= 1,
            result => return result,
        }
    }
}

async fn load(runtime: &Runtime, target: &Target) -> Result<EngineResponse, String> {
    let mut req = EngineRequest::only(Action::Status);
    req.game_path = target.game_path.clone();
    req.account_id = target
        .account_for(req.game_path.as_deref())
        .map(str::to_string);
    let autoselect = req.account_id.is_none();
    let mut result = typed(engine_request(runtime, req).await?)?;
    // The engine found the game itself, so look up the account saved for the path it found.
    if autoselect
        && let Some(path) = result.status.as_ref().and_then(|s| s.app_path.clone())
        && let Some(id) = target.account_for(Some(&path))
        && result
            .launch
            .as_ref()
            .and_then(|l| l.selected_account.as_deref())
            != Some(id)
    {
        let mut chosen = EngineRequest::only(Action::Status);
        chosen.game_path = Some(path);
        chosen.account_id = Some(id.into());
        result = typed(engine_request(runtime, chosen).await?)?;
    }
    if !result.ok && result.detected {
        return Err(format!(
            "{}: {}",
            result
                .error_code
                .as_deref()
                .unwrap_or("engine_invalid_response"),
            result.error.as_deref().unwrap_or_default()
        ));
    }
    Ok(result)
}

fn typed(value: Value) -> Result<EngineResponse, String> {
    parse(value).map_err(|e| format!("engine_invalid_response: {e}"))
}

/// Only called if neither native nor webview preferences exist. Keep first launch
/// bounded even when game discovery is slow. Normal status refresh can retry.
pub async fn existing_installation() -> bool {
    let request = crate::engine::run(EngineRequest::only(Action::Status), None);
    let Ok(Ok(response)) = tokio::time::timeout(std::time::Duration::from_secs(3), request).await
    else {
        return false;
    };
    has_umm(response)
}

fn has_umm(response: Value) -> bool {
    parse(response)
        .is_ok_and(|status| status.ok && status.detected && Installation::from(status).installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn first_run_requires_a_valid_detected_installation_with_an_active_loader() {
        let mut status = json!({"ok":true,"detected":true,"status":{"managerInstalled":true}});
        assert!(!has_umm(status.clone()));
        status["status"]["injectionMethod"] = json!("assembly");
        assert!(has_umm(status.clone()));
        status["status"]["injectionMethod"] = json!("none");
        status["status"]["doorstopInstalled"] = json!(true);
        assert!(has_umm(status.clone()));
        status["detected"] = json!(false);
        assert!(!has_umm(status.clone()));
        status["detected"] = json!(true);
        status["ok"] = json!(false);
        assert!(!has_umm(status));
        assert!(!has_umm(Value::Null));
    }

    #[test]
    fn a_response_that_is_not_a_status_is_an_error_with_a_stable_code() {
        assert!(
            typed(json!({"detected": true}))
                .unwrap_err()
                .starts_with("engine_invalid_response: ")
        );
    }
}
