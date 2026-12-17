//! 기능 사이의 연결("X가 끝나면 Y"). 한 기능이 다른 기능의 상태를 바꾸거나 다른 기능의 값을
//! 읽어야 하는 규칙은 모두 여기에만 쓴다. 규칙마다 무엇이 일으키고 무엇을 하는지 한 줄로 적는다.
use crate::{
    app::{Action, AppState, Effect},
    app_update,
    env::Env,
    game, logs, mods, onboarding, settings, ui,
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

    // ── ui ──

    // Any action: a timer the window asked for (the toast's) is scheduled here, because a
    // feature's effects cannot name the top-level `Action`.
    for (delay_ms, timer) in state.ui.take_timers() {
        effects.push(Effect::After {
            delay_ms,
            then: Box::new(Action::Ui(timer)),
        });
    }

    // Ui(Navigate): the page that was shown closes, the new one opens, and the game forgets its
    // menu and prompt. The order is the order the pages were told before this rule existed.
    if let Action::Ui(ui::Action::Navigate(page)) = action {
        effects.extend(navigate(state, *page, env));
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

    // A UMM job (install, update, repair, remove, restore) that finished replaces the game status
    // itself. The mod list and the log follow from it with no rule of their own: Mods through the
    // "the game changed" rule below, Logs through the "selected game" rule at the top.

    effects.extend(catalog(state, action, env));
    effects.extend(mods(state, action, env));
    // The welcome guide reads what the rules above left.
    effects.extend(onboarding(state, action, env));
    // What blocks an app update install reads what every rule above left, so it runs last.
    effects.extend(app_update_busy(state, env));

    effects
}

// ── ui ──

/// What opening `page` asks of the other features.
fn navigate(state: &mut AppState, page: ui::Page, env: &Env) -> Vec<Effect> {
    use crate::catalog::action::Action as Catalog;
    let before = state.ui.previous;
    let changed = page != before;
    let mut effects = vec![];
    state.ui.applied.clear();
    let game = |state: &mut AppState, action: game::Action| -> Vec<Effect> {
        state.ui.applied.push(action.name());
        let done = game::update(&mut state.game, action, env);
        done.into_iter().map(Effect::Game).collect()
    };
    let logs = |state: &mut AppState, action: logs::Action| -> Vec<Effect> {
        state.ui.applied.push(action.name());
        let done = logs::update(&mut state.logs, action, env);
        done.into_iter().map(Effect::Logs).collect()
    };
    let catalog = |state: &mut AppState, action: Catalog| -> Vec<Effect> {
        state.ui.applied.push(action.name());
        let done = crate::catalog::update::update(&mut state.catalog, action, env);
        done.into_iter().map(Effect::Catalog).collect()
    };
    let mods = |state: &mut AppState, action: mods::Action| -> Vec<Effect> {
        state.ui.applied.push(action.name());
        run(state, action, env)
    };
    effects.extend(game(state, game::Action::Navigated));
    if before == ui::Page::Logs && changed {
        effects.extend(logs(state, logs::Action::Close));
    }
    if before == ui::Page::Mods && changed {
        effects.extend(mods(state, mods::Action::Close));
    }
    if page == ui::Page::Logs && changed {
        effects.extend(logs(state, logs::Action::Open));
    }
    if before == ui::Page::Catalog && changed {
        effects.extend(catalog(state, Catalog::Close));
    }
    if page == ui::Page::Mods && changed {
        effects.extend(mods(state, mods::Action::Open));
    }
    if page == ui::Page::Catalog {
        effects.extend(catalog(state, Catalog::Open));
    }
    effects.extend(game(state, game::Action::DismissPrompt));
    effects
}

// ── app_update ──

/// Any action: what blocks installing an app update (work on the engine, a mod download, an
/// import waiting for a decision) follows the other features.
fn app_update_busy(state: &mut AppState, env: &Env) -> Vec<Effect> {
    let busy = app_update::Busy {
        engine: state.busy().is_some()
            || state.mods.busy()
            || state.game.loading
            || state.game.launch_pending(),
        mod_download: state.mods.download().is_some()
            || state.ui.busy == Some("catalog.downloading"),
        import_confirmation: state.mods.import_pending() || state.mods.queued() > 0,
    };
    if state.app_update.busy == busy {
        return vec![];
    }
    let set = app_update::update(
        &mut state.app_update,
        app_update::Action::SetBusy(busy),
        env,
    );
    set.into_iter().map(Effect::AppUpdate).collect()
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

    // Any action: what the rest of the window holds (the engine, a dialog, a launch, the guide),
    // as Mods needs it to decide what it may start.
    let gate = mods::state::Gate {
        busy: state.busy().is_some() || state.app_update.blocking(),
        modal: state.app_update.migration_open || state.ui.settings_open || state.game.modal(),
        launching: state.game.launch_pending(),
        onboarding: state.onboarding.open,
    };
    if gate != state.mods.gate {
        effects.extend(run(state, mods::Action::Gate(gate), env));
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

// ── onboarding ──

/// The rules between the welcome guide and the rest.
fn onboarding(state: &mut AppState, action: &Action, env: &Env) -> Vec<Effect> {
    use crate::onboarding::{Step, action::Action as Guide, state as guide};
    let mut effects = vec![];
    let guide_run = |state: &mut AppState, action: Guide| -> Vec<Effect> {
        let done = onboarding::update::update(&mut state.onboarding, action, env);
        done.into_iter().map(Effect::Onboarding).collect()
    };
    // Onboarding(Started): a first run (neither seen nor finished) opens the guide, once, and
    // the settings remember that it was seen. A preview scene opens its own.
    if matches!(action, Action::Onboarding(Guide::Started))
        && !env.preview
        && onboarding::first_run(&state.settings.prefs)
    {
        effects.extend(guide_run(state, Guide::Open));
        let seen = settings::update::update(&mut state.settings, settings::Action::SeeWelcome, env);
        effects.extend(seen.into_iter().map(Effect::Settings));
    }
    // Settings(Replay): the guide starts again from its first page.
    if matches!(action, Action::Settings(settings::Action::Replay)) {
        effects.extend(guide_run(state, Guide::Replay));
    }

    // What the guide left for other features.
    let out = std::mem::take(&mut state.onboarding.outbox);
    // The install reported the mods it put in the game: the game status takes the list.
    if let Some(mods) = out.mods {
        state.game.set_mods(mods);
        state.game.touch();
    }
    // Onboarding(Finish): the settings remember that the guide is done.
    if out.completed {
        let done =
            settings::update::update(&mut state.settings, settings::Action::CompleteGuide, env);
        effects.extend(done.into_iter().map(Effect::Settings));
    }

    // Any action: the game and what holds the window, as the guide needs them.
    let path = state
        .game
        .app_path()
        .or(state.settings.prefs.game_path.as_deref());
    let known = &state.onboarding.game;
    if known.installation != state.game.installation || known.path.as_deref() != path {
        let game = guide::Game {
            installation: state.game.installation.clone(),
            path: path.map(str::to_owned),
        };
        effects.extend(guide_run(state, Guide::GameChanged(Box::new(game))));
    }
    let blocking = state.app_update.blocking();
    let gate = guide::Gate {
        held: state.game.hold().is_some() || state.mods.locked() || blocking,
        modal: blocking
            || state.app_update.migration_open
            || state.mods.modal()
            || state.ui.settings_open
            || state.game.modal(),
    };
    if gate != state.onboarding.gate {
        effects.extend(guide_run(state, Guide::Gate(gate)));
    }
    // The manual guide of the launch option was opened during the install step. Continuing is
    // offered even if the person closes it without the "continue" button.
    let manual = state.game.umm.dialog == Some(crate::game::umm::Dialog::Manual);
    let ob = &state.onboarding;
    if ob.open && ob.flow.step == Step::Installation && !ob.manual_seen && manual {
        effects.extend(guide_run(state, Guide::ManualSeen));
    }

    // Onboarding(...): read the game status again, for the beta guide's watch (unless a read is
    // running or something holds the window) or after an install.
    let check = out.check_game && !env.preview && !state.onboarding.locked() && !state.game.loading;
    if check || out.refresh_game && !env.preview {
        let target = game::action::Target {
            game_path: state.settings.prefs.game_path.clone(),
            account: state.settings.prefs.account.clone(),
        };
        let read = game::update(&mut state.game, game::Action::RefreshStatus(target), env);
        effects.extend(read.into_iter().map(Effect::Game));
    }

    // A timer the guide asked for (the beta watch) is scheduled here, because a feature's
    // effects cannot name the top-level `Action`.
    for (delay_ms, timer) in state.onboarding.take_timers() {
        effects.push(Effect::After {
            delay_ms,
            then: Box::new(Action::Onboarding(timer)),
        });
    }
    effects
}
