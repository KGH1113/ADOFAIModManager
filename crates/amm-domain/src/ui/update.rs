use super::{
    action::Action,
    effect::Effect,
    state::{NOTICE_MS, Notice, State},
};
use crate::env::Env;

pub fn update(state: &mut State, action: Action, _env: &Env) -> Vec<Effect> {
    match action {
        Action::Navigate(page) => {
            state.previous = state.page;
            state.page = page;
        }
        Action::OpenSettings => state.settings_open = true,
        Action::CloseSettings => state.settings_open = false,
        Action::Notify { title, message } => {
            state.seq += 1;
            state.notice = Some(Notice {
                title,
                message,
                seq: state.seq,
            });
            state
                .timers
                .push((NOTICE_MS, Action::NoticeTick(state.seq)));
        }
        Action::DismissNotice => state.notice = None,
        Action::NoticeTick(seq) => {
            if state.notice.as_ref().is_some_and(|n| n.seq == seq) {
                state.notice = None;
            }
        }
        Action::SetCompact(compact) => state.compact = compact,
    }
    vec![]
}
