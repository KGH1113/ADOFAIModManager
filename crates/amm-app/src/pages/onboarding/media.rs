//! WebP frames use the encoded timestamps. The shortcut preview loops from
//! frame 144 of the 60 Hz source, and shares this clock with the keycaps.
use super::*;
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(super) struct Clips(HashMap<&'static str, Option<Instant>>);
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
fn timeline(image: &RenderImage, elapsed: f64, trim: f64) -> (f64, usize) {
    let durations = (0..image.frame_count()).map(|i| Duration::from(image.delay(i)).as_secs_f64());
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
            return (time, i);
        }
    }
    (time, 0)
}
fn frame(image: Arc<RenderImage>, index: usize) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let target = ObjectFit::Contain.get_bounds(bounds, image.size(index));
            let _ = w.paint_image(target, Corners::all(px(0.)), image, index, false);
        },
    )
    .size_full()
}
pub(super) fn clip(
    s: &mut Shell,
    name: &'static str,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> (Div, f64) {
    let mut view = row()
        .justify_center()
        .size_full()
        .overflow_hidden()
        .bg(rgb(BACKGROUND));
    let mut time = 0.;
    let clock = s.onboarding.clips.0.entry(name).or_default();
    match window.use_asset::<ImgResourceLoader>(&resource(name), cx) {
        Some(Ok(data)) if data.frame_count() > 0 => {
            let start = clock.get_or_insert_with(Instant::now);
            let trim = if name == "modSettings" {
                144. / 60.
            } else {
                0.
            };
            let (t, index) = timeline(&data, start.elapsed().as_secs_f64(), trim);
            if data.frame_count() > 1 {
                window.request_animation_frame()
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
