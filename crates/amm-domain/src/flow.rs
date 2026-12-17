//! 기능 사이의 연결("X가 끝나면 Y"). 한 기능이 다른 기능의 상태를 바꾸거나 다른 기능의 값을
//! 읽어야 하는 규칙은 모두 여기에만 쓴다. 규칙마다 무엇이 일으키고 무엇을 하는지 한 줄로 적는다.
use crate::{
    app::{Action, AppState, Effect},
    app_update,
    env::Env,
    game, logs, mods, settings, ui,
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

    effects.extend(catalog(state, action, env));
    effects.extend(mods(state, action, env));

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

// ── mods ──

/// The rules between the Mods page and the rest. They run last, so they see what the other
/// rules changed.
fn mods(state: &mut AppState, action: &Action, env: &Env) -> Vec<Effect> {
    let mut effects = vec![];
    // Game(StatusTick): the window is active, so a finished move's toast starts its 4.5 s.
    if matches!(action, Action::Game(game::Action::StatusTick)) {
        effects.extend(run(state, mods::Action::WindowActive, env));
    }

    // Mods(...): what the Mods update left for other features.
    let out = std::mem::take(&mut state.mods.outbox);
    // The engine sent a newer mod list: the game status takes it.
    if let Some(list) = out.list {
        state.game.set_mod_list(list.mods, list.app_mods);
    }
    // A mod command found the game running: the game status knows it now.
    if out.game_running {
        state.game.set_game_running(true);
        state.game.touch();
    }
    // The mods changed, and the UMM log with them: read the log again.
    if out.logs_stale {
        let stale = logs::update(&mut state.logs, logs::Action::Invalidate, env);
        effects.extend(stale.into_iter().map(Effect::Logs));
    }
    // The success notice and the finished-move toast end after 4.5 s.
    for timer in out.timers {
        let then = match timer {
            mods::state::Timer::Notice(seq) => mods::Action::NoticeTick(seq),
            mods::state::Timer::MoveDone(seq) => mods::Action::MoveDoneTick(seq),
        };
        effects.push(Effect::After {
            delay_ms: 4500,
            then: Box::new(Action::Mods(then)),
        });
    }

    // Any action: the game changed (a status, a mod list, a running check), so the Mods page
    // gets a new copy and decides what that means for its prompts and its list.
    if !state.mods.game.matches(&state.game) {
        let game = Box::new(mods::state::Game::of(&state.game));
        effects.extend(run(state, mods::Action::GameChanged(game), env));
    }
    effects
}

fn run(state: &mut AppState, action: mods::Action, env: &Env) -> Vec<Effect> {
    let started = mods::update(&mut state.mods, action, env);
    started.into_iter().map(Effect::Mods).collect()
}
