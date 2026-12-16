//! Reading the game log and the UMM log with the engine.
use crate::{
    Runtime,
    engine::{Action, EngineRequest},
    engine_request,
};
use amm_domain::{
    engine::parse,
    logs::{GameLog, LogSource},
};

fn request(source: LogSource, game_path: &str) -> EngineRequest {
    let mut request = EngineRequest::only(match source {
        LogSource::Game => Action::Gamelog,
        LogSource::Umm => Action::Logtail,
    });
    request.game_path = Some(game_path.into());
    request
}

pub async fn read(
    runtime: &Runtime,
    source: LogSource,
    game_path: &str,
) -> Result<GameLog, String> {
    let response = engine_request(runtime, request(source, game_path)).await?;
    let data = parse(response).map_err(|e| e.to_string())?;
    if !data.ok {
        return Err(data
            .error_code
            .or(data.error)
            .unwrap_or_else(|| "operation.failed".into()));
    }
    Ok(data.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_source_uses_its_own_protocol_action() {
        for source in [LogSource::Game, LogSource::Umm] {
            let request = request(source, "fixture");
            assert_eq!(request.game_path.as_deref(), Some("fixture"));
            assert!(matches!(
                (source, request.action),
                (LogSource::Game, Action::Gamelog) | (LogSource::Umm, Action::Logtail)
            ));
        }
    }
}
