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

    effects.extend(catalog(state, action, env));

    effects
}

// ── catalog ──

/// Catalog(ListLoaded): hand the new list to Mods, which compares installed versions against it.
fn catalog(state: &mut AppState, action: &Action, env: &Env) -> Vec<Effect> {
    use crate::{catalog::action::Action as CatalogAction, mods};
    let Action::Catalog(CatalogAction::ListLoaded {
        result: Ok(items), ..
    }) = action
    else {
        return vec![];
    };
    // A list that update threw away as outdated is not the one Mods should see.
    if state.catalog.list.data.as_ref() != Some(items) {
        return vec![];
    }
    let set = mods::action::Action::SetCatalog(items.clone());
    mods::update::update(&mut state.mods, set, env)
        .into_iter()
        .map(Effect::Mods)
        .collect()
}
