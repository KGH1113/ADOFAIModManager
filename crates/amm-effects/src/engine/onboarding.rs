//! What the welcome guide asks of the engine, of the catalog and of ElementNote's files: the
//! recommended-mods install, the saved keys, and the shortcut that opens UMM.
use crate::{
    Runtime,
    engine::{Action, EngineRequest},
    engine_request,
    storage::element_note,
    tuf_api,
};
use amm_domain::{
    catalog,
    engine::{EngineResponse, ResponseError, parse_for},
    onboarding::{
        Step,
        action::Reply,
        editor::Data,
        element,
        keys::{KeyViewerStyle, UmmShortcut},
        recommendations::Effect as Install,
    },
};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

/// An engine reply that is not a success is an error: the code, then what the engine said about
/// it, one fact per line, which the failure dialog shows as its details.
pub fn parse_reply(action: &str, raw: Value) -> Result<EngineResponse, String> {
    let code = raw["errorCode"]
        .as_str()
        .or_else(|| raw["error"].as_str())
        .unwrap_or("engine_invalid_response")
        .to_owned();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    parse_for(action, raw, now).map_err(|error| match error {
        ResponseError::Failed(f)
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

async fn call(runtime: &Runtime, request: EngineRequest) -> Result<EngineResponse, String> {
    let name = serde_json::json!(request.action);
    let raw = engine_request(runtime, request).await?;
    parse_reply(name.as_str().unwrap_or_default(), raw)
}

fn request(action: Action, game_path: String) -> EngineRequest {
    let mut request = EngineRequest::only(action);
    request.game_path = Some(game_path);
    request
}

/// What a step of the install asks the engine, and how its answer is read.
enum Kind {
    Status,
    Inspect,
    Change,
    Configure,
}

/// Run one step of the recommended-mods install.
pub async fn install_step(runtime: &Runtime, step: Install) -> Result<Reply, String> {
    let (kind, request) = match step {
        Install::Load(path) => (Kind::Status, request(Action::Status, path)),
        Install::Catalog => {
            return catalog::parse_list(tuf_api::catalog().await?)
                .map(Reply::Catalog)
                .map_err(|e| e.to_string());
        }
        Install::Download { url, request_id } => {
            return crate::download_mod(runtime, url, request_id)
                .await
                .map(Reply::Download);
        }
        Install::Inspect { path, token } => {
            let mut req = request(Action::Inspectmod, path);
            req.download_token = Some(token);
            (Kind::Inspect, req)
        }
        Install::Install { path, token } => {
            let mut req = request(Action::Installmod, path);
            req.download_token = Some(token);
            (Kind::Change, req)
        }
        Install::Enable { path, id } => {
            let mut req = request(Action::Setmodenabled, path);
            req.mod_id = Some(id);
            req.enabled = Some(true);
            (Kind::Change, req)
        }
        Install::Configure { path, setup } => {
            let mut req = request(Action::Onboardingsetup, path);
            req.preset_kind = serde_json::json!(setup).as_str().map(str::to_owned);
            (Kind::Configure, req)
        }
        Install::Cleanup(tokens) => {
            for token in tokens {
                let _ = crate::discard_download(runtime, token).await;
            }
            return Ok(Reply::Cleaned);
        }
        Install::Finished(_) => unreachable!("a finished install sends no request"),
    };
    let response = call(runtime, request).await?;
    Ok(match kind {
        Kind::Status => Reply::Game(Box::new(response.into())),
        Kind::Inspect => Reply::Inspect(response.mod_inspection.ok_or("engine_invalid_response")?),
        Kind::Configure => Reply::Configured,
        Kind::Change => {
            let mods = response.mods.clone();
            Reply::Changed(Box::new(response.into()), Some(mods))
        }
    })
}

fn read_note() -> Result<element::SavedKeys, String> {
    let keys = element_note::element_note_keys()?;
    Ok(element::SavedKeys {
        tab: keys.tab,
        layouts: keys.layouts,
    })
}

/// Read the saved keys the step edits: the shortcut and the JRP keys from the engine,
/// ElementNote's from its file.
pub async fn load_keys(
    runtime: &Runtime,
    step: Step,
    game_path: Option<String>,
) -> Result<Data, String> {
    if step == Step::ElementKeys {
        return read_note().map(|v| Data::Note(v.merged()));
    }
    let path = game_path.ok_or("choose_game")?;
    if step == Step::KeyBindings {
        call(runtime, request(Action::Jrpkeys, path))
            .await?
            .key_bindings
            .map(Data::Jrp)
            .ok_or_else(|| "engine_invalid_response".into())
    } else {
        call(runtime, request(Action::Ummshortcut, path))
            .await?
            .umm_shortcut
            .map(Data::Shortcut)
            .ok_or_else(|| "engine_invalid_response".into())
    }
}

pub async fn save_jrp(
    runtime: &Runtime,
    game_path: String,
    style: KeyViewerStyle,
    keys: Vec<u32>,
) -> Result<(), String> {
    let mut req = request(Action::Savejrpkeys, game_path);
    req.key_bindings = Some(keys.into_iter().map(|k| k as i32).collect());
    req.key_viewer_style = Some(style as u8);
    call(runtime, req).await.map(drop)
}

pub fn save_note(tab: &str, keys: Vec<String>) -> Result<(), String> {
    element_note::save_element_note_keys(tab.into(), keys, None)
}

/// Give ElementNote its first keys when it has none: hand 10K and foot 0K.
pub fn seed_note() -> Result<(), String> {
    if let Some((tab, keys, foot)) = read_note()?.seed() {
        element_note::save_element_note_keys(tab.into(), keys, Some(foot.into()))?;
    }
    Ok(())
}

pub async fn save_shortcut(
    runtime: &Runtime,
    game_path: String,
    shortcut: UmmShortcut,
) -> Result<Option<UmmShortcut>, String> {
    let mut req = request(Action::Saveummshortcut, game_path);
    req.shortcut_key = Some(shortcut.key_code);
    req.shortcut_modifiers = Some(shortcut.modifiers);
    Ok(call(runtime, req).await?.umm_shortcut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_domain::{
        Platform,
        onboarding::{
            editor::{Editor, code},
            keys::{self as binding, KeyBindings, KeyEditor, KeyViewerStyle as Style, STYLES},
        },
    };
    use serde_json::json;

    fn editor() -> Editor {
        Editor {
            jrp: Some(KeyEditor::open(
                KeyBindings {
                    style: Style::Key10,
                    layouts: Default::default(),
                },
                None,
            )),
            ..Default::default()
        }
    }

    #[test]
    fn failures_preserve_details_and_reject_empty_key_responses() {
        let e=parse_reply("installmod",json!({"ok":false,"detected":true,"errorCode":"access_denied","error":"Access denied","errorPath":"/fixture","errorDetail":"details","rolledBack":true})).unwrap_err();
        for field in ["access_denied", "/fixture", "details", "rolledBack=true"] {
            assert!(e.contains(field), "{e}");
        }
        for action in ["saveummshortcut", "jrpkeys", "inspectmod"] {
            assert!(parse_reply(action, json!({"ok":true,"detected":true})).is_err());
        }
    }

    #[test]
    fn styles_keep_drafts_and_retry_duplicate_key_assignments() {
        use Step::KeyBindings as JRP;
        let mut e = editor();
        assert_eq!(STYLES.map(|s| s as u8), [4, 8, 10, 12, 16]);
        e.choose(JRP, Style::Key4);
        e.select(JRP, 0);
        e.bind(JRP, &code("e"), Platform::Macos);
        e.select(JRP, 1);
        e.choose(JRP, Style::Key8);
        assert!(e.selected.is_none());
        e.choose(JRP, Style::Key4);
        let j = e.jrp.as_mut().unwrap();
        let first = j.save_request("/fixture").unwrap();
        assert_eq!(first["keyViewerStyle"], 4);
        assert_eq!(first["keyBindings"], json!([101, 101, 112, 61]));
        j.save_failed = true;
        assert!(e.board(false).unwrap().failed);
        let next = e.jrp.as_mut().unwrap().save_request("/fixture").unwrap();
        assert_eq!(first, next);
        let request: EngineRequest = serde_json::from_value(next).unwrap();
        assert!(matches!(request.action, Action::Savejrpkeys));
        assert_eq!(request.key_viewer_style, Some(4));
    }

    #[test]
    fn gpui_names_and_shortcut_requests_round_trip() {
        for (input, expected) in [
            ("f10", "F10"),
            ("1", "Digit1"),
            ("!", "Digit1"),
            ("a", "KeyA"),
            ("right", "ArrowRight"),
            ("?", "Slash"),
            ("numpad3", "Numpad3"),
        ] {
            assert_eq!(code(input), expected);
        }
        let modifiers = binding::Modifiers {
            ctrl: true,
            shift: true,
            alt: false,
            meta: false,
        };
        let k = UmmShortcut::capture(&code("k"), modifiers).unwrap();
        let request: EngineRequest = serde_json::from_value(k.save_request("/fixture")).unwrap();
        assert_eq!(request.shortcut_modifiers, Some(3));
        assert_eq!(request.shortcut_key.as_deref(), Some("K"));
        assert!(matches!(request.action, Action::Saveummshortcut));
    }

    #[test]
    fn the_typed_save_requests_carry_what_the_json_ones_did() {
        let mut j = editor().jrp.unwrap();
        let (style, keys) = j.save_keys().unwrap();
        let mut req = request(Action::Savejrpkeys, "/fixture".into());
        req.key_bindings = Some(keys.iter().map(|k| *k as i32).collect());
        req.key_viewer_style = Some(style as u8);
        let via_json: EngineRequest =
            serde_json::from_value(j.save_request("/fixture").unwrap()).unwrap();
        assert_eq!(req.key_bindings, via_json.key_bindings);
        assert_eq!(req.key_viewer_style, via_json.key_viewer_style);
    }
}
