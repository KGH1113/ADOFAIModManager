//! Interpolate the actual hand rig. Hover only changes the vertex colours,
//! while selecting a slot also changes joint rotations. Both can retarget.
use super::*;
use model::{hand, keys::Hand};
use std::rc::Rc;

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
type Pose = ([f64; 5], [f64; 6], Rc<Vec<hand::Face>>);
#[derive(Default)]
struct HandPose {
    fingers: [Tween; 5],
    glow: [Tween; 6],
    cached: Option<Pose>,
}
impl HandPose {
    fn draw(
        &mut self,
        side: Hand,
        finger: Option<usize>,
        hover: Option<usize>,
        reduced: bool,
        w: &Window,
    ) -> AnyElement {
        let press =
            std::array::from_fn(|i| self.fingers[i].sample(finger == Some(i), false, reduced, w));
        let highlight =
            std::array::from_fn(|i| self.glow[i].sample(hover == Some(i), true, reduced, w));
        if press == [0.; 5] && highlight == [0.; 6] {
            let file = if side == Hand::Left {
                "hand/left-1.svg"
            } else {
                "hand/right-1.svg"
            };
            return img(file)
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element();
        }
        let faces = if let Some((p, h, faces)) = &self.cached
            && *p == press
            && *h == highlight
        {
            faces.clone()
        } else {
            let faces = Rc::new(hand::pose(&press, &highlight, hand::ACCENT).faces);
            self.cached = Some((press, highlight, faces.clone()));
            faces
        };
        canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                for f in faces.iter() {
                    let [a, b, c] = f.points.map(|pt| {
                        let x = if side == Hand::Left {
                            pt.x
                        } else {
                            250. - pt.x
                        };
                        bounds.origin
                            + point(
                                bounds.size.width * (x / 250.) as f32,
                                bounds.size.height * (pt.y / 280.) as f32,
                            )
                    });
                    let mut triangle = Path::new(a);
                    triangle.line_to(b);
                    triangle.line_to(c);
                    let [r, g, b] = f.fill;
                    w.paint_path(triangle, rgb(u32::from_be_bytes([0, r, g, b])));
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}
#[derive(Default)]
pub(super) struct Motion([HandPose; 2]);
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
