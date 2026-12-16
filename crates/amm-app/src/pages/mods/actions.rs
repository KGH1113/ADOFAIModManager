use super::*;
use amm_domain::{
    catalog,
    engine::{EngineResponse, ResponseError, parse_for},
    installation::{Code, Command, Failure, Operation},
};
use amm_effects::engine::EngineRequest;
use serde_json::json;
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) async fn request(
    backend: Arc<amm_effects::Runtime>,
    args: Value,
) -> Result<Value, String> {
    let request: EngineRequest = serde_json::from_value(args).map_err(|e| e.to_string())?;
    amm_effects::engine_request(&backend, request).await
}

pub(super) fn checked(
    action: &str,
    result: Result<Value, String>,
) -> Result<EngineResponse, Box<Failure>> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let reply = result.map_err(|e| Box::new(Failure::desktop(&e, now)))?;
    parse_for(action, reply, now).map_err(|e| match e {
        ResponseError::Failed(f) => f,
        ResponseError::Schema(e) => Box::new(Failure::desktop(&e.to_string(), now)),
        ResponseError::MissingPayload => Box::new(Failure::desktop("operation.failed", now)),
    })
}

pub(super) fn message(f: &Failure) -> String {
    match f.code {
        Code::GameRunning => "game_running",
        Code::GameNotFound => "invalid_game",
        Code::AppFilesMissing => "umm.failure.app_files_missing.reason",
        Code::EngineTimeout => "umm.failure.engine_timeout.reason",
        _ => return f.message.clone(),
    }
    .into()
}

pub(super) fn fail(s: &mut Shell, error: String) {
    if error == "game_running" {
        s.status["gameRunning"] = json!(true);
        s.installation.manager.set_running(true);
    }
    if error != "cancelled" {
        s.mods.error = Some(error);
    }
}

/// Mod commands do not report launch state. Only replace their part of the snapshot.
pub(super) fn apply_list(s: &mut Shell, mut data: Value) {
    if let Some(path) = data["status"]["appPath"].as_str()
        && s.game_path() != Some(path)
    {
        return;
    }
    for key in ["mods", "appMods"] {
        if let Some(value) = data.get_mut(key) {
            s.status[key] = value.take();
        } else if let Some(map) = s.status.as_object_mut() {
            map.remove(key);
        }
    }
    s.sync_installation();
}

pub(super) fn refresh_list(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.locked() || s.preview {
        return;
    }
    let Some(path) = s
        .game_path()
        .filter(|_| s.status["detected"] == true)
        .map(str::to_owned)
    else {
        return;
    };
    let args = json!({"action":"mods","gamePath":path});
    s.mods.list_task =
        Some(
            s.read_async(cx, request(s.backend.clone(), args), move |s, result, _| {
                s.mods.list_task = None;
                if s.game_path() != Some(&path) || s.busy.is_some() {
                    return;
                }
                match checked("mods", result.clone()) {
                    Ok(_) => {
                        if let Ok(data) = result {
                            apply_list(s, data)
                        }
                    }
                    Err(failure) => fail(s, message(&failure)),
                }
            }),
        );
}

pub(super) fn change(s: &mut Shell, item: &InstalledMod, remove: bool, cx: &mut Context<Shell>) {
    if !can_change(s) || s.preview || !s.mods.installed().contains(item) {
        return;
    }
    let op = if remove {
        Operation::Remove(item)
    } else {
        Operation::Toggle(item)
    };
    let Some(Command::Engine(args)) = s.mods.manager().begin(op) else {
        return;
    };
    s.mods.list_task = None;
    s.mods.notice = None;
    s.operate(
        "operation.busy",
        cx,
        request(s.backend.clone(), args),
        move |s, result, cx| {
            s.mods.removing = None;
            let action = if remove { "removemod" } else { "setmodenabled" };
            match checked(action, result.clone()) {
                Ok(_) => {
                    if let Ok(data) = result {
                        apply_list(s, data);
                    }
                    s.logs.invalidate();
                    s.refresh(cx);
                }
                Err(failure) => fail(s, message(&failure)),
            }
        },
    );
}

pub(super) fn check_updates(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview || s.locked() || s.mods.catalog_task.is_some() || s.mods.installed().is_empty() {
        return;
    }
    s.mods.catalog_task = Some(s.read_async(
        cx,
        async {
            let mut result = fetch_catalog().await;
            for _ in 0..catalog::QUERY.retries {
                if result.is_ok() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                result = fetch_catalog().await;
            }
            result
        },
        |s, result, _| {
            s.mods.catalog_task = None;
            match result {
                Ok(items) => s.mods.set_catalog(items),
                Err(_) => {
                    s.mods.catalog_failed = true;
                    s.mods.rebuild_badges();
                }
            }
        },
    ));
    cx.notify()
}

async fn fetch_catalog() -> Result<Vec<CatalogMod>, String> {
    let raw = amm_effects::net::downloads::catalog().await?;
    catalog::parse_list(raw).map_err(|e| e.to_string())
}
