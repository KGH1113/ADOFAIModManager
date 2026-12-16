//! Debug scenes for the Logs page (`AMM_PREVIEW=mods:60-*`): they fill `app.logs` the way
//! loading a log would, without asking the engine.
use crate::shell::Shell;
use amm_domain::logs::{GameLog, LogSource};

const GAME: &str = "/Preview/ADanceOfFireAndIce.app";

pub(crate) fn scene(s: &mut Shell, state: &str) {
    let logs = &mut s.app.logs;
    logs.open = true;
    if state == "missing" {
        return;
    }
    logs.selected = Some(GAME.into());
    logs.game_path = Some(GAME.into());
    if state == "umm" {
        logs.source = LogSource::Umm;
    }
    match state {
        "hold" => logs.loading = true,
        "error" => logs.result = Some(Err("operation.failed".into())),
        _ => logs.result = Some(Ok(GameLog {
            exists: state != "empty",
            path: Some("/Preview/Log.txt".into()),
            text: "[Preview] Game started\n[Preview] Unity Mod Manager loaded\n[Preview] No errors"
                .into(),
        })),
    }
}
