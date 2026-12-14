//! The onboarding state machine lives in amm-models. Only transient UI and
//! in-flight work live here. Nothing on the first-run path writes to a game
//! until a player explicitly requests installation or saves a binding.
mod alpha;
mod install;
mod keys;
pub mod orbital;
mod scenes;
pub(crate) use keys::modifiers;
mod batch;
mod media;
mod motion;
#[cfg(debug_assertions)]
mod preview;
mod recommendations;
#[cfg(test)]
mod tests;
mod tour;
mod tuf;

use crate::{
    pages::Page,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_core::settings::LANGS;
use amm_models::{
    Platform,
    installation::Installation,
    onboarding::{self as model, Event, Recommendation as Mod, Route, Step},
};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct State {
    flow: model::State,
    language: bool,
    hover: [motion::Hover; 2],
    transition: Option<Box<Outgoing>>,
    alpha: alpha::Guide,
    keys: keys::Editor,
    tour: tour::Tour,
    batch: batch::Batch,
    tuf: tuf::Slides,
    details: bool,
    manual_seen: bool,
    reduced: bool,
    clips: media::Clips,
    #[cfg(debug_assertions)]
    preview_platform: Option<Platform>,
}

// The outgoing layer retains visual state for 220 ms, but never owns a
// running poll, key listener or installation operation.
struct Outgoing {
    flow: model::State,
    alpha: alpha::Guide,
    tour: tour::Tour,
    tuf: tuf::Slides,
    manual_seen: bool,
    at: Instant,
}
impl Outgoing {
    fn swap_view(&mut self, active: &mut State) {
        use std::mem::swap;
        swap(&mut self.flow, &mut active.flow);
        swap(&mut self.alpha, &mut active.alpha);
        swap(&mut self.tour, &mut active.tour);
        swap(&mut self.tuf, &mut active.tuf);
        swap(&mut self.manual_seen, &mut active.manual_seen);
    }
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

#[cfg(target_os = "macos")]
fn reduce_motion() -> bool {
    use objc2::{
        class, msg_send,
        runtime::{AnyObject, Bool},
    };
    // SAFETY: called on the main thread. NSWorkspace owns sharedWorkspace.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let value: Bool = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        value.as_bool()
    }
}
#[cfg(windows)]
fn reduce_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) != 0
            && enabled == 0
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
fn reduce_motion() -> bool {
    std::env::var("GTK_ENABLE_ANIMATIONS").as_deref() == Ok("0")
}

fn first_run(prefs: &amm_core::settings::Settings) -> bool {
    !prefs.welcome_seen && !prefs.completed
}
pub(crate) fn initialize(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    s.onboarding.reduced = reduce_motion();
    if !s.preview && first_run(&s.prefs) {
        s.onboarding_open = true;
        s.prefs.welcome_seen = true;
        s.save_preferences(cx);
    }
    #[cfg(debug_assertions)]
    if s.preview
        && let Ok(name) = std::env::var("AMM_ONBOARDING")
    {
        preview::show(s, &name, cx);
    }
    cx.observe_window_activation(window, |s, w, cx| {
        if !s.onboarding_open {
            return;
        }
        if !w.is_window_active() {
            s.onboarding.keys.blur();
            s.onboarding.alpha.copied = false;
            s.onboarding.language = false;
            s.onboarding.details = false;
            cx.notify();
        } else {
            s.onboarding.reduced = reduce_motion();
            if s.onboarding.flow.step == Step::Alpha {
                alpha::check(s, cx)
            }
        }
    })
    .detach();
}

pub fn replay(s: &mut Shell, cx: &mut Context<Shell>) {
    if !s.locked() {
        s.installation.on_manual_continue = None;
        s.onboarding = State {
            reduced: reduce_motion(),
            ..State::default()
        };
        s.onboarding_open = true;
        s.settings_open = false;
        cx.notify()
    }
}

fn finish(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.locked() {
        return;
    }
    s.onboarding_open = false;
    s.installation.on_manual_continue = None;
    s.onboarding = State::default();
    s.prefs.completed = true;
    s.prefs.welcome_seen = true;
    s.save_preferences(cx);
    s.navigate(
        if s.installed() {
            Page::Mods
        } else {
            Page::Installation
        },
        cx,
    );
}

fn platform(_shell: &Shell) -> Platform {
    #[cfg(debug_assertions)]
    if let Some(p) = _shell.onboarding.preview_platform {
        return p;
    }
    if cfg!(target_os = "macos") {
        Platform::Macos
    } else if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Linux
    }
}

fn game(s: &Shell) -> Installation {
    s.installation.manager.game.clone().unwrap_or_else(|| {
        amm_models::engine::parse(serde_json::json!({"ok":false,"detected":false}))
            .expect("empty installation")
            .into()
    })
}

fn present(g: &Installation, k: Mod) -> bool {
    g.mods
        .iter()
        .any(|m| m.installed && m.id.eq_ignore_ascii_case(k.info().installed_id))
}

fn send(s: &mut Shell, event: Event, cx: &mut Context<Shell>) {
    if s.locked() || !s.onboarding_open {
        return;
    }
    let g = game(s);
    let old = s.onboarding.flow;
    let new = old.transition(event, g.alpha_installed, present(&g, Mod::Jrp));
    if old == new {
        return;
    }
    let state = &mut s.onboarding;
    state.alpha.poll = None;
    state.transition = Some(Box::new(Outgoing {
        flow: old,
        alpha: std::mem::take(&mut state.alpha),
        tour: std::mem::take(&mut state.tour),
        tuf: std::mem::take(&mut state.tuf),
        manual_seen: std::mem::take(&mut state.manual_seen),
        at: Instant::now(),
    }));
    state.flow = new;
    s.installation.on_manual_continue = if new.step == Step::Installation {
        Some(continue_installation)
    } else {
        None
    };
    state.language = false;
    state.hover = Default::default();
    state.details = false;
    state.keys.blur();
    state.keys.read = None;
    match new.step {
        Step::Alpha => alpha::watch(s, cx),
        Step::ModSettings | Step::KeyBindings | Step::ElementKeys => keys::load(s, cx),
        _ => {}
    }
    cx.notify();
}

pub fn continue_installation(s: &mut Shell, cx: &mut Context<Shell>) {
    if s.onboarding_open && s.onboarding.flow.step == Step::Installation {
        send(s, Event::Next, cx)
    }
}

pub(crate) fn key_down(
    s: &mut Shell,
    e: &KeyDownEvent,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> bool {
    if !s.onboarding_open || s.modal_open() {
        return false;
    }
    if s.onboarding.batch.error.is_some() {
        if e.keystroke.key == "escape" {
            s.onboarding.batch.error = None;
            cx.notify()
        }
        return true;
    }
    if e.keystroke.key == "escape" && (s.onboarding.language || s.onboarding.details) {
        s.onboarding.language = false;
        s.onboarding.details = false;
        cx.notify();
        return true;
    }
    if keys::capture(s, e, cx) {
        return true;
    }
    if s.onboarding.flow.step == Step::TufIntro {
        return tuf::keyboard(s, e, w, cx);
    }
    tour::keyboard(s, e, cx)
}

fn advance(
    s: &Shell,
    cx: &Context<Shell>,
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
fn description(s: &Shell, label: &str) -> Div {
    muted(s.t(label))
        .text_size(u(if s.compact { 13. } else { 14. }))
        .line_height(u(if s.compact { 22. } else { 24. }))
        .mt(u(if s.compact { 8. } else { 16. }))
}
fn language(s: &Shell, cx: &Context<Shell>) -> impl IntoElement {
    let trigger = icon_button(
        "welcome-lang",
        "globe",
        s.t("settings.language"),
        true,
        cx.listener(|s, _, _, cx| {
            s.onboarding.language = !s.onboarding.language;
            cx.notify();
        }),
    )
    .relative();
    let mut group = div().relative().size(u(36.)).child(trigger);
    if s.onboarding.language {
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
                    .child(div().size(u(16.)).when(s.prefs.language == LANGS[i], |e| {
                        e.child(icon("check", 16., FOREGROUND))
                    }))
                    .child(label)
                    .text_size(u(13.))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        cx.stop_propagation();
                        s.prefs.language = LANGS[i].into();
                        s.onboarding.language = false;
                        s.save_preferences(cx);
                    }))
            }));
        group = group.child(
            div()
                .absolute()
                .top_0()
                .pt(u(40.))
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.onboarding.language = false;
                    cx.notify();
                }))
                .right_0()
                .w(u(212.))
                .child(deferred(panel).with_priority(2)),
        );
    }
    group
}
fn footer(s: &Shell, g: &Installation, cx: &Context<Shell>) -> Div {
    let flow = s.onboarding.flow;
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
    let (prev, t) = s.onboarding.transition.as_ref().map_or((idx, 1.), |old| {
        (
            old.flow.progress(g.alpha_installed, present(g, Mod::Jrp)).0,
            progress(old.at, 180.),
        )
    });
    row()
        .w_full()
        .justify_between()
        .flex_shrink_0()
        .h(u(if s.compact { 38. } else { 44. }))
        .pt(u(if s.compact { 6. } else { 12. }))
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
    s: &mut Shell,
    g: &Installation,
    area: Area,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    match s.onboarding.flow.step {
        Step::Welcome => scenes::welcome(s, area, cx),
        Step::Experience => scenes::experience(s, area, window, cx),
        Step::Alpha => alpha::render(s, g, area, window, cx),
        Step::Installation => install::render(s, g, area, window, cx),
        Step::Ready => scenes::ready(s, g, area, cx),
        Step::Route => scenes::route(s, g, area, window, cx),
        Step::Element => tour::render(s, g, area, window, cx),
        Step::ModSettings => keys::shortcut(s, g, area, window, cx),
        Step::ElementKeys | Step::KeyBindings => keys::render(s, g, area, window, cx),
        Step::TufIntro => tuf::render(s, area, window, cx),
        _ => recommendations::render(s, g, area, window, cx),
    }
}

pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let size = window.viewport_size();
    let area = Area::new(
        size.width / window.rem_size() * 16.,
        size.height / window.rem_size() * 16.,
    );
    let g = game(s);
    let step = s.onboarding.flow.step;
    // Settings reopens the guide by replacing its state with Default.
    // A manual installation callback from the prior visit must not survive.
    if step == Step::Welcome {
        s.installation.on_manual_continue = None;
        s.onboarding.reduced = reduce_motion();
    }
    if s.modal_open() || s.updates.blocking(cx) {
        s.onboarding.keys.blur();
    }
    let pad = if s.compact { 8. } else { 12. };
    let mut incoming = column()
        .relative()
        .flex_1()
        .min_h_0()
        .py(u(pad))
        .items_center()
        .justify_center();
    let mut stage = column().relative().flex_1().min_h_0();
    if let Some(mut old) = s.onboarding.transition.take() {
        let t = progress(old.at, if s.onboarding.reduced { 100. } else { 220. });
        if t < 1. {
            let opacity = ease(t);
            let direction = if s.onboarding.reduced {
                0.
            } else if old.flow.step as usize > step as usize {
                -1.
            } else {
                1.
            };
            old.swap_view(&mut s.onboarding);
            let departing = scene(s, &g, area, window, cx);
            old.swap_view(&mut s.onboarding);
            stage = stage.child(
                column()
                    .id("outgoing")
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
            s.onboarding.transition = Some(old);
            window.request_animation_frame();
        }
    }
    if s.onboarding.transition.is_none() {
        s.onboarding
            .clips
            .retain(step, s.onboarding.tour.active, window, cx);
    }
    let body = scene(s, &g, area, window, cx);
    column()
        .id("onboarding")
        .size_full()
        .px(u(if s.compact || area.w <= 844. {
            28.
        } else {
            36.
        }))
        .pt(u(if s.compact { 22. } else { 44. }))
        .pb(u(if s.compact { 14. } else { 20. }))
        .child(
            row()
                .justify_end()
                .flex_shrink_0()
                .pb(u(if s.compact { 0. } else { 20. }))
                .child(language(s, cx)),
        )
        .child(stage.child(incoming.child(body)))
        .child(footer(s, &g, cx))
        .children(batch::error_dialog(s, cx))
        .into_any_element()
}

// Invert the time axis of a CSS cubic-bezier before sampling its value.
fn bezier(x: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if x <= 0. || x >= 1. {
        return x.clamp(0., 1.);
    }
    let cubic = |t: f32, a: f32, b: f32| {
        3. * (1. - t).powi(2) * t * a + 3. * (1. - t) * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..12 {
        let mid = (lo + hi) * 0.5;
        if cubic(mid, x1, x2) < x {
            lo = mid
        } else {
            hi = mid
        }
    }
    cubic((lo + hi) * 0.5, y1, y2)
}
