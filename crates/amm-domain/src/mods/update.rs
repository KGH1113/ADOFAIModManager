use super::{
    action::{Action, ModList},
    app_mods::{Aftermath, Phase},
    effect::Effect,
    state::{Game, State, Timer},
};
use crate::{env::Env, installation::failure::Action as Fix};

const ISSUES: &str = "https://github.com/KGH1113/ADOFAIModManager/issues/new";
const RELEASES: &str = "https://github.com/KGH1113/ADOFAIModManager/releases/latest";

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    let mut effects = handle(state, action, env);
    effects.extend(settle(state, env));
    effects
}

fn handle(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    match action {
        Action::Open => {
            state.open = true;
            state.entered = false;
            vec![]
        }
        Action::Close => {
            state.open = false;
            state.entered = false;
            state.menu = false;
            vec![]
        }
        Action::GameChanged(game) => {
            game_changed(state, *game);
            vec![]
        }
        Action::Gate(gate) => {
            state.gate = gate;
            vec![]
        }
        Action::WindowActive => {
            if env.preview
                || state.moves.phase != Phase::Done
                || state.moves.result.is_none()
                || state.done_timer.is_some()
            {
                return vec![];
            }
            let seq = state.next();
            state.done_timer = Some(seq);
            state.outbox.timers.push(Timer::MoveDone(seq));
            vec![]
        }
        Action::ToggleMenu => {
            state.menu = !state.menu;
            vec![]
        }
        Action::CloseMenu => {
            state.menu = false;
            vec![]
        }
        Action::Refresh => {
            state.menu = false;
            if env.preview {
                return vec![];
            }
            state.list = None;
            vec![Effect::RefreshStatus]
        }
        Action::ShowFolder => {
            state.menu = false;
            match &state.game.mods_path {
                Some(path) if !env.preview => vec![Effect::ShowFolder(path.clone())],
                _ => vec![],
            }
        }
        Action::Toggle(item) => change(state, env, &item, false),
        Action::Remove(item) => change(state, env, &item, true),
        Action::AskRemove(item) => {
            state.removing = Some(*item);
            vec![]
        }
        Action::Escape => escape(state),
        Action::Add => {
            if env.preview || !state.can_change() {
                return vec![];
            }
            vec![Effect::ChooseArchive]
        }
        Action::Import(paths) => {
            state.imports.enqueue(paths);
            vec![]
        }
        Action::ConfirmImport => {
            if env.preview || state.gate.busy || state.busy() || state.game.running {
                return vec![];
            }
            let effect = state.imports.confirm(&mut state.ops);
            drive(state, effect)
        }
        Action::DownloadFromCatalog { slug, url, .. } => download(state, env, &slug, &url, None),
        Action::Update { release, installed } => {
            download(state, env, &release.id, &release.url, Some(&installed))
        }
        Action::CancelDownload => {
            if env.preview || state.cancelling {
                return vec![];
            }
            let Some(effect @ Effect::CancelDownload(_)) = state.imports.cancel_download() else {
                return vec![];
            };
            state.cancelling = true;
            vec![effect]
        }
        Action::CheckUpdates => {
            if env.preview
                || state.blocked()
                || state.checking.is_some()
                || state.game.mods.is_empty()
            {
                return vec![];
            }
            let seq = state.next();
            state.checking = Some(seq);
            vec![Effect::CheckUpdates { seq }]
        }
        Action::SetCatalog(items) => {
            state.set_catalog(items);
            vec![]
        }
        Action::AskMove => {
            if !state.blocked() {
                state.moves.confirm_open = true;
            }
            vec![]
        }
        Action::Move => start_move(state, env),
        Action::MoveLater => {
            state.moves.dismissed = true;
            vec![]
        }
        Action::DismissMove => {
            state.moves.dismiss();
            vec![]
        }
        Action::OpenGuide => {
            state.moves.details_open = true;
            vec![]
        }
        Action::ToggleDetails => {
            state.details = !state.details;
            vec![]
        }
        Action::Fix(fix) => fix_move(state, env, fix),
        Action::CopyReport(text) => {
            if state.blocked() || state.moves.failure.is_none() {
                return vec![];
            }
            state.copied = true;
            vec![Effect::Copy(text)]
        }

        Action::Listed {
            seq,
            game_path,
            result,
        } => {
            // A newer read or a command replaced the one this answer belongs to.
            if state.list != Some(seq) {
                return vec![];
            }
            state.list = None;
            if state.game.path.as_deref() != Some(game_path.as_str())
                || state.gate.busy
                || state.busy()
            {
                return vec![];
            }
            match result {
                Ok(list) => accept_list(state, *list),
                Err(error) => fail(state, error),
            }
            vec![]
        }
        Action::Changed(result) => {
            state.ops.finish(None);
            state.removing = None;
            match result {
                Ok(list) => {
                    accept_list(state, *list);
                    state.outbox.logs_stale = true;
                    vec![Effect::RefreshStatus]
                }
                Err(error) => {
                    fail(state, error);
                    vec![]
                }
            }
        }
        Action::Downloaded(result) => {
            let next = match result {
                Ok(token) => {
                    let inspect = state.imports.downloaded(token);
                    if state.cancelling {
                        state.imports.failed(&mut state.ops, "cancelled".into())
                    } else {
                        inspect
                    }
                }
                Err(error) => state.imports.failed(&mut state.ops, error),
            };
            drive(state, next)
        }
        Action::Inspected(result) => {
            let next = if state.cancelling {
                state.imports.failed(&mut state.ops, "cancelled".into())
            } else {
                match result {
                    Ok(inspection) => state.imports.inspected(&mut state.ops, inspection, true),
                    Err(error) => state.imports.failed(&mut state.ops, error),
                }
            };
            drive(state, next)
        }
        Action::Installed(result) => {
            let next = match result {
                Ok(list) => {
                    accept_list(state, *list);
                    let event_id = request_id(state);
                    state.imports.installed(&mut state.ops, event_id)
                }
                Err(error) => {
                    state.imports.failed(&mut state.ops, error);
                    state.imports.cancel(&state.ops)
                }
            };
            drive(state, next)
        }
        Action::Discarded(result) => {
            match result {
                Err(error) => {
                    state.imports.failed(&mut state.ops, error);
                }
                Ok(()) => state.imports.discarded(&mut state.ops),
            }
            drive(state, None)
        }
        Action::Moved(result) => {
            state.ops.finish(None);
            match result {
                Ok(moved) => {
                    state.moves.moved(moved.result);
                    accept_list(state, moved.list);
                    state.outbox.logs_stale = true;
                    vec![Effect::RefreshStatus]
                }
                Err(failure) => match state.moves.failed(*failure) {
                    Aftermath::GameRunning => {
                        state.outbox.game_running = true;
                        vec![]
                    }
                    // The engine keeps the mods it moved before it failed.
                    Aftermath::Reload => vec![Effect::RefreshStatus],
                    Aftermath::None => vec![],
                },
            }
        }
        Action::UpdatesChecked { seq, result } => {
            // The catalog page seeded the badges first, or a newer check started.
            if state.checking != Some(seq) {
                return vec![];
            }
            state.checking = None;
            match result {
                Ok(items) => state.set_catalog(items),
                Err(_) => {
                    state.catalog_failed = true;
                    state.rebuild_badges();
                }
            }
            vec![]
        }
        Action::NoticeTick(seq) => {
            if state.notice == Some(seq) {
                state.notice = None;
            }
            vec![]
        }
        Action::MoveDoneTick(seq) => {
            if state.done_timer == Some(seq) {
                state.done_timer = None;
                if state.moves.phase == Phase::Done {
                    state.moves.finish();
                }
            }
            vec![]
        }
    }
}

/// Download a release and inspect it. `updating` is the installed mod it must replace.
fn download(
    state: &mut State,
    env: &Env,
    slug: &str,
    url: &str,
    updating: Option<&crate::engine::InstalledMod>,
) -> Vec<Effect> {
    if env.preview || !state.can_change() || state.gate.modal || state.modal() {
        return vec![];
    }
    let request_id = request_id(state);
    let effect =
        state
            .imports
            .from_catalog(&mut state.ops, &state.game, slug, url, updating, request_id);
    state.cancelling = false;
    state.notice = None;
    drive(state, effect)
}

/// Look at what the page waits for, now that something changed: the next queued file, or the
/// list read that the page owes when it opens.
fn settle(state: &mut State, env: &Env) -> Vec<Effect> {
    if env.preview || state.blocked() || state.game.loading || state.gate.held() || state.modal() {
        return vec![];
    }
    if state.queued() > 0 {
        state.menu = false;
        return next_file(state);
    }
    if state.open && !state.entered && !state.gate.onboarding {
        state.entered = true;
        return refresh_list(state);
    }
    vec![]
}

fn next_file(state: &mut State) -> Vec<Effect> {
    if !state.game.detected || state.game.path.as_deref().is_none_or(str::is_empty) {
        // Ask for a game once, and keep the files until there is one.
        if !state.waiting_for_game {
            state.waiting_for_game = true;
            return vec![Effect::NavigateInstall];
        }
        return vec![];
    }
    state.waiting_for_game = false;
    state.notice = None;
    let effect = state.imports.next_file(&mut state.ops, &state.game);
    drive(state, effect)
}

fn refresh_list(state: &mut State) -> Vec<Effect> {
    if state.blocked() {
        return vec![];
    }
    let Some(game_path) = state.game.path.clone().filter(|_| state.game.detected) else {
        return vec![];
    };
    let seq = state.next();
    state.list = Some(seq);
    vec![Effect::LoadList { game_path, seq }]
}

/// Toggle or remove a mod.
fn change(
    state: &mut State,
    env: &Env,
    item: &crate::engine::InstalledMod,
    remove: bool,
) -> Vec<Effect> {
    if !state.can_change() || env.preview || !state.game.mods.contains(item) {
        return vec![];
    }
    if !state.ops.begin("operation.busy") {
        return vec![];
    }
    let Some(game_path) = state.game.path.clone().filter(|p| !p.is_empty()) else {
        state.ops.finish(None);
        return vec![];
    };
    state.list = None;
    state.notice = None;
    vec![if remove {
        Effect::RemoveMod {
            game_path,
            path: item.path.clone(),
        }
    } else {
        Effect::SetEnabled {
            game_path,
            mod_id: item.id.clone(),
            enabled: !item.enabled,
        }
    }]
}

fn escape(state: &mut State) -> Vec<Effect> {
    if !state.escapable() || state.busy() {
        return vec![];
    }
    if state.error.is_some() {
        state.error = None;
    } else if state.imports.pending.is_some() {
        let effect = state.imports.cancel(&state.ops);
        return drive(state, effect);
    } else {
        state.menu = false;
        state.removing = None;
        state.moves.confirm_open = false;
        state.moves.details_open = false;
        state.details = false;
        state.copied = false;
    }
    vec![]
}

fn start_move(state: &mut State, env: &Env) -> Vec<Effect> {
    if env.preview || !state.can_change() {
        return vec![];
    }
    let Some(game_path) = state.moves.begin(&state.game, &mut state.ops) else {
        return vec![];
    };
    state.list = None;
    state.done_timer = None;
    state.notice = None;
    state.copied = false;
    state.details = false;
    vec![Effect::MoveAppMods { game_path }]
}

fn fix_move(state: &mut State, env: &Env, fix: Fix) -> Vec<Effect> {
    if state.blocked() {
        return vec![];
    }
    match fix {
        Fix::Retry | Fix::Elevated => start_move(state, env),
        // The page sends the report as `CopyReport`: only it has the translated text.
        Fix::CopyDetails => vec![],
        _ if env.preview => vec![],
        Fix::ChooseGame => {
            state.moves.dismiss();
            vec![Effect::ChooseGame]
        }
        Fix::Refresh => {
            state.moves.dismiss();
            vec![Effect::RefreshStatus]
        }
        Fix::OpenGameFolder => state
            .game
            .root
            .clone()
            .map(Effect::OpenGameFolder)
            .into_iter()
            .collect(),
        Fix::ManageApp => system(state, "app_management"),
        Fix::SteamVerify => system(state, "steam_verify"),
        Fix::WindowsSecurity => system(state, "windows_security"),
        Fix::Contact => vec![Effect::OpenUrl(ISSUES.into())],
        Fix::DownloadPage => vec![Effect::OpenUrl(RELEASES.into())],
    }
}

fn system(state: &State, target: &'static str) -> Vec<Effect> {
    vec![Effect::OpenSystem {
        target,
        game_path: state.game.path.clone(),
    }]
}

/// The last step of an import (or the lack of one): hand the next request to the outside
/// world, or show how the import ended.
fn drive(state: &mut State, effect: Option<Effect>) -> Vec<Effect> {
    if let Some(effect) = effect {
        return vec![effect];
    }
    state.cancelling = false;
    if let Some(error) = state.ops.error.take() {
        fail(state, error);
    } else if state.imports.take_done() {
        return complete(state);
    }
    vec![]
}

/// An import is installed: the UMM log changed, the whole status is read again, and a notice
/// says so for a while.
fn complete(state: &mut State) -> Vec<Effect> {
    state.outbox.logs_stale = true;
    state.list = None;
    let seq = state.next();
    state.notice = Some(seq);
    state.outbox.timers.push(Timer::Notice(seq));
    vec![Effect::RefreshStatus]
}

/// Show a failure in the dialog, unless the user cancelled.
fn fail(state: &mut State, error: String) {
    if error == "game_running" {
        state.outbox.game_running = true;
    }
    if error != "cancelled" {
        state.error = Some(error);
    }
}

/// Keep a mod list the engine sent, if it is for the game on screen.
fn accept_list(state: &mut State, list: ModList) {
    if list
        .app_path
        .as_deref()
        .is_some_and(|path| state.game.path.as_deref() != Some(path))
    {
        return;
    }
    state.outbox.list = Some(list);
}

fn request_id(state: &mut State) -> String {
    format!("mod-import-{}", state.next())
}

/// The game changed. A prompt that belonged to the old game goes away; the inspected import
/// keeps the game it was inspected for.
fn game_changed(state: &mut State, game: Game) {
    if state.game.path != game.path {
        state.list = None;
        state.entered = false;
        state.removing = None;
        state.moves = super::app_mods::AppMods {
            dismissed: state.moves.dismissed,
            ..Default::default()
        };
        state.done_timer = None;
        state.notice = None;
        state.details = false;
        state.copied = false;
    }
    let mods_changed = state.game.mods != game.mods;
    state.game = game;
    if mods_changed {
        if state
            .removing
            .as_ref()
            .is_some_and(|item| !state.game.mods.contains(item))
        {
            state.removing = None;
        }
        state.rebuild_badges();
    }
    if state.game.app_mods.is_empty() {
        state.moves.confirm_open = false;
    }
}
