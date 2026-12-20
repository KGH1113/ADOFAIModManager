use amm_domain::onboarding::hand::*;
fn dist(a: Vector, b: Vector) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}
fn closest(s: &Skin, j: usize) -> usize {
    let d = |i: usize| dist(s.positions[i], s.joints[j]);
    (0..s.positions.len())
        .min_by(|&a, &b| d(a).total_cmp(&d(b)))
        .unwrap()
}
fn press(i: usize, p: f64) -> [f64; 5] {
    let mut a = [0.; 5];
    a[i] = p;
    a
}
#[test]
fn highlights_the_outer_palm_edge_without_colouring_fingertips_or_moving_the_hand() {
    let s = deform(&[]);
    let h = [0., 0., 0., 0., 0., 1.];
    let c = colours(&h, ACCENT);
    assert_eq!(pose(&[], &h, ACCENT).skin, s);
    for j in [0, 5, 10, 15, 20, 24] {
        assert_eq!(c[closest(&s, j)], BASE)
    }
    let tinted: Vec<_> = c.iter().filter(|v| dist(**v, BASE) > 0.01).collect();
    assert!(!tinted.is_empty());
    assert!(tinted.iter().all(|v| v[1] > v[0] && v[2] < BASE[2]));
}
#[test]
fn tints_only_the_hovered_finger_while_preserving_the_wrist_and_the_hand_pose() {
    let s = deform(&[]);
    for i in 0..5 {
        let h = press(i, 1.);
        let c = colours(&h, ACCENT);
        assert_eq!(c.len(), s.positions.len());
        for j in 0..5 {
            let v = c[closest(&s, j * 5)];
            if i == j {
                assert!(v[1] > v[0] && v[2] < BASE[2])
            } else {
                assert_eq!(v, BASE)
            }
        }
        assert_eq!(c[closest(&s, 24)], BASE);
        assert_eq!(pose(&[], &h, ACCENT).skin, s);
    }
}
#[test]
fn anchors_the_palm_and_wrist_while_the_first_finger_joint_participates_in_a_press() {
    let r = &*RESTING_JOINTS;
    for f in 0..5 {
        for p in [0., 0.25, 0.5, 0.75, 1.] {
            let j = deform(&press(f, p)).joints;
            for n in [24, 5 * f + 4, 5 * f + 3] {
                assert_eq!(j[n], r[n])
            }
            let k = 5 * f + 2;
            if p > 0. {
                assert!(j[k][2] > r[k][2])
            }
        }
    }
}
#[test]
fn preserves_each_phalanx_length_and_the_other_fingers_while_bending() {
    let r = &*RESTING_JOINTS;
    for f in 0..5 {
        let j = deform(&press(f, 1.)).joints;
        let tip = 5 * f;
        let end = (tip + 4).min(23);
        for n in tip..end {
            assert!((dist(j[n], j[n + 1]) - dist(r[n], r[n + 1])).abs() < 1e-8);
        }
        for i in [1, 2] {
            assert!(j[tip][i] > r[tip][i])
        }
        for n in 0..25 {
            if !(tip..=end).contains(&n) {
                assert_eq!(j[n], r[n]);
            }
        }
    }
}
#[test]
fn keeps_the_complete_skin_finite_with_unit_normals_during_overlapping_press_and_release() {
    for p in [
        [0.; 5],
        press(0, 1.),
        [0.7, 0.3, 0., 0., 0.],
        [0., 0., 1., 0., 1.],
        [1.; 5],
    ] {
        let s = deform(&p);
        assert!(s.positions.iter().flatten().all(|v| v.is_finite()));
        assert!(
            s.normals
                .iter()
                .all(|n| (dist(*n, [0.; 3]) - 1.).abs() < 1e-8)
        )
    }
}
#[test]
fn clamps_animation_overshoot_and_produces_ordered_visible_surfaces() {
    assert_eq!(deform(&[-0.2]), deform(&[]));
    assert_eq!(deform(&press(3, 1.2)), deform(&press(3, 1.)));
    let f = pose(&press(3, 1.), &[], ACCENT).faces;
    assert!(!f.is_empty() && f.is_sorted_by(|a, b| a.depth <= b.depth));
    assert!(f.iter().all(|face| {
        face.points
            .iter()
            .all(|p| p.x.is_finite() && p.y.is_finite())
    }));
}
#[test]
fn keeps_perspective_subtle_around_the_hand_and_centres_the_camera_target() {
    let c = project(VIEW.target);
    assert_eq!((c.x, c.y), (VIEW.width / 2., VIEW.height / 2.));
    let offset = |d: f64| {
        project(std::array::from_fn(|i| {
            VIEW.target[i] + VIEW.horizontal[i] * 30. + VIEW.camera[i] * d
        }))
    };
    let a = offset(50.);
    let b = offset(-50.);
    let ratio = (a.x - c.x) / (b.x - c.x);
    assert!(ratio > 1. && ratio < 1.12 && a.camera_distance < b.camera_distance);
}
#[test]
fn projects_relaxed_and_pressed_skin_inside_the_camera_clipping_planes() {
    for v in [0., 0.5, 1.] {
        for p in deform(&[v; 5]).positions {
            let q = project(p);
            assert!(
                q.x.is_finite()
                    && q.y.is_finite()
                    && q.camera_distance > VIEW.near
                    && q.camera_distance < VIEW.far
            )
        }
    }
}

#[test]
fn raster_mirrors_exactly_and_covers_the_hand_without_touching_the_frame() {
    let (w, h) = (125, 140);
    let left = raster(&press(2, 0.6), &[], ACCENT, w, h, false);
    let right = raster(&press(2, 0.6), &[], ACCENT, w, h, true);
    assert_eq!(left.len(), w * h * 4);
    let px = |img: &[u8], x: usize, y: usize| img[(y * w + x) * 4..][..4].to_vec();
    for y in 0..h {
        for x in 0..w {
            assert_eq!(px(&left, x, y), px(&right, w - 1 - x, y));
        }
    }
    let opaque = left
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .count();
    let partial = left
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 0 && p[3] < 255)
        .count();
    assert!(opaque > w * h / 5, "hand covers the view: {opaque}");
    assert!(partial > 0, "edges are antialiased");
    // The palm is lit like the 0.3.2 shader: bright, never darker than 65%.
    let lit: Vec<_> = left
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .collect();
    assert!(lit.iter().all(|p| p[0] as f64 >= 248. * 0.65 - 1.));
}

#[test]
fn raster_hover_tints_without_moving_the_silhouette() {
    let (w, h) = (100, 112);
    let idle = raster(&[], &[], ACCENT, w, h, false);
    let glow = raster(&[], &[0., 0., 1.], ACCENT, w, h, false);
    let alpha = |img: &[u8]| {
        img.as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect::<Vec<_>>()
    };
    assert_eq!(alpha(&idle), alpha(&glow));
    assert_ne!(idle, glow);
}

#[test]
#[ignore = "timing"]
fn raster_is_fast_enough_for_animation() {
    let t = std::time::Instant::now();
    for i in 0..20 {
        raster(&press(1, i as f64 / 20.), &[], ACCENT, 350, 392, false);
    }
    eprintln!("raster 350x392: {:?} per frame", t.elapsed() / 20);
}
