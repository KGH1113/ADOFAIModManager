//! 기능 사이의 연결("X가 끝나면 Y"). 한 기능이 다른 기능의 상태를 바꾸거나 다른 기능의 값을
//! 읽어야 하는 규칙은 모두 여기에만 쓴다. 규칙마다 무엇이 일으키고 무엇을 하는지 한 줄로 적는다.
use crate::{
    app::{Action, AppState, Effect},
    app_update,
    env::Env,
    logs, settings, ui,
};

/// 기능의 `update`가 끝난 뒤 불린다. `action`은 방금 처리한 Action이다.
pub fn after(state: &mut AppState, action: &Action, env: &Env) -> Vec<Effect> {
    let mut effects = vec![];

    // 어떤 Action이든: 감지된 게임이 바뀌었으면 로그에 알려, 열린 로그 페이지가 새 게임을 읽게 한다.
    if state.game.selected_path() != state.logs.selected.as_deref() {
        let path = state.game.selected_path().map(str::to_owned);
        let changed = logs::update(&mut state.logs, logs::Action::GameChanged(path), env);
        effects.extend(changed.into_iter().map(Effect::Logs));
    }

    // Logs(Copy): 복사 표시를 2초 뒤에 지운다.
    if matches!(action, Action::Logs(logs::Action::Copy)) && state.logs.copied {
        effects.push(Effect::After {
            delay_ms: 2000,
            then: Box::new(Action::Logs(logs::Action::CopiedTick(state.logs.copy_seq))),
        });
    }

    // ── settings and app_update ──

    // Any action: what the saved settings say about updates reaches the state machine, once.
    // A preview scene brings its own update state and keeps it.
    if !env.preview {
        let prefs = &state.settings.prefs;
        let language = state.settings.locale.language().to_owned();
        let wanted = [
            (language != state.app_update.language)
                .then_some(app_update::Action::SetLanguage(language)),
            (prefs.auto_update != state.app_update.automatic)
                .then_some(app_update::Action::SetAutomatic(prefs.auto_update)),
            (prefs.update_notify != state.app_update.notify)
                .then_some(app_update::Action::SetNotify(prefs.update_notify)),
        ];
        for action in wanted.into_iter().flatten() {
            let changed = app_update::update(&mut state.app_update, action, env);
            effects.extend(changed.into_iter().map(Effect::AppUpdate));
        }
    }

    // Settings(Replay): the guide takes over the window, so the settings dialog closes.
    if matches!(action, Action::Settings(settings::Action::Replay)) {
        let closed = ui::update(&mut state.ui, ui::Action::CloseSettings, env);
        effects.extend(closed.into_iter().map(Effect::Ui));
    }

    // AppUpdate(OpenDownloadPage): the AppImage migration notice's button opens the downloads.
    if matches!(
        action,
        Action::AppUpdate(app_update::Action::OpenDownloadPage)
    ) {
        effects.push(Effect::OpenUrl(app_update::state::DOWNLOAD_PAGE.into()));
    }

    effects
}
