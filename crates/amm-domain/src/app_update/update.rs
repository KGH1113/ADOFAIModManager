use super::{
    action::Action,
    effect::Effect,
    state::{CHECK_TIMEOUT, DOWNLOAD_TIMEOUT, Lock, Phase, State, Step},
};
use crate::env::Env;
use std::time::Duration;

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    let now = env.now_ms;
    match action {
        Action::Startup => run(state, now, |s| s.startup(now)),
        Action::Wake => run(state, now, |s| s.check(now, false)),
        Action::CheckTick => {
            // The timer is spent. Plan the next one afresh.
            state.scheduled = None;
            run(state, now, |s| s.check(now, false))
        }
        Action::Primary => run(state, now, |s| {
            if s.phase == Phase::Ready {
                s.install(false)
            } else if s.can_download() {
                s.download()
            } else {
                s.check(now, true)
            }
        }),
        Action::Confirm => run(state, now, |s| s.install(true)),
        Action::Defer => {
            if state.phase != Phase::Installing {
                state.notes_open = false;
                state.defer();
            }
            vec![]
        }
        Action::ToggleNotes => {
            state.notes_open = !state.notes_open;
            vec![]
        }
        Action::CloseToast(version) => {
            state.toast_closed = Some(version);
            vec![]
        }
        Action::DismissMigration => {
            state.migration_open = false;
            vec![]
        }
        // `flow` turns this into `Effect::OpenUrl`.
        Action::OpenDownloadPage => vec![],
        Action::SetLanguage(language) => {
            state.language = language;
            vec![]
        }
        Action::SetAutomatic(enabled) => {
            if state.automatic == enabled {
                return vec![];
            }
            state.automatic = enabled;
            if enabled {
                // Turning automatic updates on fetches a release a notification already found.
                run(state, now, |s| {
                    if s.can_download() {
                        s.download()
                    } else {
                        s.check(now, false)
                    }
                })
            } else {
                stop_timer_if_unused(state)
            }
        }
        Action::SetNotify(enabled) => {
            if state.notify == enabled {
                return vec![];
            }
            state.notify = enabled;
            if enabled {
                run(state, now, |s| s.check(now, false))
            } else {
                stop_timer_if_unused(state)
            }
        }
        Action::SetBusy(busy) => {
            state.busy = busy;
            vec![]
        }

        Action::Observed {
            attempt,
            status,
            notes,
        } => {
            // Results of an attempt that was thrown away or replaced.
            if !state.attempt_live || attempt != state.attempt {
                return vec![];
            }
            run(state, now, |s| {
                // A result that sat in the queue past the deadline counts as too late.
                if s.deadline.is_some_and(|d| now >= d.at_ms) {
                    s.timeout()
                } else {
                    s.observe(&status, notes)
                }
            })
        }
        Action::Timeout { id } => {
            if state.deadline.map(|d| d.id) != Some(id) {
                return vec![];
            }
            run(state, now, State::timeout)
        }
        Action::LockResult(acquired) => run(state, now, |s| s.locked(acquired)),
    }
}

/// Without automatic updates or notifications nothing is due, so no timer is waiting.
fn stop_timer_if_unused(state: &mut State) -> Vec<Effect> {
    if !state.notify && !state.automatic && state.scheduled.take().is_some() {
        vec![Effect::Unschedule]
    } else {
        vec![]
    }
}

/// Take one decision of the state machine and turn it into effects, then do what always follows:
/// drop a deadline nothing needs, throw away a finished attempt, plan the next periodic check.
fn run(state: &mut State, now: u64, decide: impl FnOnce(&mut State) -> Step) -> Vec<Effect> {
    let held = state.lock == Lock::Held;
    let step = decide(state);
    let mut effects = vec![];
    match step {
        Step::None => {}
        Step::Check => {
            if state.scheduled.take().is_some() {
                effects.push(Effect::Unschedule);
            }
            effects.push(deadline(state, now, CHECK_TIMEOUT));
            state.attempt += 1;
            state.attempt_live = true;
            effects.push(Effect::Check {
                attempt: state.attempt,
            });
        }
        Step::Download => {
            effects.push(deadline(state, now, DOWNLOAD_TIMEOUT));
            effects.push(Effect::Download);
        }
        Step::Lock => effects.push(Effect::AcquireLock),
        Step::Install => effects.push(Effect::Install {
            language: state.language.clone(),
        }),
        Step::Restart => effects.push(Effect::Restart),
        Step::Cancel => effects.push(Effect::Cancel),
        Step::ReleaseLock => effects.push(Effect::ReleaseLock),
    }
    if held && state.lock != Lock::Held {
        effects.push(Effect::ReleaseLock);
    }
    if !matches!(state.phase, Phase::Checking | Phase::Downloading)
        && state.deadline.take().is_some()
    {
        effects.push(Effect::ClearDeadline);
    }
    if state.can_check() {
        if state.attempt_live {
            state.attempt_live = false;
            effects.push(Effect::ResetAttempt);
        }
        effects.extend(schedule(state, now));
    }
    effects
}

fn deadline(state: &mut State, now: u64, after: Duration) -> Effect {
    let deadline = state.next_deadline(now, after);
    Effect::SetDeadline {
        id: deadline.id,
        ms: after.as_millis() as u64,
    }
}

fn schedule(state: &mut State, now: u64) -> Option<Effect> {
    if state.automatic || state.notify {
        let in_ms = state.due_in(now).as_millis() as u64;
        let at = now + in_ms;
        if state.scheduled == Some(at) {
            return None;
        }
        state.scheduled = Some(at);
        Some(Effect::Schedule { in_ms })
    } else if state.scheduled.take().is_some() {
        Some(Effect::Unschedule)
    } else {
        None
    }
}
