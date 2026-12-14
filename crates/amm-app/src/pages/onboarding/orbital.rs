//! Brand component kept independently of the scenes, like orbital-artwork.tsx.
//! The 0.3.2 welcome layout does not mount it.
use super::*;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

#[derive(Clone, Copy)]
pub enum Variant {
    Pair,
    Ice,
    Fire,
}
pub struct Artwork {
    last: Instant,
    phase: f32,
    speed: f32,
    acceleration: f32,
    hover: f32,
    velocity: f32,
}
impl Default for Artwork {
    fn default() -> Self {
        Self {
            last: Instant::now(),
            phase: 0.,
            speed: 0.6,
            acceleration: 0.,
            hover: 0.,
            velocity: 0.,
        }
    }
}
impl Artwork {
    pub fn render(
        &mut self,
        variant: Variant,
        energized: bool,
        reduced: bool,
        w: &Window,
    ) -> impl IntoElement {
        let dt = self.last.elapsed().as_secs_f32().min(0.04);
        self.last = Instant::now();
        if !reduced && w.is_window_active() {
            let freq = TAU / 0.44;
            let target = if energized { PI / 3. } else { 0.6 };
            for _ in 0..4 {
                self.acceleration +=
                    ((target - self.speed) * 70. - 18. * self.acceleration) * dt / 4.;
                self.speed += self.acceleration * dt / 4.;
                self.velocity += ((energized as u8 as f32 - self.hover) * freq * freq
                    - 2. * 0.86 * freq * self.velocity)
                    * dt
                    / 4.;
                self.hover += self.velocity * dt / 4.;
            }
            self.phase = (self.phase + dt * self.speed) % TAU;
            w.request_animation_frame();
        }
        let amount = if reduced { 0. } else { self.hover };
        let phase = self.phase;
        canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let unit = bounds.size.width.min(bounds.size.height) / 200. * (1. + 0.08 * amount);
                let centre = bounds.center();
                let polar = |r: f32, a: f32| {
                    let (sin, cos) = (a + amount * PI / 10.).sin_cos();
                    centre + point(unit * (r * cos), unit * (r * sin))
                };
                let dot = |w: &mut Window, pt: Point<Pixels>, r: f32, c: Rgba| {
                    let radius = unit * r;
                    w.paint_quad(
                        fill(
                            Bounds::new(pt - point(radius, radius), size(radius * 2., radius * 2.)),
                            c,
                        )
                        .corner_radii(radius),
                    )
                };
                for r in [49., 66., 83.] {
                    let mut ring = PathBuilder::stroke(unit);
                    if r == 83. {
                        ring = ring.dash_array(&[unit * 2., unit * 6.]);
                    }
                    ring.move_to(polar(r, 0.));
                    for i in 1..=144 {
                        ring.line_to(polar(r, i as f32 * TAU / 144.))
                    }
                    if let Ok(path) = ring.build() {
                        w.paint_path(path, rgba(if r == 66. { 0xffffff4d } else { 0xffffff24 }))
                    }
                }
                for i in 0..12 {
                    let a = i as f32 * PI / 6.;
                    let mut tick = PathBuilder::stroke(unit);
                    tick.move_to(polar(91., a));
                    tick.line_to(polar(95., a));
                    if let Ok(path) = tick.build() {
                        w.paint_path(path, rgba(0xffffff66))
                    }
                }
                let colors: &[u32] = match variant {
                    Variant::Pair => &[0x81bcff, 0xff87a2],
                    Variant::Ice => &[0x81bcff],
                    Variant::Fire => &[0xff87a2, 0xff87a2],
                };
                for (i, color) in colors.iter().enumerate() {
                    let a = phase - FRAC_PI_4 + i as f32 * PI;
                    let pt = polar(49., a);
                    let base = rgb(*color);
                    for j in 1..=18 {
                        let j = j as f32;
                        dot(
                            w,
                            polar(49., a - j * 0.045),
                            1.6 * (1. - j / 22.),
                            Rgba {
                                a: 0.5 * (1. - j / 20.),
                                ..base
                            },
                        )
                    }
                    for j in (1..=22).rev() {
                        dot(w, pt, 34.4 * j as f32 / 22., Rgba { a: 0.018, ..base })
                    }
                    for j in (1..=16).rev() {
                        let f = j as f32 / 16.;
                        dot(
                            w,
                            pt - point(unit * (1. - f) * 2.6, unit * (1. - f) * 3.4),
                            8.6 * f,
                            base.blend(Rgba {
                                r: 1.,
                                g: 1.,
                                b: 1.,
                                a: 1. - f,
                            }),
                        )
                    }
                }
            },
        )
        .size_full()
    }
}
