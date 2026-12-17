use super::{
    Event, Recommendation as Mod, Step,
    action::{Action, KeyPress, Reply},
    alpha::ACCESS_CODE,
    editor::Data,
    effect::Effect,
    intro::{Control, Navigation, Slide, Transition, rating},
    keys::{self as binding, KeyEditor, UmmShortcut},
    present,
    recommendations::Effect as Install,
    state::{Focus, Leaving, State, Tour},
};
use crate::{env::Env, game::state::ALPHA_POLL_MS};
use std::mem::take;

/// What the saves and the install hold the window with.
const SAVING: &str = "onboarding.keys.saving";
const SAVING_SHORTCUT: &str = "onboarding.shortcut.saving";
const INSTALLING: &str = "onboarding.recommend.installing";

pub fn update(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    let effects = apply(state, action, env);
    state.settle();
    effects
}

fn apply(state: &mut State, action: Action, env: &Env) -> Vec<Effect> {
    match action {
        // `flow` decides whether this is a first run.
        Action::Started => vec![],
        Action::Open => {
            state.restart();
            state.open = true;
            vec![]
        }
        Action::Replay => {
            if !state.locked() {
                state.restart();
                state.open = true;
            }
            vec![]
        }
        Action::Finish => finish(state),
        Action::Go(event) => go(state, event, env),
        Action::ContinueInstallation => {
            if state.open && state.flow.step == Step::Installation {
                return go(state, Event::Next, env);
            }
            vec![]
        }
        Action::Activated(active) => {
            if !state.open {
                return vec![];
            }
            if !active {
                state.keys.blur();
                state.alpha.copied = false;
                state.language = false;
                state.details = false;
            } else if state.flow.step == Step::Alpha {
                state.outbox.check_game = true;
            }
            vec![]
        }
        Action::GameChanged(game) => {
            state.game = *game;
            vec![]
        }
        Action::Gate(gate) => {
            state.gate = gate;
            vec![]
        }
        Action::ManualSeen => {
            state.manual_seen = true;
            vec![]
        }

        Action::ToggleLanguage => {
            state.language = !state.language;
            vec![]
        }
        Action::CloseLanguage => {
            state.language = false;
            vec![]
        }
        Action::ToggleInfo => {
            state.details = !state.details;
            vec![]
        }
        Action::CloseInfo => {
            state.details = false;
            vec![]
        }

        Action::SelectAlpha(i) => {
            if state.alpha.active != i {
                state.alpha.active = i;
                state.alpha.copied = false;
            }
            vec![]
        }
        Action::CopyCode => {
            state.alpha.copied = true;
            vec![Effect::Copy(ACCESS_CODE.to_owned())]
        }
        Action::ResetCopied => {
            state.alpha.copied = false;
            vec![]
        }
        Action::CheckGame => {
            state.outbox.check_game = true;
            vec![]
        }
        Action::AlphaTick(watch) => {
            // A tick of a watch that ended, or of a guide that left the step, stops here.
            if env.preview || !state.open || state.flow.step != Step::Alpha || watch != state.watch
            {
                return vec![];
            }
            state.outbox.check_game = true;
            state.arm(ALPHA_POLL_MS, Action::AlphaTick(watch));
            vec![]
        }

        Action::Install { keys, all } => install(state, &keys, all, env),
        Action::Cancel => cancel(state, env),
        Action::Replied { run, result } => replied(state, run, result, env),
        Action::CloseError => {
            state.batch.error = None;
            vec![]
        }
        Action::ToggleErrorDetails => {
            state.batch.details = !state.batch.details;
            vec![]
        }

        Action::LoadKeys => load_keys(state, env),
        Action::Loaded { seq, result } => {
            let ed = &mut state.keys;
            // The step was left, or the keys were read again, while this read was running.
            if seq != ed.seq || !ed.loading {
                return vec![];
            }
            ed.loading = false;
            ed.failed = result.is_err();
            match result {
                Ok(Data::Shortcut(k)) => ed.shortcut = Some(k),
                Ok(Data::Jrp(k)) => ed.jrp = Some(KeyEditor::open(k, ed.jrp.as_ref())),
                Ok(Data::Note(k)) => ed.note = Some(KeyEditor::open(k, ed.note.as_ref())),
                Err(_) => {}
            }
            vec![]
        }
        Action::ChooseStyle(style) => {
            let step = state.flow.step;
            state.keys.choose(step, style);
            vec![]
        }
        Action::SelectKey(slot) => {
            let step = state.flow.step;
            state.keys.select(step, slot);
            vec![]
        }
        Action::HoverKey { slot, inside } => {
            let step = state.flow.step;
            state.keys.hover(step, slot, inside);
            vec![]
        }
        Action::BlurKeys => {
            state.keys.blur();
            vec![]
        }
        Action::ToggleRecording => {
            state.keys.recording = !state.keys.recording;
            state.keys.notice = None;
            vec![]
        }
        Action::StopRecording => {
            if state.keys.recording {
                state.keys.recording = false;
                state.keys.notice = None;
            }
            vec![]
        }
        Action::SaveKeys => save(state, env),
        Action::JrpSaved(result) => {
            state.operation = None;
            if result.is_ok() {
                state.keys.jrp = None;
                go(state, Event::Next, env)
            } else {
                if let Some(ed) = &mut state.keys.jrp {
                    ed.save_failed = true
                }
                vec![]
            }
        }
        Action::NoteSaved(result) => {
            state.operation = None;
            if result.is_ok() {
                state.keys.note = None;
                go(state, Event::Next, env)
            } else {
                if let Some(ed) = &mut state.keys.note {
                    ed.save_failed = true
                }
                vec![]
            }
        }
        Action::ShortcutSaved(result) => {
            state.operation = None;
            state.keys.notice = Some(match result {
                Ok(shortcut) => {
                    state.keys.shortcut = shortcut;
                    "onboarding.shortcut.saved"
                }
                Err(_) => "onboarding.shortcut.failed",
            });
            vec![]
        }
        Action::Seed => seed(state, env),
        // The first keys are a courtesy: whatever happened, the guide goes on.
        Action::Seeded(_) => {
            state.operation = None;
            go(state, Event::Next, env)
        }
        Action::Key(press) => key(state, press, env),
        Action::Modifier(name) => {
            if !state.open
                || state.gate.modal
                || state.locked()
                || state.keys.selected.is_none()
                || state.game_running()
            {
                return vec![];
            }
            let step = state.flow.step;
            state.keys.bind(step, name, env.platform);
            vec![]
        }

        Action::SelectTopic(i) => {
            if state.tour.active != i {
                state.tour = Tour {
                    active: i,
                    ..Tour::default()
                };
            }
            vec![]
        }
        Action::SetSplit(percent) => {
            state.tour.focused = true;
            state.tour.split = percent;
            vec![]
        }
        Action::BlurSplit => {
            state.tour.focused = false;
            vec![]
        }
        Action::Slide(event) => move_slide(state, event, env),
        Action::Difficulty { control, focus } => {
            change(state, control, focus);
            vec![]
        }
        Action::OpenLink(link) => match link.url(state.locked()) {
            Some(url) if !env.preview => vec![Effect::OpenUrl(url.to_owned())],
            _ => vec![],
        },
    }
}

/// The guide ends. The settings remember it (`flow`), and the pages come back.
fn finish(state: &mut State) -> Vec<Effect> {
    if state.locked() {
        return vec![];
    }
    let installed = state
        .game
        .installation
        .as_ref()
        .is_some_and(|g| g.installed);
    state.restart();
    state.open = false;
    state.outbox.completed = true;
    vec![Effect::Navigate { installed }]
}

/// A button of the guide. Nothing moves while something holds the window.
fn go(state: &mut State, event: Event, env: &Env) -> Vec<Effect> {
    if state.locked() || !state.open {
        return vec![];
    }
    let g = state.installation();
    let old = state.flow;
    let new = old.transition(event, g.alpha_installed, present(&g, Mod::Jrp));
    if old == new {
        return vec![];
    }
    // The old step stays for the view to fade it out, but it never owns a running watch, key
    // capture or install.
    state.leaving = Some(Box::new(Leaving {
        flow: old,
        alpha: take(&mut state.alpha),
        tour: take(&mut state.tour),
        tuf: take(&mut state.tuf),
        manual_seen: take(&mut state.manual_seen),
    }));
    state.moves = state.moves.wrapping_add(1);
    state.watch = state.watch.wrapping_add(1);
    state.flow = new;
    state.language = false;
    state.details = false;
    state.keys.blur();
    state.keys.loading = false;
    state.keys.seq = state.keys.seq.wrapping_add(1);
    match new.step {
        Step::Alpha => {
            // Look now, then every few seconds, until the person leaves the step.
            if !env.preview {
                state.outbox.check_game = true;
                state.arm(ALPHA_POLL_MS, Action::AlphaTick(state.watch));
            }
            vec![]
        }
        Step::ModSettings | Step::KeyBindings | Step::ElementKeys => load_keys(state, env),
        _ => vec![],
    }
}

// ── The recommended mods ──

fn install(state: &mut State, keys: &[Mod], all: bool, env: &Env) -> Vec<Effect> {
    if state.locked() {
        return vec![];
    }
    let g = state.installation();
    if env.preview || !g.installed || g.game_running {
        return vec![];
    }
    let b = &mut state.batch;
    b.manager.game = Some(g);
    b.element = keys == [Mod::Element];
    match b.flow.begin(&mut b.manager, keys, all) {
        Some(step) => drive(state, step, env),
        None => vec![],
    }
}

fn cancel(state: &mut State, env: &Env) -> Vec<Effect> {
    if env.preview {
        state.batch.flow.active = None;
        state.operation = None;
        return vec![];
    }
    match state.batch.flow.cancel().map(str::to_owned) {
        Some(id) => vec![Effect::CancelDownload(id)],
        None => vec![],
    }
}

fn request_id(requests: &mut u64) -> String {
    *requests += 1;
    format!("welcome-{}", *requests - 1)
}

fn replied(state: &mut State, run: u32, result: Result<Reply, String>, env: &Env) -> Vec<Effect> {
    // The guide was restarted, or this run ended, while the answer was on its way.
    if run != state.batch.run || state.operation != Some(INSTALLING) {
        return vec![];
    }
    // Publish the installed mods before Next is enabled, with the launch and account snapshot
    // kept: a later status read may finish after the click that decides about the JRP editor.
    if let Ok(Reply::Changed(g, Some(mods))) = &result
        && g.game_path.as_deref() == state.game.path.as_deref()
    {
        state.outbox.mods = Some(mods.clone());
    }
    let b = &mut state.batch;
    let step = match result {
        Ok(Reply::Game(g)) => b.flow.loaded(*g),
        Ok(Reply::Catalog(items)) => {
            let requests = &mut b.requests;
            b.flow.catalog(&items, || request_id(requests))
        }
        Ok(Reply::Download(token)) => b.flow.downloaded(token),
        Ok(Reply::Inspect(i)) => {
            let requests = &mut b.requests;
            b.flow.inspected(&i, || request_id(requests))
        }
        Ok(Reply::Changed(g, _)) => b.flow.changed(*g),
        Ok(Reply::Configured) => b.flow.configured(),
        Ok(Reply::Cleaned) => b.flow.cleaned(&mut b.manager),
        Err(reason) => b.flow.fail(reason),
    };
    drive(state, step, env)
}

/// Do what the install's planner asked for: send the next request, or finish.
fn drive(state: &mut State, step: Install, env: &Env) -> Vec<Effect> {
    if let Install::Finished(ok) = step {
        let b = &mut state.batch;
        let next = ok && b.element;
        let message = b.manager.operations.error_key();
        b.manager.game = None;
        if let Some(key) = message {
            b.details = false;
            b.error = Some((key, b.manager.operations.error.take().unwrap_or_default()))
        }
        state.operation = None;
        state.outbox.refresh_game = true;
        // Element goes on to the key editor with its first keys in place.
        return if next { seed(state, env) } else { vec![] };
    }
    state.operation = Some(INSTALLING);
    vec![Effect::Install {
        run: state.batch.run,
        step,
    }]
}

// ── The key editor ──

fn load_keys(state: &mut State, env: &Env) -> Vec<Effect> {
    let step = state.flow.step;
    let path = state.game.path.clone();
    let ed = &mut state.keys;
    ed.notice = None;
    ed.failed = false;
    if ed.path != path {
        ed.jrp = None;
        ed.shortcut = None
    }
    ed.path = path.clone();
    if env.preview {
        ed.open_preview(step);
        return vec![];
    }
    ed.loading = true;
    ed.seq = ed.seq.wrapping_add(1);
    vec![Effect::LoadKeys {
        step,
        game_path: path,
        seq: ed.seq,
    }]
}

/// Take the lock for a write. Nothing writes in a preview or while something else works.
fn begin(state: &mut State, env: &Env, label: &'static str) -> bool {
    if state.locked() || env.preview {
        return false;
    }
    state.operation = Some(label);
    true
}

fn seed(state: &mut State, env: &Env) -> Vec<Effect> {
    if env.preview {
        return go(state, Event::Next, env);
    }
    if !begin(state, env, SAVING) {
        return vec![];
    }
    vec![Effect::SeedNote]
}

fn save(state: &mut State, env: &Env) -> Vec<Effect> {
    if state.locked() || state.game_running() {
        return vec![];
    }
    let step = state.flow.step;
    let path = state.game.path.clone();
    state.keys.selected = None;
    if env.preview {
        return go(state, Event::Next, env);
    }
    if step == Step::ElementKeys {
        let Some((tab, keys)) = state.keys.note.as_mut().and_then(KeyEditor::save_hand) else {
            return vec![];
        };
        if !begin(state, env, SAVING) {
            return vec![];
        }
        vec![Effect::SaveNote { tab, keys }]
    } else {
        let Some(game_path) = path.filter(|p| Some(p) == state.keys.path.as_ref()) else {
            return vec![];
        };
        let Some((style, keys)) = state.keys.jrp.as_mut().and_then(KeyEditor::save_keys) else {
            return vec![];
        };
        if !begin(state, env, SAVING) {
            return vec![];
        }
        vec![Effect::SaveJrp {
            game_path,
            style,
            keys,
        }]
    }
}

fn save_shortcut(state: &mut State, shortcut: UmmShortcut, env: &Env) -> Vec<Effect> {
    state.keys.recording = false;
    state.keys.notice = None;
    if env.preview {
        state.keys.shortcut = Some(shortcut);
        state.keys.notice = Some("onboarding.shortcut.saved");
        return vec![];
    }
    let Some(game_path) = state
        .game
        .path
        .clone()
        .filter(|p| Some(p.as_str()) == state.keys.path.as_deref())
    else {
        return vec![];
    };
    if !begin(state, env, SAVING_SHORTCUT) {
        return vec![];
    }
    vec![Effect::SaveShortcut {
        game_path,
        shortcut,
    }]
}

// ── Keys ──

/// A key press. The guide takes it (`state.claimed`) while an error dialog, a menu, a key
/// capture, the TUF slides or the before/after handle is using it.
fn key(state: &mut State, press: KeyPress, env: &Env) -> Vec<Effect> {
    state.claimed = false;
    if !state.open || state.gate.modal {
        return vec![];
    }
    let escape = press.key == "escape";
    if state.batch.error.is_some() {
        state.claimed = true;
        if escape {
            state.batch.error = None;
        }
        return vec![];
    }
    if escape && (state.language || state.details) {
        state.claimed = true;
        state.language = false;
        state.details = false;
        return vec![];
    }
    let capturing = state.keys.recording || state.keys.selected.is_some();
    if capturing && !state.locked() && !state.game_running() {
        state.claimed = true;
        if press.held {
            return vec![];
        }
        if press.code == "Escape" {
            state.keys.blur();
            state.keys.notice = None;
        } else if state.keys.recording {
            let m = binding::Modifiers {
                ctrl: press.control,
                alt: press.alt,
                shift: press.shift,
                meta: press.platform,
            };
            match UmmShortcut::capture(&press.code, m) {
                Some(shortcut) => return save_shortcut(state, shortcut, env),
                None => state.keys.notice = Some("onboarding.shortcut.unsupported"),
            }
        } else {
            let step = state.flow.step;
            state.keys.bind(step, &press.code, env.platform)
        }
        return vec![];
    }
    let effects = if state.flow.step == Step::TufIntro {
        tuf_key(state, &press, env)
    } else {
        tour_key(state, &press)
    };
    state.claimed = effects.is_some();
    effects.unwrap_or_default()
}

/// The before/after handle moves with the arrow keys while it has the keyboard.
fn tour_key(state: &mut State, press: &KeyPress) -> Option<Vec<Effect>> {
    if !state.tour.focused || state.locked() {
        return None;
    }
    let split = &mut state.tour.split;
    *split = match press.key.as_str() {
        "left" | "down" => split.saturating_sub(1),
        "right" | "up" => split.saturating_add(1).min(100),
        "home" => 0,
        "end" => 100,
        _ => return None,
    };
    Some(vec![])
}

/// Tab moves between the heading, the mode tabs and the slider of the difficulty slide, the arrow
/// keys act on the one that has the keyboard, and anywhere else they turn the slide.
fn tuf_key(state: &mut State, press: &KeyPress, env: &Env) -> Option<Vec<Effect>> {
    if press.control || press.alt || press.platform || state.locked() {
        return None;
    }
    let key = press.key.as_str();
    let slides = &mut state.tuf;
    if slides.intro.slide() == Slide::Difficulty {
        let slider = slides.intro.difficulty.slider();
        if key == "tab" {
            slides.focus = match (slides.focus, press.shift) {
                (Focus::Heading, false) | (Focus::Slider, true) => Focus::Tabs,
                (Focus::Tabs, false) | (Focus::Heading, true) if slider.is_some() => Focus::Slider,
                _ => Focus::Heading,
            };
            return Some(vec![]);
        }
        if slides.focus == Focus::Tabs {
            let control = match key {
                "left" => Control::Left,
                "right" => Control::Right,
                "home" => Control::Home,
                "end" => Control::End,
                _ => return None,
            };
            change(state, control, Focus::Tabs);
            return Some(vec![]);
        }
        if slides.focus == Focus::Slider
            && let Some((min, max)) = slider
        {
            let d = &slides.intro.difficulty;
            let v = match key {
                "left" | "down" => rating(d).saturating_sub(1),
                "right" | "up" => rating(d) + 1,
                "home" => min,
                "end" => max,
                _ => return None,
            };
            change(state, Control::Value(v), Focus::Slider);
            return Some(vec![]);
        }
    }
    let event = match key {
        "left" => Navigation::Left,
        "right" => Navigation::Right,
        _ => return None,
    };
    Some(move_slide(state, event, env))
}

fn move_slide(state: &mut State, event: Navigation, env: &Env) -> Vec<Effect> {
    if state.locked() {
        return vec![];
    }
    let slides = &mut state.tuf;
    let slide = slides.intro.slide();
    let old = take(&mut slides.intro.difficulty);
    match slides.intro.navigate(event, false, false) {
        Transition::Continue => go(state, Event::Next, env),
        Transition::Stay => {
            slides.intro.difficulty = old;
            vec![]
        }
        Transition::Move { .. } => {
            slides.focus = Focus::Heading;
            slides.from = Some((slide, old));
            slides.moves = slides.moves.wrapping_add(1);
            vec![]
        }
    }
}

fn change(state: &mut State, control: Control, focus: Focus) {
    if state.locked() {
        return;
    }
    let slides = &mut state.tuf;
    let before = slides.intro.difficulty.icon();
    slides.intro.difficulty.change(control, false);
    if before != slides.intro.difficulty.icon() {
        slides.emblems = slides.emblems.wrapping_add(1);
    }
    slides.focus = focus;
}
