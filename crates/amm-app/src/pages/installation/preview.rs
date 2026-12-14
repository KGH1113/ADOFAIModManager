//! Debug preview effects are isolated from the engine and system link handlers.
use super::flow::now;
use crate::shell::Shell;
use amm_models::installation::{Installation, umm::Effect};
use gpui::Context;
use serde_json::{Value, json};

pub(crate) fn preview_enabled() -> bool {
    cfg!(debug_assertions)
        && std::env::var("AMM_PREVIEW")
            .is_ok_and(|p| p == "launch" || p.starts_with("installation:"))
}

fn mock_data() -> Value {
    json!({"ok":true,"detected":true,"bundledVersion":"0.34.2.0",
        "status":{"appPath":"/Preview/ADanceOfFireAndIce.app","managerInstalled":true,"managerVersion":"0.34.2.0","doorstopInstalled":true,"hasBackup":true,"injectionMethod":"none"},
        "launch":{"steamFound":true,"required":true,"state":"missing","steamRunning":true,"option":"\"/Preview/run.sh\" %command%"}})
}

impl Shell {
    pub(crate) fn preview_installation(&mut self, _cx: &mut Context<Self>) {
        if self.status.is_null() {
            self.installation_status(mock_data());
        }
    }

    pub(super) fn mock_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        self.umm_hold();
        let next = match effect {
            Effect::CheckSteam => self
                .installation
                .manager
                .steam_checked(self.status["launch"]["steamRunning"].as_bool()),
            Effect::Load(request) => {
                let mut raw = self.status.clone();
                if let Some(id) = request["accountId"].as_str() {
                    raw["launch"]["accountAmbiguous"] = json!(false);
                    raw["launch"]["selectedAccount"] = json!(id);
                    raw["launch"]["reason"] = Value::Null;
                    raw["launch"]["state"] = json!("missing");
                }
                self.status = raw.clone();
                self.installation
                    .manager
                    .umm_loaded(amm_models::engine::parse(raw).ok().map(Installation::from))
            }
            Effect::QuitSteam(_) => {
                self.installation.manager.quit_sent(now());
                self.status["launch"]["steamRunning"] = json!(false);
                self.installation.manager.quit_poll(Some(false), now())
            }
            Effect::Execute { request, .. } => {
                let mut data = self.status.clone();
                data["status"]["managerInstalled"] = json!(true);
                data["status"]["doorstopInstalled"] = json!(true);
                data["status"]["managerVersion"] = json!("0.34.2.0");
                data["status"]["injectionMethod"] = json!("none");
                data["ummUpdateAvailable"] = json!(false);
                if request["launchOption"] == false {
                    data["launchOptionResult"] = json!({"outcome":"skipped"});
                } else if data["launch"]["reason"].is_string() {
                    data["launchOptionResult"] =
                        json!({"outcome":"manual","reason":data["launch"]["reason"]});
                } else {
                    data["launch"]["state"] = json!("set");
                    data["launchOptionResult"] = json!({"outcome":"set"});
                }
                self.umm_finished(Ok(data), cx);
                return;
            }
            Effect::OpenSteam(_) => {
                self.installation.manager.steam_open_sent(now());
                self.installation
                    .manager
                    .update
                    .steam_returned(Some(true), now());
                self.status["launch"]["steamRunning"] = json!(true);
                None
            }
            Effect::LaunchGame {
                path,
                steam_was_running,
            } => {
                self.mock_launch(path, steam_was_running, true, cx);
                return;
            }
        };
        self.umm_effect(next, cx);
    }
    pub(super) fn mock_launch(
        &mut self,
        path: String,
        steam: Option<bool>,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        self.installation
            .manager
            .launch
            .start(Some(path), steam, now());
        if after {
            self.after_launch(true, cx);
        }
        cx.notify();
    }
    pub(super) fn mock_change(&mut self, cx: &mut Context<Self>) {
        let mut data = self.status.clone();
        data["status"]["managerInstalled"] = json!(false);
        self.change_finished(Ok(data), cx);
    }
}
