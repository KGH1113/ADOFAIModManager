//! Interpolate the actual hand rig. Hover only changes the vertex colours,
//! while selecting a slot also changes joint rotations. Both can retarget.
use super::*;
use model::{hand, keys::Hand};
use std::{cell::RefCell, rc::Rc, sync::Arc};

#[derive(Clone, Copy, Default)]
struct Tween {
    from: f32,
    target: f32,
    at: Option<Instant>,
}
impl Tween {
    fn sample(&mut self, on: bool, spring: bool, reduced: bool, w: &Window) -> f64 {
        let target = if on { 1. } else { 0. };
        if reduced {
            self.target = target;
            self.at = None;
            return target as f64;
        }
        let mut value = self.target;
        if let Some(at) = self.at {
            let t = progress(
                at,
                if spring {
                    340.
                } else if self.target == 1. {
                    600.
                } else {
                    800.
                },
            );
            if t >= 1. {
                self.at = None
            } else {
                // 600 stiffness, 44 damping, mass 0.8. The two real roots are -25, -30.
                let p = if spring {
                    1. - 6. * (-25. * t * 0.34).exp() + 5. * (-30. * t * 0.34).exp()
                } else {
                    bezier(t, [0.16, 1., 0.3, 1.])
                };
                value = self.from + (self.target - self.from) * p;
            }
        }
        if self.target != target {
            self.from = value;
            self.target = target;
            self.at = Some(Instant::now());
        }
        if self.at.is_some() {
            w.request_animation_frame()
        }
        value as f64
    }
}
/// Press and glow values plus the pixel size the image was drawn at.
type Key = ([f64; 5], [f64; 6], (u32, u32));
#[derive(Default)]
struct HandPose {
    fingers: [Tween; 5],
    glow: [Tween; 6],
    cached: Option<(Key, Arc<RenderImage>)>,
    /// Replaced frames leave the sprite atlas on the next paint.
    stale: Rc<RefCell<Vec<Arc<RenderImage>>>>,
}
impl HandPose {
    fn draw(
        &mut self,
        side: Hand,
        finger: Option<usize>,
        hover: Option<usize>,
        size: (f32, f32),
        reduced: bool,
        w: &Window,
    ) -> AnyElement {
        let press =
            std::array::from_fn(|i| self.fingers[i].sample(finger == Some(i), false, reduced, w));
        let highlight =
            std::array::from_fn(|i| self.glow[i].sample(hover == Some(i), true, reduced, w));
        let scale = w.scale_factor();
        let pixels = (
            (size.0 * scale).round().max(1.) as u32,
            (size.1 * scale).round().max(1.) as u32,
        );
        let key = (press, highlight, pixels);
        let image = match &self.cached {
            Some((k, image)) if *k == key => image.clone(),
            _ => {
                let mut data = hand::raster(
                    &press,
                    &highlight,
                    hand::ACCENT,
                    pixels.0 as usize,
                    pixels.1 as usize,
                    side == Hand::Right,
                );
                for pixel in data.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                let buffer =
                    image::RgbaImage::from_raw(pixels.0, pixels.1, data).expect("hand raster size");
                let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
                if let Some((_, old)) = self.cached.replace((key, image.clone())) {
                    self.stale.borrow_mut().push(old);
                }
                image
            }
        };
        let stale = self.stale.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                for old in stale.borrow_mut().drain(..) {
                    let _ = w.drop_image(old);
                }
                let _ = w.paint_image(bounds, Corners::default(), image, 0, false);
            },
        )
        .size_full()
        .into_any_element()
    }
}
#[derive(Default)]
pub(super) struct Motion([HandPose; 2]);

impl Motion {
    pub(super) fn release(&mut self, window: &mut Window) {
        for pose in &mut self.0 {
            let cached = pose.cached.take().map(|(_, image)| image);
            for image in cached.into_iter().chain(pose.stale.borrow_mut().drain(..)) {
                let _ = window.drop_image(image);
            }
        }
    }
}

pub(super) fn render(
    s: &mut Store,
    area: f32,
    active: Option<SlotGuide>,
    hover: Option<SlotGuide>,
    w: &Window,
) -> Div {
    let height = (area - 24.).min(if area <= 190. { 155. } else { 196. });
    let mut pair = row()
        .justify_center()
        .gap(u(70.))
        .h(u(area))
        .flex_shrink_0();
    for side in [Hand::Left, Hand::Right] {
        let finger = active.filter(|g| g.hand == side).and_then(|g| g.finger);
        let highlight = hover.filter(|g| g.hand == side).map(|g| g.highlight);
        let art = s.view.onboarding.keys.hands.0[side as usize].draw(
            side,
            finger,
            highlight,
            (height * 250. / 280., height),
            s.view.onboarding.reduced,
            w,
        );
        let label = if side == Hand::Left {
            "onboarding.keys.leftHand"
        } else {
            "onboarding.keys.rightHand"
        };
        pair = pair.child(
            column()
                .items_center()
                .gap(u(7.))
                .child(
                    div()
                        .w(u(height * 250. / 280.))
                        .h(u(height))
                        .overflow_hidden()
                        .child(art),
                )
                .child(
                    muted(s.t(label))
                        .line_height(u(17.))
                        .text_size(u(11.))
                        .text_color(rgb(if finger.is_some() { BRAND_TEXT } else { MUTED })),
                ),
        );
    }
    pair
}
