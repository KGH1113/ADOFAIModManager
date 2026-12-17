//! WebP frames use the encoded timestamps. The shortcut preview loops from
//! frame 144 of the 60 Hz source, and shares this clock with the keycaps.
use super::*;
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(super) struct Clips(HashMap<&'static str, Clock>);
#[derive(Default)]
struct Clock {
    started: Option<Instant>,
    wake: Option<Task<()>>,
}
fn resource(name: &str) -> Resource {
    Resource::Embedded(format!("onboarding/{name}.webp").into())
}

impl Clips {
    pub fn retain(&mut self, step: Step, topic: usize, window: &mut Window, cx: &mut App) {
        self.0.retain(|name, _| {
            let keep = match step {
                Step::ModSettings => *name == "modSettings",
                Step::Element => *name == tour::CLIPS[topic],
                Step::Tuf => matches!(*name, "tuf" | "tufLite"),
                Step::Jrp => *name == "jrp",
                Step::Chatter => *name == "chatter",
                _ => false,
            };
            if !keep {
                let key = resource(name);
                if let Some(Ok(data)) = window.get_asset::<ImgResourceLoader>(&key, cx) {
                    let _ = window.drop_image(data);
                }
                cx.remove_asset::<ImgResourceLoader>(&key);
            }
            keep
        });
    }
}
fn timeline(
    durations: impl Iterator<Item = f64> + Clone,
    elapsed: f64,
    trim: f64,
) -> (f64, usize, f64) {
    let length = durations.clone().sum::<f64>();
    let time = if length > trim {
        trim + elapsed % (length - trim)
    } else {
        0.
    };
    let mut cursor = 0.;
    for (i, delay) in durations.enumerate() {
        cursor += delay;
        if time < cursor {
            let mut next = cursor;
            if trim > 0. {
                // The two keycaps change between some 8 Hz video frames.
                for marker in [160. / 60., 177. / 60., 201. / 60.] {
                    if marker > time {
                        next = next.min(marker);
                    }
                }
            }
            return (time, i, next - time);
        }
    }
    (time, 0, 0.125)
}
fn frame(image: Arc<RenderImage>, index: usize) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let target = ObjectFit::Contain.get_bounds(bounds, image.size(index));
            let _ = w.paint_image(
                target,
                Corners::all(w.rem_size() * (11. / 16.)),
                image,
                index,
                false,
            );
        },
    )
    .size_full()
}
pub(super) fn clip(
    s: &mut Store,
    name: &'static str,
    window: &mut Window,
    cx: &mut Context<Store>,
) -> (Div, f64) {
    let mut view = row()
        .justify_center()
        .size_full()
        .overflow_hidden()
        .bg(rgb(BACKGROUND));
    let mut time = 0.;
    let clock = s.view.onboarding.clips.0.entry(name).or_default();
    match window.use_asset::<ImgResourceLoader>(&resource(name), cx) {
        Some(Ok(data)) if data.frame_count() > 0 => {
            let start = clock.started.get_or_insert_with(Instant::now);
            let trim = if name == "modSettings" {
                144. / 60.
            } else {
                0.
            };
            let durations =
                (0..data.frame_count()).map(|i| Duration::from(data.delay(i)).as_secs_f64());
            let (t, index, delay) = timeline(durations, start.elapsed().as_secs_f64(), trim);
            if data.frame_count() > 1 && clock.wake.is_none() {
                clock.wake = Some(cx.spawn(async move |this, cx| {
                    Timer::after(Duration::from_secs_f64(delay.max(0.001))).await;
                    let _ = this.update(cx, |s, cx| {
                        if let Some(clock) = s.view.onboarding.clips.0.get_mut(name) {
                            clock.wake = None;
                            cx.notify();
                        }
                    });
                }));
            }
            time = t;
            view = view.child(frame(data, index));
        }
        Some(_) => {
            view = view.child(muted(s.t(if name == "modSettings" {
                "onboarding.modSettings.open"
            } else {
                "onboarding.video.unavailable"
            })))
        }
        None => {
            view = view.child(icon("loading", 20., MUTED));
        }
    }
    (view, time)
}
pub(super) fn panel(width: f32, height: f32) -> Div {
    div()
        .w(u(width))
        .h(u(height))
        .overflow_hidden()
        .rounded(u(12.))
        .border_1()
        .border_color(rgba(BORDER))
}

#[cfg(test)]
mod tests {
    use super::timeline;
    #[test]
    fn shortcuts_seek_on_every_loop_and_wake_between_video_frames() {
        let frames = || [0.125; 80].into_iter();
        for elapsed in [0., 7.6, 15.2] {
            let (time, frame, _) = timeline(frames(), elapsed, 144. / 60.);
            assert_eq!(frame, 19);
            assert!((time - 2.4).abs() < 1e-6);
        }
        let (time, _, wait) = timeline(frames(), 0.25, 144. / 60.);
        assert!((time + wait - 160. / 60.).abs() < 1e-6);
        assert_eq!(timeline(frames(), 10., 0.), (0., 0, 0.125));
    }
}
