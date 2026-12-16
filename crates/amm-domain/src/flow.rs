//! 기능 사이의 연결("X가 끝나면 Y"). 한 기능이 다른 기능의 상태를 바꾸거나 다른 기능의 값을
//! 읽어야 하는 규칙은 모두 여기에만 쓴다. 규칙마다 무엇이 일으키고 무엇을 하는지 한 줄로 적는다.
use crate::{
    app::{Action, AppState, Effect},
    env::Env,
    logs,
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

    // ── game ──

    // Any action: a timer the game asked for (a notice's, the "done" toast's) is scheduled here,
    // because a feature's effects cannot name the top-level `Action`.
    for (delay_ms, timer) in state.game.take_timers() {
        effects.push(Effect::After {
            delay_ms,
            then: Box::new(Action::Game(timer)),
        });
    }

    // wave D: a UMM job (install, update, repair, remove, restore) that finished replaces the game
    // status itself; the mod list and the log follow from it today (the mods page reads the new
    // snapshot, the log rule above catches a new game). When mods and logs have a refresh action,
    // the rule "Game::UmmFinished / ChangeFinished ⇒ refresh them" belongs here.

    effects
}
