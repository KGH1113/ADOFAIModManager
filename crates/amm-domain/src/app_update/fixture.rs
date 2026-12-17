//! The update states the previews and the tests start from, one per scene name: `61-*` (the
//! Updates tab), `62-*` (the startup dialog), `63-*` (the update shown over a page) and `64-*`
//! (the AppImage notice). A scene fills the state the way the updater would have.
use super::{
    state::{Busy, Phase, State},
    types::{ErrorKind, UpdateError, Version},
};
use std::sync::LazyLock;

const KO: &str = "- Tauri 대신 네이티브 GPUI로 다시 만들었어요.\n- Linux AppImage를 다시 지원해요.\n- 업데이트 창이 저장한 언어로 표시돼요.";
const EN: &str = "- Native **GPUI** interface\n- Linux AppImage support\n- Update dialogs use your saved language.";
static LONG_KO: LazyLock<String> = LazyLock::new(|| format!("{KO}\n").repeat(8));
static LONG_EN: LazyLock<String> = LazyLock::new(|| format!("{EN}\n").repeat(8));

/// `state` with everything a scene decides set, and nothing else touched. `busy` says the
/// real work is locked, on top of what the scene itself holds.
pub fn apply(mut state: State, scene: &str, busy: bool) -> State {
    let (phase, status) = match scene {
        "62-hold" | "61-checking" => (Phase::Checking, "updates.checking"),
        "61-available" | "63-available" => (Phase::Available, "updates.available"),
        "61-manual" => (Phase::Idle, "updates.hintManual"),
        "61-notify" => (Phase::Idle, "updates.hintNotify"),
        "62-download" | "63-downloading" | "61-download" | "61-unknown" | "61-notes" => {
            (Phase::Downloading, "updates.downloading")
        }
        "62-installing" | "61-installing" => (Phase::Installing, "updates.installing"),
        "62-error" | "63-check-error" | "61-error" => (Phase::Error, "updates.error"),
        "63-retry" | "61-retry" => (Phase::Ready, "updates.error"),
        "62-ready" | "62-linux" | "62-notes" | "63-ready" | "63-settings" | "63-linux"
        | "61-ready" | "61-locked" | "61-linux" | "61-empty" => (Phase::Ready, "updates.ready"),
        "61-unchecked" => (Phase::Idle, "updates.hint"),
        _ => (Phase::Idle, "updates.current"),
    };
    state.phase = phase;
    state.error =
        (status == "updates.error").then(|| UpdateError::new(ErrorKind::Other, "preview"));
    state.checked = status == "updates.current";
    match status {
        "updates.hint" => state.automatic = true,
        "updates.hintNotify" => (state.automatic, state.notify) = (false, true),
        "updates.hintManual" => (state.automatic, state.notify) = (false, false),
        _ => {}
    }
    let available = matches!(
        phase,
        Phase::Available | Phase::Downloading | Phase::Ready | Phase::Installing
    ) || scene == "62-error";
    state.available = available.then(|| Version::new(0, 3, 3));
    state.startup = matches!(
        scene,
        "62-hold" | "62-download" | "62-ready" | "62-notes" | "62-linux"
    );
    state.progress =
        (phase == Phase::Downloading).then_some((42, (scene != "61-unknown").then_some(100)));
    state.needs_admin = matches!(scene, "62-linux" | "61-linux" | "63-linux");
    state.enabled = scene != "61-disabled";
    state.busy = Busy {
        engine: busy || scene == "61-locked",
        ..Busy::default()
    };
    state.notes = (available && scene != "61-empty").then(|| {
        match (scene, state.language.as_str()) {
            ("61-notes", "ko") => LONG_KO.as_str(),
            ("61-notes", _) => LONG_EN.as_str(),
            (_, "ko") => KO,
            _ => EN,
        }
        .to_owned()
    });
    state.notes_open = scene == "62-notes";
    state
}

/// The state a scene shows, from nothing: for the tests of what the screens derive from it.
pub fn state(scene: &str, language: &str, busy: bool) -> State {
    let base = State::new(
        Version::new(0, 3, 2),
        language.into(),
        None,
        true,
        true,
        false,
    );
    apply(base, scene, busy)
}
