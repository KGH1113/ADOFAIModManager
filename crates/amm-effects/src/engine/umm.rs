//! UMM jobs and the Steam checks around them: install, update, repair, remove, restore, the
//! launch option, and the status read a job asks for.
use crate::{
    Runtime,
    engine::{self, Action, EngineRequest},
    engine_request,
};
use amm_domain::{
    engine::{EngineResponse, ResponseError, parse_for},
    game::{
        failure::Failure,
        umm::{Job, Run, STEAM_CHECK_MS, STEAM_POLL_MS},
    },
};
use serde_json::Value;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

async fn request(runtime: &Runtime, value: Value, elevated: bool) -> Result<Value, String> {
    let req: EngineRequest = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if elevated {
        // Only an explicit administrator retry of an install may enter the UAC bridge.
        if !matches!(req.action, Action::Install) || req.download_token.is_some() {
            return Err("elevation_unsupported: install".into());
        }
        #[cfg(windows)]
        return crate::engine_request_elevated(runtime, req).await;
        #[cfg(not(windows))]
        return Err("elevation_unsupported: platform".into());
    }
    engine_request(runtime, req).await
}

/// The engine's answer to `action` as a status snapshot, or why the job failed.
pub fn decode(
    action: &str,
    result: Result<Value, String>,
) -> Result<Box<EngineResponse>, Box<Failure>> {
    let raw = result.map_err(|e| Box::new(Failure::desktop(&e, timestamp())))?;
    parse_for(action, raw, timestamp())
        .map(Box::new)
        .map_err(|err| match err {
            ResponseError::Failed(f) => f,
            ResponseError::Schema(e) => Box::new(Failure::desktop(
                &format!("engine_invalid_response: {e}"),
                timestamp(),
            )),
            ResponseError::MissingPayload => Box::new(Failure::desktop(
                "engine_invalid_response: missing payload",
                timestamp(),
            )),
        })
}

/// Run one job in the engine.
pub async fn run(runtime: &Runtime, run: &Run) -> Result<Box<EngineResponse>, Box<Failure>> {
    let action = match run.job {
        Job::Option => "setlaunchoption",
        Job::Remove => "remove",
        Job::Restore => "restore",
        _ => "install",
    };
    decode(action, request(runtime, run.request(), run.elevated).await)
}

/// One status read of this game with this account. A job uses it before it goes on, so there is
/// no retry: the job asks again if it needs to.
pub async fn load_status(
    runtime: &Runtime,
    path: String,
    account: Option<String>,
) -> Result<Box<EngineResponse>, String> {
    let mut req = EngineRequest::only(Action::Status);
    req.game_path = Some(path);
    req.account_id = account.filter(|id| !id.is_empty());
    let raw = engine_request(runtime, req).await?;
    parse_for("status", raw, timestamp())
        .map(Box::new)
        .map_err(|e| format!("{e:?}"))
}

/// Whether the game and Steam run. Steam answering slowly counts as an error.
pub async fn running() -> Result<(bool, bool), String> {
    tokio::time::timeout(Duration::from_millis(STEAM_CHECK_MS), engine::running())
        .await
        .map_err(|_| "engine_timeout: gamerunning".to_string())?
}

/// The same check, a second later: the polls wait for Steam to quit or to come back.
pub async fn running_later() -> Result<(bool, bool), String> {
    tokio::time::sleep(Duration::from_millis(STEAM_POLL_MS)).await;
    running().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_domain::game::{
        State,
        failure::{Code, FileState},
        umm::{Kind, Source, can_elevate},
    };
    use amm_domain::{Platform, game::fixture};
    use serde_json::json;

    fn manager(scene: &str) -> State {
        let mut state = State::default();
        state.replace(amm_domain::engine::parse(fixture::snapshot(scene)).unwrap());
        state
    }

    #[test]
    fn bridge_request_contract_for_install_repair_update_remove_restore_and_admin_retry() {
        use amm_domain::game::umm::WriteOption;
        for job in [
            Job::Install,
            Job::Repair,
            Job::Update,
            Job::Remove,
            Job::Restore,
        ] {
            let req: EngineRequest =
                serde_json::from_value(job.request("/fixture", Some("1"), WriteOption::Auto))
                    .unwrap();
            assert_eq!(req.force_payload, job == Job::Repair);
            assert_eq!(req.account_id.as_deref(), Some("1"));
            assert!(req.download_token.is_none() && req.launch_option.is_none());
            assert!(match job {
                Job::Remove => matches!(req.action, Action::Remove),
                Job::Restore => matches!(req.action, Action::Restore),
                _ => matches!(req.action, Action::Install),
            });
        }
        let mut m = manager("21-windows");
        let run = |effect| {
            let Some(amm_domain::game::umm::Effect::Execute(run)) = effect else {
                panic!("Expected Execute, got {effect:?}")
            };
            let req: EngineRequest = serde_json::from_value(run.request()).unwrap();
            (req, run.elevated)
        };
        let (_, admin) = run(m.start_umm(Source::Page, Kind::Install, false));
        assert!(!admin);
        let f = decode(
            "install",
            Ok(
                json!({"ok":false,"detected":true,"errorCode":"access_denied","rolledBack":false,
        "errorPath":"/fixture/0Harmony.dll","errorDetail":"Denied"}),
            ),
        )
        .unwrap_err();
        assert_eq!(f.state, FileState::Partial);
        assert_eq!(f.path.as_deref(), Some("/fixture/0Harmony.dll"));
        assert_eq!(f.detail.as_deref(), Some("Denied"));
        assert!(can_elevate(Platform::Windows, Kind::Install, Some(&f)));
        assert!(!can_elevate(Platform::Windows, Kind::Option, Some(&f)));
        assert!(!can_elevate(Platform::Linux, Kind::Install, Some(&f)));
        assert!(!can_elevate(Platform::Macos, Kind::Repair, Some(&f)));
        m.umm_result(Err(f));
        assert!(m.umm.details_open);
        let (req, admin) = run(m.retry_elevated());
        assert!(admin && matches!(req.action, Action::Install) && req.download_token.is_none());
        assert!(m.retry_elevated().is_none());
        assert!(manager("22-installed").begin_change(Job::Remove).is_some());
    }

    #[test]
    fn transport_failures_and_a_running_game_take_distinct_paths() {
        for (raw, code) in [
            ("engine_missing: app", Code::AppFilesMissing),
            ("engine_timeout: test", Code::EngineTimeout),
            ("elevation_cancelled: test", Code::ElevationCancelled),
        ] {
            let f = decode("install", Err(raw.into())).unwrap_err();
            assert_eq!(f.code, code);
            assert_eq!(
                can_elevate(Platform::Windows, Kind::Repair, Some(&f)),
                code == Code::ElevationCancelled
            );
        }
        let mut m = manager("23-update-windows");
        m.start_umm(Source::Toast, Kind::Update, false);
        m.umm_result(Err(Box::new(Failure::desktop("game_running", 0))));
        assert_eq!(m.umm.phase, amm_domain::game::umm::Phase::Idle);
        assert!(!m.umm.details_open && !m.can_change(false));
        m.set_running(false);
        assert!(m.can_change(false) && !m.operations.busy());
    }
}
