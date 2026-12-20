use super::*;
use std::cell::Cell;

#[derive(Clone, Copy)]
struct Change {
    at: Instant,
    from: f32,
    target: f32,
}

/// A retargetable CSS transition. A new hover starts at the current interpolated
/// value, and a control mounted in an active state never animates from zero.
#[derive(Default)]
pub(super) struct Tween(Cell<Option<Change>>);
impl Tween {
    pub fn sample(&self, on: bool, duration: f32, reduced: bool, w: &Window) -> f32 {
        let target = if on { 1. } else { 0. };
        let mut value = target;
        if let Some(change) = self.0.get()
            && !reduced
        {
            let t = progress(change.at, duration);
            let eased = bezier(t, [0.25, 0.1, 0.25, 1.]);
            value = change.from + (change.target - change.from) * eased;
            if t < 1. || change.target != target {
                w.request_animation_frame();
            }
            if change.target == target {
                return value;
            }
        }
        self.0.set(Some(Change {
            at: Instant::now(),
            from: value,
            target,
        }));
        value
    }
}

pub(super) fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let channel = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: channel(a.a, b.a),
    }
}

#[derive(Default)]
pub(super) struct Hover {
    inside: bool,
    start: Option<Instant>,
    from: f32,
}
impl Hover {
    /// Render-time value; keeps the animation running while it moves.
    pub fn amount(&self, ms: f32, ease_out: bool, reduced: bool, window: &Window) -> f32 {
        if self
            .start
            .is_some_and(|start| !reduced && progress(start, ms) < 1.)
        {
            window.request_animation_frame();
        }
        self.value(ms, ease_out, reduced)
    }
    /// Event-time value. `request_animation_frame` needs a view being rendered
    /// and panics inside a hover listener, which aborts the app on macOS.
    fn value(&self, ms: f32, ease_out: bool, reduced: bool) -> f32 {
        let target = if self.inside { 1. } else { 0. };
        let Some(start) = self.start.filter(|_| !reduced) else {
            return target;
        };
        let t = progress(start, ms);
        let v = if ease_out {
            ease(t)
        } else {
            bezier(t, [0.25, 0.1, 0.25, 1.])
        };
        self.from + (target - self.from) * v
    }
}
pub(super) fn track(
    index: usize,
    ms: f32,
    cx: &Context<Store>,
) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    cx.listener(move |s, entered: &bool, _, cx| {
        let reduced = s.view.onboarding.reduced;
        let hover = &mut s.view.onboarding.hover[index];
        if hover.inside != *entered {
            hover.from = hover.value(ms, false, reduced);
            hover.inside = *entered;
            hover.start = Some(Instant::now());
            cx.notify()
        }
    })
}
