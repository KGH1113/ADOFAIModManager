//! The welcome guide's effects: the recommended-mods install, the saved keys and the shortcut.
use crate::{Deps, Sink, engine::onboarding};
use amm_domain::{
    Action,
    onboarding::{action::Action as Guide, effect::Effect},
};

pub async fn run(effect: Effect, deps: &Deps, sink: Sink) {
    let runtime = &deps.runtime;
    match effect {
        Effect::Install { run, step } => {
            let result = onboarding::install_step(runtime, step).await;
            sink(Action::Onboarding(Guide::Replied { run, result }));
        }
        // The download answers with its own failure, so cancelling sends nothing back.
        Effect::CancelDownload(request_id) => {
            let _ = crate::cancel_download(runtime, request_id).await;
        }
        Effect::LoadKeys {
            step,
            game_path,
            seq,
        } => {
            let result = onboarding::load_keys(runtime, step, game_path).await;
            if let Err(e) = &result {
                eprintln!("Onboarding keys: {e}")
            }
            sink(Action::Onboarding(Guide::Loaded { seq, result }));
        }
        Effect::SaveJrp {
            game_path,
            style,
            keys,
        } => {
            let result = onboarding::save_jrp(runtime, game_path, style, keys).await;
            sink(Action::Onboarding(Guide::JrpSaved(result)));
        }
        Effect::SaveNote { tab, keys } => {
            let result = onboarding::save_note(tab, keys);
            sink(Action::Onboarding(Guide::NoteSaved(result)));
        }
        Effect::SeedNote => {
            let result = onboarding::seed_note();
            if let Err(e) = &result {
                eprintln!("ElementNote initial viewer: {e}")
            }
            sink(Action::Onboarding(Guide::Seeded(result)));
        }
        Effect::SaveShortcut {
            game_path,
            shortcut,
        } => {
            let result = onboarding::save_shortcut(runtime, game_path, shortcut).await;
            sink(Action::Onboarding(Guide::ShortcutSaved(result)));
        }
        // The store runs these. The clipboard, the browser and the pages are GPUI's.
        Effect::Copy(_) | Effect::OpenUrl(_) | Effect::Navigate { .. } => {}
    }
}
