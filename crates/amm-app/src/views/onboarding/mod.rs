//! The welcome guide's screens. Every decision (the step, what is selected, what installs, the
//! key bindings and their conflicts, how the install went) is `amm_domain::onboarding`'s. This
//! folder draws that state, and keeps what only the window needs in `ViewState`. Nothing on the
//! first-run path writes to a game until a player explicitly requests installation or saves a
//! binding.
mod alpha;
mod av1;
mod install;
mod keys;
pub mod orbital;
mod scenes;
pub(crate) use keys::modifiers;
mod batch;
mod governor;
mod media;
mod motion;
mod recommendations;
mod stream;
mod tour;
mod tuf;
mod view_state;
pub use view_state::ViewState;

use crate::{
    platform::window::WINDOWS_TITLEBAR,
    store::Store,
    ui::{theme::*, *},
};
use amm_domain::settings::LANGS;
use amm_domain::{Action, settings};
use amm_domain::{
    Platform,
    game::Installation,
    onboarding::{
        self as model, Event, Recommendation as Mod, Route, Step, action::Action as Guide,
        state::State,
    },
};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

/// The state the guide draws: the step that is fading out while it fades, the current one
/// otherwise.
fn ob(s: &Store) -> &State {
    s.view
        .onboarding
        .shown
        .as_ref()
        .unwrap_or(&s.app.onboarding)
}

#[derive(Clone, Copy)]
struct Area {
    w: f32,
    h: f32,
    title: f32,
    height: f32,
}
impl Area {
    fn new(width: f32, height: f32) -> Self {
        let small = height <= 700.;
        Self {
            w: width - if small || width <= 900. { 56. } else { 72. },
            h: height - if small { 126. } else { 188. },
            title: if small {
                28.
            } else {
                (width * 0.03).clamp(26., 34.)
            },
            height,
        }
    }
}

pub(crate) fn initialize(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) {
    s.view.onboarding.reduced = reduce_motion();
    // A first run opens the guide (`flow`). An offline scene opened its own.
    s.dispatch(Action::Onboarding(Guide::Started), cx);
    cx.observe_window_activation(window, |s, w, cx| {
        if !s.app.onboarding.open {
            return;
        }
        if w.is_window_active() {
            s.view.onboarding.reduced = reduce_motion();
        }
        s.dispatch(
            Action::Onboarding(Guide::Activated(w.is_window_active())),
            cx,
        );
    })
    .detach();
}

fn finish(s: &mut Store, cx: &mut Context<Store>) {
    s.dispatch(Action::Onboarding(Guide::Finish), cx);
}

fn platform(s: &Store) -> Platform {
    if let Some(p) = s.view.onboarding.platform {
        return p;
    }
    s.platform()
}

fn game(s: &Store) -> Installation {
    s.app
        .game
        .installation
        .clone()
        .unwrap_or_else(model::state::absent)
}

fn present(g: &Installation, k: Mod) -> bool {
    model::present(g, k)
}

fn send(s: &mut Store, event: Event, cx: &mut Context<Store>) {
    s.dispatch(Action::Onboarding(Guide::Go(event)), cx);
}

pub(crate) fn error_open(s: &Store) -> bool {
    s.app.onboarding.error_open()
}

/// A key press while the guide is open. True when the guide took it.
pub(crate) fn key_down(
    s: &mut Store,
    e: &KeyDownEvent,
    _: &mut Window,
    cx: &mut Context<Store>,
) -> bool {
    if !s.app.onboarding.listening() || s.modal_open() {
        return false;
    }
    let m = e.keystroke.modifiers;
    let press = model::action::KeyPress {
        key: e.keystroke.key.clone(),
        code: keys::physical(&e.keystroke.key),
        shift: m.shift,
        control: m.control,
        alt: m.alt,
        platform: m.platform,
        held: e.is_held,
    };
    s.dispatch(Action::Onboarding(Guide::Key(press)), cx);
    s.app.onboarding.claimed
}

fn advance(
    s: &Store,
    cx: &Context<Store>,
    label: &str,
    event: Event,
    variant: Variant,
) -> Stateful<Div> {
    let fg = match variant {
        Variant::Primary => PRIMARY_TEXT,
        Variant::Ghost => MUTED,
        _ => FOREGROUND,
    };
    button(
        SharedString::from(format!("advance-{label}")),
        variant,
        ButtonSize::Normal,
        None,
        s.t(label),
        !s.locked(),
        cx.listener(move |s, _, _, cx| send(s, event, cx)),
    )
    .child(icon("right", 18., fg))
}
fn eyebrow(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(u(11.))
        .line_height(u(17.))
        .text_color(rgb(BRAND_TEXT))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}
fn description(s: &Store, label: &str) -> Div {
    muted(s.t(label))
        .text_size(u(if s.app.ui.compact { 13. } else { 14. }))
        .line_height(u(if s.app.ui.compact { 22. } else { 24. }))
        .mt(u(if s.app.ui.compact { 8. } else { 16. }))
}
pub(super) fn language(s: &Store, cx: &Context<Store>) -> impl IntoElement {
    let height = if WINDOWS_TITLEBAR { 28. } else { 36. };
    let trigger = icon_button(
        "welcome-lang",
        "globe",
        s.t("settings.language"),
        true,
        cx.listener(|s, _, _, cx| s.dispatch(Action::Onboarding(Guide::ToggleLanguage), cx)),
    )
    .h(u(height))
    .relative();
    let mut group = div().relative().w(u(36.)).h(u(height)).child(trigger);
    if ob(s).language {
        let labels = [
            s.t("settings.system"),
            "한국어".into(),
            "English".into(),
            "Español (Latinoamérica)".into(),
            "简体中文".into(),
        ];
        let panel = popover()
            .w(u(212.))
            .p(u(5.))
            .children(labels.into_iter().enumerate().map(|(i, label)| {
                row()
                    .id(("welcome-locale", i))
                    .rounded(u(8.))
                    .h(u(36.))
                    .px(u(10.))
                    .gap(u(9.))
                    .cursor_pointer()
                    .hover(|e| e.bg(rgb(ACCENT)))
                    .child(
                        div()
                            .size(u(16.))
                            .when(s.app.settings.prefs.language == LANGS[i], |e| {
                                e.child(icon("check", 16., FOREGROUND))
                            }),
                    )
                    .child(label)
                    .text_size(u(13.))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        cx.stop_propagation();
                        s.dispatch(Action::Onboarding(Guide::CloseLanguage), cx);
                        s.dispatch(Action::Settings(settings::Action::ChooseLanguage(i)), cx);
                    }))
            }));
        group = group.child(
            div()
                .absolute()
                .top_0()
                .pt(u(height + 4.))
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.dispatch(Action::Onboarding(Guide::CloseLanguage), cx)
                }))
                .right_0()
                .w(u(212.))
                .child(deferred(panel).with_priority(2)),
        );
    }
    group
}
fn footer(s: &Store, g: &Installation, cx: &Context<Store>) -> Div {
    let flow = ob(s).flow;
    let (idx, count) = flow.progress(g.alpha_installed, present(g, Mod::Jrp));
    let mut actions = row().gap(u(8.));
    if !matches!(flow.step, Step::Welcome | Step::Experience) {
        actions = actions.child(button(
            "welcome-back",
            Variant::Ghost,
            ButtonSize::Small,
            Some("left"),
            s.t("onboarding.back"),
            !s.locked(),
            cx.listener(|s, _, _, cx| send(s, Event::Back, cx)),
        ));
    }
    if matches!(flow.step, Step::TufIntro | Step::Installation) {
        let (key, ev) = if flow.step == Step::Installation {
            ("onboarding.later", Event::Defer)
        } else {
            ("onboarding.skip", Event::Next)
        };
        actions = actions.child(button(
            "welcome-skip",
            Variant::Ghost,
            ButtonSize::Small,
            None,
            s.t(key),
            !s.locked(),
            cx.listener(move |s, _, _, cx| send(s, ev, cx)),
        ));
    }
    let (prev, t) = fading(s).map_or((idx, 1.), |(old, at)| {
        (
            old.flow.progress(g.alpha_installed, present(g, Mod::Jrp)).0,
            progress(at, 180.),
        )
    });
    row()
        .w_full()
        .justify_between()
        .flex_shrink_0()
        .h(u(if s.app.ui.compact { 38. } else { 44. }))
        .pt(u(if s.app.ui.compact { 6. } else { 12. }))
        .border_t_1()
        .border_color(rgba(BORDER))
        .child(actions)
        .child(row().gap(u(5.)).children((0..count).map(|i| {
            let tint = if idx == Some(i) {
                if prev == idx { 1. } else { t }
            } else if prev == Some(i) {
                1. - t
            } else {
                0.
            };
            div()
                .w(u(18.))
                .h(u(3.))
                .rounded_full()
                .bg(rgb(ACCENT))
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .bg(rgb(PRIMARY))
                        .opacity(tint),
                )
        })))
}
fn progress(start: Instant, ms: f32) -> f32 {
    (start.elapsed().as_secs_f32() * 1000. / ms).min(1.)
}
fn ease(t: f32) -> f32 {
    bezier(t, [0., 0., 0.58, 1.])
}

fn scene(
    s: &mut Store,
    g: &Installation,
    area: Area,
    window: &mut Window,
    cx: &mut Context<Store>,
) -> AnyElement {
    match ob(s).flow.step {
        Step::Welcome => scenes::welcome(s, area, cx),
        Step::Experience => scenes::experience(s, area, window, cx),
        Step::Alpha => alpha::render(s, g, area, window, cx),
        Step::Installation => install::render(s, g, area, window, cx),
        Step::Ready => scenes::ready(s, g, area, cx),
        Step::Route => scenes::route(s, g, area, window, cx),
        Step::Element => tour::render(s, g, area, window, cx),
        Step::ModSettings => keys::shortcut(s, g, area, window, cx),
        Step::ElementKeys | Step::KeyBindings => keys::render(s, g, area, window, cx),
        Step::TufIntro => {
            tuf::sync(s);
            tuf::render(s, area, window, cx)
        }
        _ => recommendations::render(s, g, area, window, cx),
    }
}

/// The step the guide just left, while it fades out, and when the fade began.
fn fading(s: &Store) -> Option<(&model::state::Leaving, Instant)> {
    let at = s.view.onboarding.moved_at?;
    let old = s.app.onboarding.leaving.as_deref()?;
    let ms = if s.view.onboarding.reduced {
        100.
    } else {
        220.
    };
    (progress(at, ms) < 1.).then_some((old, at))
}

/// A move to another step (or a restart) starts the fade clock, and the motion state of the old
/// step goes with it.
fn moved(s: &mut Store) {
    let moves = s.app.onboarding.moves;
    let view = &mut s.view.onboarding;
    if view.seen != moves {
        view.seen = moves;
        view.moved_at = Some(Instant::now());
        view.hover = Default::default();
        view.departing = Some(Box::new((
            std::mem::take(&mut view.alpha),
            std::mem::take(&mut view.tuf),
        )));
    }
}

/// The last step no longer renders when the guide closes or an update takes over.
/// Dropping the feeds also wakes any decoder blocked on a full frame queue.
pub(super) fn release_media(s: &mut Store, window: &mut Window) {
    let view = &mut s.view.onboarding;
    view.clips.clear(window);
    view.keys.release_images(window);
    #[cfg(windows)]
    if std::mem::take(&mut view.was_visible) {
        s.io.spawn_blocking(crate::platform::trim_guide_heap);
    }
}

pub fn render(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    #[cfg(windows)]
    {
        s.view.onboarding.was_visible = true;
    }
    let size = window.viewport_size();
    let area = Area::new(
        size.width / window.rem_size() * 16.,
        size.height / window.rem_size() * 16.,
    );
    let g = game(s);
    moved(s);
    let step = s.app.onboarding.flow.step;
    if step == Step::Welcome {
        s.view.onboarding.reduced = reduce_motion();
    }
    let pad = if s.app.ui.compact { 8. } else { 12. };
    // Keep the same cache as a step moves from incoming to outgoing. GPUI returns
    // the step's still images to the atlas when the fade finishes.
    let moves = s.app.onboarding.moves;
    let mut incoming = column()
        .image_cache(retain_all(("guide-images", step as usize)))
        .id(("guide-step", moves))
        .relative()
        .flex_1()
        .min_h_0()
        .py(u(pad))
        .items_center()
        .justify_center();
    let mut stage = column().relative().flex_1().min_h_0();
    let fade = fading(s).map(|(old, at)| (old.clone(), at));
    if let Some((old, at)) = fade.clone() {
        let reduced = s.view.onboarding.reduced;
        let t = progress(at, if reduced { 100. } else { 220. });
        let opacity = ease(t);
        let direction = if reduced {
            0.
        } else if old.flow.step as usize > step as usize {
            -1.
        } else {
            1.
        };
        // Draw the old step with the state and the motion it had when it was left.
        s.view.onboarding.shown = Some(s.app.onboarding.shown(&old));
        let view = &mut s.view.onboarding;
        if let Some(motion) = view.departing.as_deref_mut() {
            std::mem::swap(&mut view.alpha, &mut motion.0);
            std::mem::swap(&mut view.tuf, &mut motion.1);
        }
        let departing = scene(s, &g, area, window, cx);
        let view = &mut s.view.onboarding;
        if let Some(motion) = view.departing.as_deref_mut() {
            std::mem::swap(&mut view.alpha, &mut motion.0);
            std::mem::swap(&mut view.tuf, &mut motion.1);
        }
        view.shown = None;
        stage = stage.child(
            column()
                .image_cache(retain_all(("guide-images", old.flow.step as usize)))
                .id(("guide-step", moves.wrapping_sub(1)))
                .absolute()
                .size_full()
                .py(u(pad))
                .items_center()
                .justify_center()
                .left(u(-8. * direction * opacity))
                .opacity(1. - opacity)
                .child(departing)
                .child(div().absolute().inset_0().occlude()),
        );
        incoming = incoming
            .left(u(12. * direction * (1. - opacity)))
            .opacity(opacity);
        window.request_animation_frame();
    }
    if fade.is_none() {
        let topic = s.app.onboarding.tour.active;
        s.view.onboarding.clips.retain(step, topic, window);
        if !matches!(step, Step::ElementKeys | Step::KeyBindings) {
            s.view.onboarding.keys.release_images(window);
        }
    }
    let body = scene(s, &g, area, window, cx);
    column()
        .id("onboarding")
        .size_full()
        .px(u(if s.app.ui.compact || area.w <= 844. {
            28.
        } else {
            36.
        }))
        .pt(u(if s.app.ui.compact { 22. } else { 44. }))
        .pb(u(if s.app.ui.compact { 14. } else { 20. }))
        .child(
            row()
                .justify_end()
                .flex_shrink_0()
                .h(u(if s.app.ui.compact { 36. } else { 56. }))
                .items_start()
                .when(!WINDOWS_TITLEBAR, |e| e.child(language(s, cx))),
        )
        .child(stage.child(incoming.child(body)))
        .child(footer(s, &g, cx))
        .children(batch::error_dialog(s, cx))
        .into_any_element()
}
