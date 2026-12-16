//! Interpret the model's installation plan on the shared runtime. A completion
//! callback claims the next operation synchronously, including token cleanup.
use super::*;
use amm_domain::{catalog::CatalogMod, engine::EngineResponse, installation::Manager};
use amm_effects::{
    Runtime,
    engine::{Action, EngineRequest},
};
use model::recommendations::{Effect, Flow};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

#[derive(Default)]
pub(super) struct Batch {
    pub flow: Flow,
    pub error: Option<(&'static str, String)>,
    pub details: bool,
    manager: Manager,
    element: bool,
    pub scroll: ScrollHandle,
}
fn request_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("welcome-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}
pub(super) async fn engine(
    runtime: &Runtime,
    request: EngineRequest,
) -> Result<EngineResponse, String> {
    let name = serde_json::json!(request.action);
    let raw = amm_effects::engine_request(runtime, request).await?;
    parse_reply(name.as_str().unwrap_or_default(), raw)
}
pub(super) fn parse_reply(action: &str, raw: serde_json::Value) -> Result<EngineResponse, String> {
    let code = raw["errorCode"]
        .as_str()
        .or_else(|| raw["error"].as_str())
        .unwrap_or("engine_invalid_response")
        .to_owned();
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    amm_domain::engine::parse_for(action, raw, now).map_err(|error| match error {
        amm_domain::engine::ResponseError::Failed(f)
            if !matches!(
                code.as_str(),
                "game_running" | "invalid_game" | "choose_game"
            ) =>
        {
            let mut lines = vec![code];
            for value in [Some(f.message), f.path, f.detail].into_iter().flatten() {
                if !value.is_empty() && !lines.contains(&value) {
                    lines.push(value);
                }
            }
            if let Some(rollback) = f.rolled_back {
                lines.push(format!("rolledBack={rollback}"));
            }
            lines.join("\n")
        }
        _ => code,
    })
}
pub(super) fn start(s: &mut Shell, keys: &[Mod], all: bool, cx: &mut Context<Shell>) {
    if s.locked() {
        return;
    }
    #[cfg(debug_assertions)]
    if s.preview {
        preview::install(s, keys, cx);
        return;
    }
    let g = game(s);
    if s.preview || !g.installed || g.game_running {
        return;
    }
    let b = &mut s.onboarding.batch;
    b.manager.game = Some(g);
    b.element = keys == [Mod::Element];
    if let Some(effect) = b.flow.begin(&mut b.manager, keys, all) {
        drive(s, effect, cx)
    }
}
pub(super) fn cancel(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.preview {
        s.onboarding.batch.flow.active = None;
        s.busy = None;
        cx.notify();
        return;
    }
    if let Some(id) = s.onboarding.batch.flow.cancel().map(str::to_owned) {
        let backend = s.backend.clone();
        s.read_async(
            cx,
            async move { amm_effects::cancel_download(&backend, id).await },
            |_, _, _| {},
        )
        .detach();
    }
}
enum Reply {
    Game(Box<Installation>),
    Catalog(Vec<CatalogMod>),
    Download(String),
    Inspect(amm_domain::engine::Inspection),
    Changed(Box<Installation>, serde_json::Value),
    Configured,
    Cleaned,
}
async fn execute(runtime: Arc<Runtime>, effect: Effect) -> Result<Reply, String> {
    let mut req = EngineRequest::only(Action::Status);
    match effect {
        Effect::Load(path) => req.game_path = Some(path),
        Effect::Catalog => {
            return amm_domain::catalog::parse_list(amm_effects::net::downloads::catalog().await?)
                .map(Reply::Catalog)
                .map_err(|e| e.to_string());
        }
        Effect::Download { url, request_id } => {
            return amm_effects::download_mod(&runtime, url, request_id)
                .await
                .map(Reply::Download);
        }
        Effect::Inspect { path, token } => {
            req.action = Action::Inspectmod;
            req.game_path = Some(path);
            req.download_token = Some(token);
        }
        Effect::Install { path, token } => {
            req.action = Action::Installmod;
            req.game_path = Some(path);
            req.download_token = Some(token);
        }
        Effect::Enable { path, id } => {
            req.action = Action::Setmodenabled;
            req.game_path = Some(path);
            req.mod_id = Some(id);
            req.enabled = Some(true);
        }
        Effect::Configure { path, setup } => {
            req.action = Action::Onboardingsetup;
            req.game_path = Some(path);
            req.preset_kind = serde_json::json!(setup).as_str().map(str::to_owned);
        }
        Effect::Cleanup(tokens) => {
            for token in tokens {
                let _ = amm_effects::discard_download(&runtime, token).await;
            }
            return Ok(Reply::Cleaned);
        }
        Effect::Finished(_) => unreachable!(),
    }
    let action = serde_json::json!(req.action);
    let action = action.as_str().unwrap_or_default();
    let raw = amm_effects::engine_request(&runtime, req).await?;
    let mods = if matches!(action, "installmod" | "setmodenabled") {
        raw["mods"].clone()
    } else {
        serde_json::Value::Null
    };
    let response = parse_reply(action, raw)?;
    Ok(match action {
        "status" => Reply::Game(Box::new(response.into())),
        "inspectmod" => Reply::Inspect(response.mod_inspection.ok_or("engine_invalid_response")?),
        "onboardingsetup" => Reply::Configured,
        _ => Reply::Changed(Box::new(response.into()), mods),
    })
}
fn drive(s: &mut Shell, effect: Effect, cx: &mut Context<Shell>) {
    if let Effect::Finished(ok) = effect {
        let b = &mut s.onboarding.batch;
        let next = ok && b.element;
        let message = b.manager.operations.error_key();
        b.manager.game = None;
        if let Some(key) = message {
            b.details = false;
            b.error = Some((key, b.manager.operations.error.take().unwrap_or_default()))
        }
        s.refresh(cx);
        if next {
            keys::seed(s, cx)
        }
        return;
    }
    s.operate(
        "onboarding.recommend.installing",
        cx,
        execute(s.backend.clone(), effect),
        |s, result, cx| {
            // Keep the original launch/account snapshot, but publish installed
            // mods before enabling Next. A later refresh may finish after the
            // click that decides whether the JRP editor is part of the route.
            if let Ok(Reply::Changed(g, mods)) = &result
                && mods.is_array()
                && g.game_path.as_deref() == s.game_path()
            {
                s.status["mods"] = mods.clone();
                s.sync_installation();
            }
            let b = &mut s.onboarding.batch;
            let effect = match result {
                Ok(Reply::Game(g)) => b.flow.loaded(*g),
                Ok(Reply::Catalog(items)) => b.flow.catalog(&items, request_id),
                Ok(Reply::Download(token)) => b.flow.downloaded(token),
                Ok(Reply::Inspect(i)) => b.flow.inspected(&i, request_id),
                Ok(Reply::Changed(g, _)) => b.flow.changed(*g),
                Ok(Reply::Configured) => b.flow.configured(),
                Ok(Reply::Cleaned) => b.flow.cleaned(&mut b.manager),
                Err(reason) => b.flow.fail(reason),
            };
            drive(s, effect, cx)
        },
    );
}

pub(super) fn error_dialog(s: &Shell, cx: &Context<Shell>) -> Option<AnyElement> {
    let b = &s.onboarding.batch;
    let (message, detail) = b.error.as_ref()?;
    let weak = cx.weak_entity();
    let body = column()
        .gap(u(14.))
        .when(*message != "operation.failed", |e| {
            e.child(muted(s.t(message)))
        })
        .child(
            row()
                .id("recommendation-details")
                .gap(u(4.))
                .cursor_pointer()
                .child(icon(
                    if b.details { "down" } else { "right" },
                    14.,
                    FOREGROUND,
                ))
                .child(s.t("operation.details"))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.onboarding.batch.details = !s.onboarding.batch.details;
                    cx.notify()
                })),
        )
        .when(b.details, |e| {
            e.child(
                scroll_area("failure-details")
                    .max_h(u(160.))
                    .h_auto()
                    .child(muted(detail.clone())),
            )
        })
        .child(row().justify_end().child(button(
            "close-failure",
            Variant::Secondary,
            ButtonSize::Normal,
            None,
            s.t("common.close"),
            true,
            cx.listener(|s, _, _, cx| {
                s.onboarding.batch.error = None;
                cx.notify()
            }),
        )));
    Some(
        dialog(
            s.t("operation.failed"),
            s.t("common.close"),
            body,
            false,
            move |_, cx| {
                let _ = weak.update(cx, |s, cx| {
                    s.onboarding.batch.error = None;
                    cx.notify()
                });
            },
        )
        .into_any_element(),
    )
}
