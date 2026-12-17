use super::{
    action::{Action, Running, Target},
    effect::Effect,
    failure::{Code, Failure},
    launch::Status,
    state::State,
    umm::{self, Answer, DONE_MS, Job, Kind, Phase, Run, Source, WriteOption, can_elevate},
};
use crate::{engine::EngineResponse, env::Env};

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    match action {
        Action::RefreshStatus(target) => {
            state.save_target(&target);
            load(state, target)
        }
        Action::ChooseGame(target) => {
            state.chosen = target.game_path.clone();
            load(state, target)
        }
        Action::StatusLoaded(result) => loaded(state, result),
        Action::StatusTick => tick(state, env),
        Action::RunningChecked(result) => running_checked(state, result, env),

        Action::ChooseFolder => vec![Effect::ChooseFolder],
        Action::Start {
            source,
            kind,
            launch_after,
        } => start(state, source, kind, launch_after, env),
        Action::Answer(answer) => answer_job(state, answer, env),
        Action::SelectAccount(id) => {
            state.account = Some(id);
            vec![]
        }
        Action::ReopenSteam => {
            if state.loading || state.launch_pending() || !state.umm.steam_not_back {
                return vec![];
            }
            let next = state.reopen_steam();
            run_umm(state, Some(next), env)
        }
        Action::CancelSteamQuit => {
            if state.umm.step == Some(umm::Step::Quit) {
                state.umm.cancel_quit();
            }
            vec![]
        }
        Action::ShowManual => {
            let reason = state
                .installation
                .as_ref()
                .and_then(|g| g.launch.as_ref())
                .and_then(|l| l.reason.clone());
            state.umm.open_manual(reason.as_deref());
            vec![]
        }
        Action::AskChange(job) => {
            state.menu = false;
            state.confirm = Some(job);
            vec![]
        }
        Action::ConfirmChange => confirm_change(state),
        Action::ToggleMenu => {
            state.menu = !state.menu;
            vec![]
        }
        Action::CloseMenu => {
            state.menu = false;
            vec![]
        }
        Action::ToggleDetails => {
            state.details = !state.details;
            vec![]
        }
        Action::ShowSolution => {
            state.umm.details_open = true;
            vec![]
        }
        Action::DismissJob => {
            state.umm.dismiss();
            vec![]
        }
        Action::DismissLaunchFailure => {
            state.launch.failed = false;
            vec![]
        }
        Action::Close => {
            state.prompt.dismiss();
            state.close();
            vec![]
        }
        Action::CancelFailure => {
            state.close();
            state.umm.cancel();
            vec![]
        }
        Action::Escape { busy } => {
            if state.menu {
                state.menu = false;
            } else if state.modal() && !busy {
                state.close();
            }
            vec![]
        }
        Action::Navigated => {
            state.menu = false;
            vec![]
        }
        Action::Copy(text) => {
            state.copied = true;
            vec![Effect::Copy(text)]
        }
        Action::Verify => {
            state.umm.restore_inexact = false;
            vec![Effect::OpenSystem {
                target: "steam_verify".into(),
                game_path: state.path().map(str::to_owned),
            }]
        }
        Action::OpenSystem(target) => vec![Effect::OpenSystem {
            target,
            game_path: state.path().map(str::to_owned),
        }],
        Action::OpenLink(url) => vec![Effect::OpenLink(url)],
        Action::Reveal(path) => vec![Effect::Reveal(path)],
        Action::PressLaunch { locked } => {
            state.prompt.popover = false;
            if state.option_warning(locked) {
                state.prompt.confirm = true;
                vec![]
            } else {
                start_launch(state, locked, env)
            }
        }
        Action::LaunchWithout { locked } => start_launch(state, locked, env),
        Action::TogglePopover => {
            state.prompt.popover = !state.prompt.popover;
            vec![]
        }
        Action::DismissPrompt => {
            state.prompt.dismiss();
            vec![]
        }

        Action::SteamChecked(running) => {
            let next = state.steam_checked(running);
            run_umm(state, next, env)
        }
        Action::UmmLoaded(result) => {
            // Only a read of the game the job works on counts; anything else leaves the status as it was.
            let fresh = result
                .ok()
                .filter(|status| status.detected && app_path(status) == state.path());
            let next = state.umm_loaded(fresh.map(|status| *status));
            run_umm(state, next, env)
        }
        Action::UmmFinished(result) => {
            let next = state.umm_result(result.map(|status| *status));
            run_umm(state, next, env)
        }
        Action::ChangeFinished(result) => change_finished(state, result, env),
        Action::RunRefused(job) => {
            if matches!(job, Job::Remove | Job::Restore) {
                state.operations.finish(None);
                return vec![];
            }
            let failure = Failure::desktop("operation.busy", env.now_ms);
            let next = state.umm_result(Err(Box::new(failure)));
            run_umm(state, next, env)
        }
        Action::QuitSent => {
            state.quit_sent(env.now_ms);
            vec![Effect::PollQuit]
        }
        Action::QuitPolled(running) => {
            let next = state.quit_poll(running, env.now_ms);
            if next.is_none() && state.waiting_for_quit() {
                return vec![Effect::PollQuit];
            }
            run_umm(state, next, env)
        }
        Action::SteamOpened => {
            state.steam_open_sent(env.now_ms);
            let mut effects = vec![Effect::PollReturn];
            effects.extend(run_umm(state, None, env));
            effects
        }
        Action::ReturnPolled(running) => {
            if state.umm.steam_returned(running, env.now_ms) {
                vec![]
            } else {
                vec![Effect::PollReturn]
            }
        }
        Action::LaunchChecked {
            path,
            after,
            result,
        } => {
            state.launch_check = false;
            if matches!(result, Ok((true, _))) {
                state.set_game_running(true);
            }
            send_launch(state, path, result.ok().map(|(_, steam)| steam), after, env)
        }
        Action::LaunchSent {
            at,
            after,
            ok,
            watch,
        } => {
            if let Some(attempt) = state.launch.launching.as_mut().filter(|a| a.at == at) {
                attempt.watch = watch;
            }
            if !ok {
                state.launch.failed();
            }
            let next = if after { state.launch_sent(ok) } else { None };
            run_umm(state, next, env)
        }
        Action::NoticeTick(seq) => {
            if seq == state.notice_seq {
                state.notice = None;
            }
            vec![]
        }
        Action::DoneTick(seq) => {
            if seq == state.done_seq && state.umm.phase == Phase::Done {
                state.umm.finish();
                state.done_armed = false;
            }
            vec![]
        }
    }
}

fn app_path(status: &EngineResponse) -> Option<&str> {
    status.status.as_ref()?.app_path.as_deref()
}

fn load(state: &mut State, target: Target) -> Vec<Effect> {
    state.status_error = None;
    state.loading = true;
    vec![Effect::LoadStatus(target)]
}

fn loaded(state: &mut State, result: Result<Box<EngineResponse>, String>) -> Vec<Effect> {
    // A newer snapshot replaced the read this answer belongs to.
    if !state.loading {
        return vec![];
    }
    state.loading = false;
    let chosen = state.chosen.take();
    match result {
        Ok(status) if chosen.is_some() && !is_game(&status) => vec![Effect::RejectGame],
        Ok(status) => {
            let kept = chosen.and(app_path(&status)).map(str::to_owned);
            state.replace(*status);
            kept.map(Effect::RememberGame).into_iter().collect()
        }
        Err(error) => {
            state.status_error = Some(error);
            vec![]
        }
    }
}

/// A picked folder only counts if the engine found a game with a path in it.
fn is_game(status: &EngineResponse) -> bool {
    status.detected && app_path(status).is_some_and(|path| !path.is_empty())
}

fn tick(state: &mut State, env: &Env) -> Vec<Effect> {
    // Previews have no game process to look for.
    if env.preview {
        return vec![];
    }
    // The "done" toast starts counting once the window is looked at: the timer ticks only then.
    if state.umm.phase != Phase::Done {
        state.done_armed = false;
    } else if !state.done_armed {
        state.done_armed = true;
        state.done_seq = state.done_seq.wrapping_add(1);
        let seq = state.done_seq;
        state.arm_timer(DONE_MS, Action::DoneTick(seq));
    }
    if state.polling || !state.detected() {
        return vec![];
    }
    state.polling = true;
    let watch = state
        .launch
        .launching
        .as_ref()
        .and_then(|a| a.watch.clone().map(|watch| (a.at, watch)));
    vec![Effect::PollRunning(watch)]
}

fn running_checked(state: &mut State, result: Result<Running, String>, env: &Env) -> Vec<Effect> {
    state.polling = false;
    let (game, steam, progress) = match result {
        Ok(checked) => checked,
        Err(_) => {
            // An unreadable check never resends. It only lets a launch time out.
            if let Some(at) = state.launch.launching.as_ref().map(|a| a.at)
                && let Some(
                    check @ (super::launch::Effect::FinalCheck
                    | super::launch::Effect::CheckBeforeResend),
                ) = state.launch.timer(env.now_ms)
            {
                state.launch.checked(at, check, None);
            }
            return vec![];
        }
    };
    let quit = state.game_running() && !game;
    state.set_running(game);
    state.set_steam_running(steam);
    let mut effects = vec![];
    if game {
        state.prompt.dismiss();
        state.launch.started();
    } else if let Some(at) = state.launch.launching.as_ref().map(|a| a.at) {
        // A poll is a fresh running check. Never resend after an indeterminate result.
        let now = env.now_ms;
        if steam {
            state.launch.steam_seen(now);
        }
        let stage = progress
            .filter(|(started, _)| *started == at)
            .map(|(_, stage)| stage);
        state.launch.steam_stage(stage, now);
        if let Some(
            check @ (super::launch::Effect::FinalCheck | super::launch::Effect::CheckBeforeResend),
        ) = state.launch.timer(now)
            && let Some(super::launch::Effect::Run(path)) =
                state.launch.checked(at, check, Some(false))
        {
            effects.push(Effect::ResendGame(path));
        }
    }
    // The game quit: whatever it changed in its folder shows up in a fresh status.
    if quit && !state.loading {
        effects.push(Effect::RefreshWhenIdle);
    }
    effects
}

/// The first outside step of a UMM job, then each step the answers lead to.
fn start(
    state: &mut State,
    source: Source,
    kind: Kind,
    launch_after: bool,
    env: &Env,
) -> Vec<Effect> {
    if state.loading || state.launch_pending() {
        return vec![];
    }
    let Some(game) = state
        .installation
        .as_ref()
        .filter(|g| g.detected && !g.game_running)
    else {
        return vec![];
    };
    let patched = game.patched();
    let manual = (kind == Kind::Option && !launch_after)
        .then(|| game.launch.as_ref().filter(|l| !l.writable()))
        .flatten()
        .map(|l| l.reason.clone());
    state.menu = false;
    state.previous_patch = patched;
    state.umm.stop_watching();
    state.done_armed = false;
    state.notice = None;
    if let Some(reason) = manual {
        state.umm.open_manual(reason.as_deref());
        return vec![];
    }
    let next = state.start_umm(source, kind, launch_after);
    run_umm(state, next, env)
}

fn answer_job(state: &mut State, answer: Answer, env: &Env) -> Vec<Effect> {
    if state.loading || state.launch_pending() || !state.can_change(false) {
        return vec![];
    }
    state.details = false;
    state.copied = false;
    let mut effects = vec![];
    let next = match answer {
        Answer::Quit if state.umm.dialog == Some(umm::Dialog::Quit) => state.quit_steam(),
        Answer::Paste
            if matches!(
                state.umm.dialog,
                Some(umm::Dialog::Account | umm::Dialog::StillOpen)
            ) =>
        {
            state.paste_instead()
        }
        Answer::Account(id) if state.umm.dialog == Some(umm::Dialog::Account) => {
            if !state
                .installation
                .as_ref()
                .and_then(|g| g.launch.as_ref())
                .is_some_and(|l| l.accounts.iter().any(|a| a.id == id))
            {
                return vec![];
            }
            let next = state.pick_account(id);
            if let Some(account) = &state.umm.account {
                state.saved.account = Some((account.path.clone(), account.id.clone()));
                effects.push(Effect::SaveAccount {
                    path: account.path.clone(),
                    id: account.id.clone(),
                });
            }
            next
        }
        Answer::Retry => state.retry_umm(),
        Answer::Elevated
            if can_elevate(env.platform, state.umm.kind, state.umm.failure.as_ref()) =>
        {
            state.retry_elevated()
        }
        _ => return vec![],
    };
    effects.extend(run_umm(state, next, env));
    effects
}

/// Turn the job's next step into what the outside has to do. With no step left, the job has
/// settled: the notice it left is shown.
fn run_umm(state: &mut State, mut next: Option<umm::Effect>, env: &Env) -> Vec<Effect> {
    loop {
        let Some(step) = next.take() else {
            if let Some(key) = state.operations.notice.take() {
                state.show_notice(key);
            }
            return vec![];
        };
        return vec![match step {
            umm::Effect::CheckSteam => Effect::CheckSteam,
            umm::Effect::Load { path, account } => Effect::LoadForUmm { path, account },
            umm::Effect::QuitSteam(path) => Effect::QuitSteam(path),
            umm::Effect::Execute(run) => {
                if state.game_running() {
                    // A running game is never written to. Answer the way the engine would.
                    let failure = Failure::desktop("game_running", env.now_ms);
                    next = state.umm_result(Err(Box::new(failure)));
                    continue;
                }
                Effect::RunUmm(run)
            }
            umm::Effect::OpenSteam(path) => Effect::OpenSteam(path),
            umm::Effect::LaunchGame {
                path,
                steam_was_running,
            } => return dispatch_launch(state, path, steam_was_running, true, env),
        }];
    }
}

fn confirm_change(state: &mut State) -> Vec<Effect> {
    let Some(job @ (Job::Remove | Job::Restore)) = state.confirm else {
        return vec![];
    };
    let Some(game) = state.installation.as_ref() else {
        return vec![];
    };
    if game.game_running
        || !game.detected
        || (job == Job::Remove && !game.installed)
        || (job == Job::Restore && !game.has_backup)
    {
        return vec![];
    }
    state
        .begin_change(job)
        .map(Effect::RunUmm)
        .into_iter()
        .collect()
}

fn change_finished(
    state: &mut State,
    result: Result<Box<EngineResponse>, Box<Failure>>,
    env: &Env,
) -> Vec<Effect> {
    state.confirm = None;
    match result {
        Ok(mut status) => {
            // A removal's answer has no launch state. Keep the one on screen.
            if status.launch.is_none() {
                status.launch = state.launch().cloned();
            }
            state.operations.notice = Some("operation.complete");
            state.operations.finish(None);
            state.umm.completed = None;
            state.umm.restore_inexact = false;
            state.replace(*status);
            run_umm(state, None, env)
        }
        Err(failure) => {
            state.operations.finish(Some(failure.message.clone()));
            if failure.code == Code::GameRunning {
                state.set_running(true);
            }
            vec![Effect::Notify {
                title: state.operations.error_key().unwrap_or("operation.failed"),
                message: "operation.retry",
            }]
        }
    }
}

fn start_launch(state: &mut State, locked: bool, env: &Env) -> Vec<Effect> {
    let button = state.launch_button(locked);
    if !button.visible
        || !matches!(
            state.launch_status(locked),
            Status::Ready | Status::NoOption
        )
        || state.launch_pending()
    {
        return vec![];
    }
    let Some(path) = state.path().map(str::to_owned) else {
        return vec![];
    };
    state.prompt.dismiss();
    dispatch_launch(state, path, None, false, env)
}

/// Start the game through Steam. With no answer yet about Steam, ask first.
fn dispatch_launch(
    state: &mut State,
    path: String,
    steam: Option<bool>,
    after: bool,
    env: &Env,
) -> Vec<Effect> {
    match steam {
        Some(_) => send_launch(state, path, steam, after, env),
        None => {
            // Mark the check before it runs, so a second click cannot send a second request.
            state.launch_check = true;
            vec![Effect::CheckBeforeLaunch { path, after }]
        }
    }
}

fn send_launch(
    state: &mut State,
    path: String,
    steam: Option<bool>,
    after: bool,
    env: &Env,
) -> Vec<Effect> {
    let same = state.path() == Some(path.as_str());
    let success = if state.game_running() {
        state.launch.started();
        Some(true)
    } else if !same || state.launch_pending() {
        Some(false)
    } else {
        state.launch.start(Some(path.clone()), steam, env.now_ms);
        None
    };
    match success {
        // Steam is asked now. `LaunchSent` tells how it went.
        None => vec![Effect::StartGame {
            path,
            at: env.now_ms,
            after,
        }],
        Some(ok) if after => {
            let next = state.launch_sent(ok);
            run_umm(state, next, env)
        }
        Some(_) => vec![],
    }
}

impl State {
    /// Close the dialog, the failure guide and what they showed.
    pub(super) fn close(&mut self) {
        self.confirm = None;
        self.details = false;
        self.copied = false;
        if self.umm.details_open {
            self.umm.close_details()
        } else if self.umm.dialog.is_some() {
            self.umm.close_dialog(false);
        }
    }
    /// A removal or a restore takes the shared lock, like any job.
    pub fn begin_change(&mut self, job: Job) -> Option<Run> {
        if !self.operations.begin(job.label()) {
            return None;
        }
        let Some(path) = self.path().filter(|p| !p.is_empty()).map(str::to_owned) else {
            self.operations.finish(Some("choose_game".into()));
            return None;
        };
        let account = self.account_for(Some(&path)).map(str::to_owned);
        Some(Run {
            job,
            path,
            account,
            option: WriteOption::Auto,
            elevated: false,
        })
    }
}
