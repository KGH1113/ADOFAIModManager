use super::{bezier, reduce_motion, theme::*};
use gpui::{prelude::*, *};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
mod accessibility;

fn overflow(full: Pixels, visible: Pixels) -> Pixels {
    (full - visible).max(px(0.))
}

fn duration(distance: Pixels) -> f32 {
    (f32::from(distance) / 70.).clamp(1.2, 6.)
}

#[derive(Default)]
struct Slide {
    distance: Cell<Pixels>,
    // The playhead runs in both directions on the same easing curve.
    start: Option<Instant>,
    from: f32,
    hovered: bool,
    #[cfg(target_os = "macos")]
    accessible: Option<accessibility::Label>,
}

impl Slide {
    fn progress(&self, now: Instant) -> f32 {
        let Some(start) = self.start else { return 0. };
        let elapsed =
            now.saturating_duration_since(start).as_secs_f32() / duration(self.distance.get());
        (self.from + if self.hovered { elapsed } else { -elapsed }).clamp(0., 1.)
    }

    fn hover(&mut self, hovered: bool, now: Instant) {
        self.from = self.progress(now);
        self.hovered = hovered;
        self.start = Some(if hovered && self.from == 0. {
            now + Duration::from_millis(250)
        } else {
            now
        });
    }
}

/// Measure and clip one shaped line, keeping the original label for accessibility.
pub fn sliding_text(
    id: &'static str,
    text: String,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let label: SharedString = text.replace(['\r', '\n'], " ").into();
    let state = window.use_keyed_state(id, cx, |_window, _| Slide {
        #[cfg(target_os = "macos")]
        accessible: accessibility::Label::new(_window),
        ..Slide::default()
    });
    let measure = state.clone();
    div()
        .id(id)
        .w_full()
        .h(u(18.))
        .text_color(rgb(MUTED))
        .text_size(u(12.))
        .line_height(u(18.))
        .whitespace_nowrap()
        .overflow_hidden()
        .on_hover(move |over, _, cx| {
            if !over || (state.read(cx).distance.get() > px(0.) && !reduce_motion()) {
                state.update(cx, |slide, cx| {
                    slide.hover(*over, Instant::now());
                    cx.notify();
                });
            }
        })
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let style = window.text_style();
                    let shape = |text: SharedString| {
                        let run = style.to_run(text.len());
                        window.text_system().shape_line(
                            text,
                            style.font_size.to_pixels(window.rem_size()),
                            &[run],
                            None,
                        )
                    };
                    let mut line = shape(label.clone());
                    let slide = measure.read(cx);
                    #[cfg(target_os = "macos")]
                    if let Some(accessible) = &slide.accessible {
                        accessible.update(bounds, &label);
                    }
                    let distance = overflow(line.width, bounds.size.width);
                    slide.distance.set(distance);
                    let mut origin = bounds.origin;
                    if distance > px(0.) {
                        let progress = slide.progress(Instant::now());
                        if progress != f32::from(slide.hovered) {
                            window.request_animation_frame();
                        }
                        if progress == 0. {
                            let available =
                                (bounds.size.width - shape("…".into()).width).max(px(0.));
                            let cut = line.index_for_x(available).unwrap_or(0);
                            line = shape(format!("{}…", &label[..cut]).into());
                        } else {
                            origin.x -= distance * bezier(progress, [0.42, 0., 0.58, 1.]);
                        }
                    }
                    let _ = line.paint(origin, bounds.size.height, window, cx);
                },
            )
            .size_full(),
        )
}

#[cfg(test)]
mod tests {
    use super::{Slide, duration, overflow};
    use gpui::px;
    use std::time::{Duration, Instant};

    #[test]
    fn only_overflow_moves_and_time_is_bounded() {
        assert_eq!(overflow(px(90.), px(100.)), px(0.));
        assert_eq!(overflow(px(100.), px(100.)), px(0.));
        assert_eq!(overflow(px(240.), px(100.)), px(140.));
        assert_eq!(duration(px(4.)), 1.2);
        assert_eq!(duration(px(140.)), 2.);
        assert_eq!(duration(px(900.)), 6.);
    }

    #[test]
    fn delayed_hover_reverses_without_jumping() {
        let mut slide = Slide::default();
        slide.distance.set(px(140.));
        let now = Instant::now();
        slide.hover(true, now);
        assert_eq!(slide.progress(now + Duration::from_millis(250)), 0.);
        let mid = now + Duration::from_millis(1250);
        assert_eq!(slide.progress(mid), 0.5);
        assert_eq!(slide.progress(now + Duration::from_millis(2250)), 1.);
        slide.hover(false, mid);
        assert_eq!(slide.progress(mid), 0.5);
        assert_eq!(slide.progress(mid + Duration::from_secs(1)), 0.);
    }
}
