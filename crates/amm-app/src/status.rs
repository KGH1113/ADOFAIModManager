use crate::{platform, shell::Shell};
use amm_domain::settings::Settings;
use amm_effects::{
    Runtime,
    engine::{Action, EngineRequest},
    engine_request,
};
use gpui::Context;
use serde_json::{Value, json};
use std::sync::Arc;

/// Only called if neither native nor webview preferences exist. Keep first launch
/// bounded even when game discovery is slow. Normal status refresh can retry.
pub(crate) async fn existing_installation() -> bool {
    let request = amm_effects::engine::run(EngineRequest::only(Action::Status), None);
    let Ok(Ok(response)) = tokio::time::timeout(std::time::Duration::from_secs(3), request).await
    else {
        return false;
    };
    has_umm(response)
}

fn has_umm(response: Value) -> bool {
    amm_domain::engine::parse(response).is_ok_and(|status| {
        status.ok
            && status.detected
            && amm_domain::installation::Installation::from(status).installed
    })
}

async fn status(runtime: Arc<Runtime>, prefs: Settings) -> Result<Value, String> {
    let mut retries = amm_domain::installation::STATUS_QUERY.retries;
    loop {
        match load_status(&runtime, &prefs).await {
            Err(_) if retries > 0 => retries -= 1,
            result => return result,
        }
    }
}

async fn load_status(runtime: &Runtime, prefs: &Settings) -> Result<Value, String> {
    let mut req = EngineRequest::only(Action::Status);
    req.game_path = prefs.game_path.clone();
    req.account_id = prefs
        .account_for(req.game_path.as_deref())
        .map(str::to_string);
    let autoselect = req.account_id.is_none();
    let mut result = engine_request(runtime, req).await?;
    if autoselect
        && let Some(path) = result["status"]["appPath"].as_str()
        && let Some(id) = prefs.account_for(Some(path))
        && result["launch"]["selectedAccount"] != id
    {
        let mut chosen = EngineRequest::only(Action::Status);
        chosen.game_path = Some(path.into());
        chosen.account_id = Some(id.into());
        result = engine_request(runtime, chosen).await?;
    }
    if result["ok"] != true && result["detected"] != false {
        return Err(format!(
            "{}: {}",
            result["errorCode"]
                .as_str()
                .unwrap_or("engine_invalid_response"),
            result["error"].as_str().unwrap_or_default()
        ));
    }
    Ok(result)
}

impl Shell {
    pub fn game_path(&self) -> Option<&str> {
        self.status["status"]["appPath"]
            .as_str()
            .or(self.prefs.game_path.as_deref())
    }
    pub fn installed(&self) -> bool {
        let data = &self.status["status"];
        data["managerInstalled"] == true
            && (data["doorstopInstalled"] == true
                || match data["injectionMethod"].as_str() {
                    Some("assembly" | "doorstop" | "both") => true,
                    Some("none") => false,
                    _ => data["hookInstalled"] == true,
                })
    }
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.preview {
            #[cfg(any(debug_assertions, test))]
            self.preview_installation(cx);
            cx.notify();
            return;
        }
        self.read_status(None, cx)
    }
    pub fn choose_game(&self, cx: &mut Context<Self>) {
        if self.preview || self.locked() {
            return;
        }
        cx.spawn(async move |this, cx| {
            if let Some(path) = platform::choose_game().await {
                let _ = this.update(cx, |s, cx| {
                    if !s.locked() {
                        s.read_status(Some(path.to_string_lossy().into_owned()), cx)
                    }
                });
            }
        })
        .detach();
    }
    fn read_status(&mut self, chosen: Option<String>, cx: &mut Context<Self>) {
        let mut prefs = self.prefs.clone();
        if chosen.is_some() {
            prefs.game_path = chosen.clone();
        }
        self.status_error = None;
        self.status_task = Some(self.read_async(
            cx,
            status(self.backend.clone(), prefs),
            move |s, result, cx| {
                s.status_task = None;
                match result {
                    Ok(data)
                        if chosen.is_some()
                            && (data["detected"] != true
                                || data["status"]["appPath"]
                                    .as_str()
                                    .is_none_or(str::is_empty)) =>
                    {
                        s.notify_user("error.invalid_game", "onboarding.game.chooseHint", cx);
                    }
                    Ok(data) => {
                        if chosen.is_some() {
                            s.prefs.game_path =
                                data["status"]["appPath"].as_str().map(str::to_string);
                            s.save_preferences(cx);
                        }
                        s.installation_status(data);
                    }
                    Err(e) => {
                        eprintln!("Engine status: {e}");
                        s.status_error = Some(e);
                    }
                }
            },
        ));
        cx.notify();
    }
    pub(crate) fn poll(&mut self, cx: &mut Context<Self>) {
        if self.preview || self.polling || self.status["detected"] != true {
            return;
        }
        self.polling = true;
        #[cfg(target_os = "linux")]
        let watch = self
            .installation
            .manager
            .launch
            .launching
            .as_ref()
            .and_then(|a| self.installation.launch_log.clone().map(|log| (a.at, log)));
        self.read_async(
            cx,
            async move {
                let (game, steam) = crate::pages::installation::running().await?;
                #[cfg(target_os = "linux")]
                if !game
                    && steam
                    && let Some((at, log)) = watch
                {
                    let stage = tokio::task::spawn_blocking(move || log.stage())
                        .await
                        .ok()
                        .flatten();
                    return Ok((game, steam, stage.map(|stage| (at, stage))));
                }
                Ok((game, steam, None))
            },
            |s, result, cx| {
                s.polling = false;
                let Ok((game, steam, progress)) = result else {
                    s.check_launch_timeout(cx);
                    return;
                };
                let quit = s.status["gameRunning"] == true && !game;
                s.status["gameRunning"] = json!(game);
                if s.status["launch"].is_object() {
                    s.status["launch"]["steamRunning"] = json!(steam);
                }
                s.update_launch_state(game, steam, progress, cx);
                if quit && s.status_task.is_none() && !s.locked() {
                    s.refresh(cx);
                }
            },
        )
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
