//! 손가락 관절 변형, 스키닝, 원근 투영. 정점과 카메라 기준은 처음 한 번만 계산한다.
use serde::Deserialize;
use std::{array::from_fn, sync::LazyLock};
pub type Vector = [f64; 3];
type Quaternion = [f64; 4];
type Joints = [Vector; 25];
pub const BASE: Vector = [248., 248., 250.];
pub const ACCENT: Vector = [124., 207., 0.];
pub const HIGHLIGHT_STRENGTH: f64 = 0.6;
const ID: Quaternion = [0., 0., 0., 1.];

fn add(a: Vector, b: Vector) -> Vector {
    from_fn(|i| a[i] + b[i])
}
fn sub(a: Vector, b: Vector) -> Vector {
    from_fn(|i| a[i] - b[i])
}
fn scale(a: Vector, s: f64) -> Vector {
    a.map(|v| v * s)
}
fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: Vector) -> Vector {
    scale(v, 1. / dot(v, v).sqrt())
}
fn mix(a: Vector, b: Vector, t: f64) -> Vector {
    add(scale(a, 1. - t), scale(b, t))
}
fn rotate([x, y, z, w]: Quaternion, [vx, vy, vz]: Vector) -> Vector {
    let tx = 2. * (y * vz - z * vy);
    let ty = 2. * (z * vx - x * vz);
    let tz = 2. * (x * vy - y * vx);
    [
        vx + w * tx + y * tz - z * ty,
        vy + w * ty + z * tx - x * tz,
        vz + w * tz + x * ty - y * tx,
    ]
}
fn mul([x, y, z, w]: Quaternion, [a, b, c, d]: Quaternion) -> Quaternion {
    [
        w * a + x * d + y * c - z * b,
        w * b - x * c + y * d + z * a,
        w * c + x * b - y * a + z * d,
        w * d - x * a - y * b - z * c,
    ]
}
fn turn(axis: Vector, deg: f64) -> Quaternion {
    let (s, c) = (deg.to_radians() / 2.).sin_cos();
    let [x, y, z] = scale(axis, s);
    [x, y, z, c]
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn progress(values: &[f64], n: usize) -> f64 {
    values.get(n).copied().unwrap_or_default().clamp(0., 1.)
}
fn axis([x, y, _]: Vector) -> Vector {
    unit([y, -x, 0.])
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Geometry {
    joint_positions: Joints,
    positions: Vec<f64>,
    position_scale: f64,
    normals: Vec<f64>,
    indices: Vec<usize>,
    skin_weights: Vec<f64>,
    skin_joints: Vec<usize>,
}
struct Vertex {
    position: Vector,
    normal: Vector,
    frame: Vector,
    influences: [(usize, f64); 4],
    weights: [f64; 6],
}
struct Rig {
    bind: Joints,
    vertices: Vec<Vertex>,
    indices: Vec<usize>,
}
static RIG: LazyLock<Rig> = LazyLock::new(|| {
    let g: Geometry = serde_json::from_str(include_str!("../../data/hand/hand-geometry.json"))
        .expect("hand geometry");
    let wrist = g.joint_positions[24];
    let canonical = |v| {
        let [x, y, z] = scale(sub(v, wrist), 1300.);
        [112. - z, 245. + y, x]
    };
    let mut bind = g.joint_positions.map(canonical);
    let root = bind[23];
    let rotation = turn(axis(sub(bind[20], root)), -24.);
    let rest = |v| add(root, rotate(rotation, sub(v, root)));
    for j in &mut bind[20..24] {
        *j = rest(*j)
    }
    let mut vertices = Vec::new();
    for (i, p) in g.positions.as_chunks::<3>().0.iter().enumerate() {
        let position = canonical(from_fn(|n| p[n] / g.position_scale));
        let n = &g.normals[i * 3..];
        let normal = unit([-n[2], n[1], n[0]]);
        let influences = from_fn(|n| (g.skin_joints[4 * i + n], g.skin_weights[4 * i + n]));
        let mut weights = [0.; 6];
        let mut thumb = 0.;
        let mut total = 0.;
        for (j, w) in influences {
            if (20..24).contains(&j) {
                thumb += w
            }
            if j < 23 && j % 5 < 4 {
                weights[j / 5] += w
            }
            total += w;
        }
        thumb /= total;
        let frame = mix(position, rest(position), thumb);
        let mut normal = mix(normal, rotate(rotation, normal), thumb);
        // 잘린 손목이 보이지 않도록 프레임 바깥으로 연장한다.
        let extension = (frame[1] - 230.).max(0.) * 5.;
        let mut position = frame;
        position[1] += extension;
        if extension > 0. {
            normal[1] /= 6.
        }
        vertices.push(Vertex {
            position,
            normal: unit(normal),
            frame,
            influences,
            weights: weights.map(|w| w / total),
        });
    }
    let start = bind[3][1] + 8.;
    let end = bind[24][1];
    for i in 0..vertices.len() {
        let [x, y, _] = vertices[i].frame;
        if y > start && y < end {
            let outer = vertices
                .iter()
                .filter(|v| (v.frame[1] - y).abs() < 6.)
                .map(|v| v.frame[0])
                .fold(f64::INFINITY, f64::min);
            vertices[i].weights[5] = smooth(1. - (x - outer) / 20.)
                * smooth((y - start) / 12.)
                * smooth((end - y) / 16.);
        }
    }
    Rig {
        bind,
        vertices,
        indices: g.indices,
    }
});

fn bend(values: &[f64]) -> (Joints, [Quaternion; 25]) {
    let bind = &RIG.bind;
    let mut joints = *bind;
    let mut rotations = [ID; 25];
    let flex = |j: usize| axis(sub(bind[j - 1], bind[j]));
    let mut chain = |start: usize, turns: [Quaternion; 4]| {
        let mut parent = ID;
        for (step, rotation) in turns.into_iter().enumerate() {
            let j = start - step;
            if step > 0 {
                joints[j] = add(joints[j + 1], rotate(parent, sub(bind[j], bind[j + 1])))
            }
            parent = mul(parent, rotation);
            rotations[j] = parent;
        }
    };
    for (f, [a, b, c]) in [
        [17., 18., 9.],
        [15., 17., 8.],
        [13., 16., 8.],
        [12., 16., 8.],
    ]
    .into_iter()
    .enumerate()
    {
        let p = progress(values, f);
        let j = f * 5 + 3;
        chain(
            j,
            [a + 12. * p, b + 7. * p, c + 3. * p, 0.].map(|deg| turn(flex(j), deg)),
        );
    }
    let p = progress(values, 4);
    let opposition = mul(
        turn(unit(sub(bind[22], bind[23])), 6. * p),
        turn([0., 0., 1.], -12. - 6. * p),
    );
    chain(
        23,
        [
            mul(opposition, turn(flex(23), 8. + 18. * p)),
            turn(flex(22), 6. + 6. * p),
            turn(flex(21), 4. + 5. * p),
            ID,
        ],
    );
    (joints, rotations)
}

#[derive(Debug, PartialEq)]
pub struct Skin {
    pub joints: Joints,
    pub positions: Vec<Vector>,
    pub normals: Vec<Vector>,
}
fn skin(values: &[f64], framing: bool) -> Skin {
    let (joints, rotations) = bend(values);
    let mut positions = Vec::with_capacity(RIG.vertices.len());
    let mut normals = Vec::with_capacity(positions.capacity());
    for vertex in &RIG.vertices {
        let src = if framing {
            vertex.frame
        } else {
            vertex.position
        };
        let mut p = [0.; 3];
        let mut n = [0.; 3];
        let mut total = 0.;
        for (j, w) in vertex.influences {
            if w == 0. {
                continue;
            }
            let moved = add(joints[j], rotate(rotations[j], sub(src, RIG.bind[j])));
            p = add(p, scale(moved, w));
            n = add(n, scale(rotate(rotations[j], vertex.normal), w));
            total += w;
        }
        positions.push(scale(p, 1. / total));
        normals.push(unit(n));
    }
    Skin {
        joints,
        positions,
        normals,
    }
}
pub static RESTING_JOINTS: LazyLock<Joints> = LazyLock::new(|| bend(&[]).0);
/// 새끼손가락부터 엄지까지 누른 정도(0~1)를 받는다.
pub fn deform(values: &[f64]) -> Skin {
    skin(values, false)
}
/// 여섯 번째 강조 값은 관절을 움직이지 않는 손날이다.
pub fn colours(highlights: &[f64], accent: Vector) -> Vec<Vector> {
    let offset = sub(accent, BASE);
    RIG.vertices
        .iter()
        .map(|v| {
            let amount = v
                .weights
                .iter()
                .enumerate()
                .map(|(i, w)| w * progress(highlights, i))
                .sum::<f64>()
                .min(1.);
            add(BASE, scale(offset, amount * HIGHLIGHT_STRENGTH))
        })
        .collect()
}
pub struct View {
    pub horizontal: Vector,
    pub vertical: Vector,
    pub camera: Vector,
    pub target: Vector,
    pub distance: f64,
    pub focal_length: f64,
    pub vertical_field_of_view: f64,
    pub near: f64,
    pub far: f64,
    pub lens_scale: [f64; 2],
    pub clip_depth: [f64; 2],
    pub width: f64,
    pub height: f64,
}
pub static VIEW: LazyLock<View> = LazyLock::new(|| {
    let (a, b) = (-30_f64).to_radians().sin_cos();
    let (s, c) = 23_f64.to_radians().sin_cos();
    let horizontal = [b, a, 0.];
    let vertical = [-a * c, b * c, s];
    let camera = [-a * s, b * s, -c];
    let frame = skin(&[], true);
    let mut target = [0.; 3];
    for axis in [horizontal, vertical, camera] {
        let projection = frame.positions.iter().map(|p| dot(*p, axis));
        let min = projection.clone().fold(f64::INFINITY, f64::min);
        let max = projection.fold(f64::NEG_INFINITY, f64::max);
        target = add(target, scale(axis, (min + max) / 2.));
    }
    let vertical_field_of_view = 1_f64.to_radians();
    let focal_length = 140. / (vertical_field_of_view / 2.).tan();
    let distance = frame
        .positions
        .iter()
        .map(|p| {
            let d = sub(*p, target);
            dot(d, camera)
                + (focal_length * dot(d, horizontal).abs() / 109.)
                    .max(focal_length * dot(d, vertical).abs() / 124.)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let near = distance / 4.;
    let far = distance * 4.;
    View {
        horizontal,
        vertical,
        camera,
        target,
        distance,
        focal_length,
        vertical_field_of_view,
        near,
        far,
        lens_scale: [focal_length / 125., focal_length / 140.],
        clip_depth: [(far + near) / (far - near), -2. * far * near / (far - near)],
        width: 250.,
        height: 280.,
    }
});
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
    pub camera_distance: f64,
}
pub fn project(p: Vector) -> Point {
    let d = sub(p, VIEW.target);
    let depth = dot(d, VIEW.camera);
    let camera_distance = VIEW.distance - depth;
    let m = VIEW.focal_length / camera_distance;
    Point {
        x: 125. + dot(d, VIEW.horizontal) * m,
        y: 140. + dot(d, VIEW.vertical) * m,
        depth,
        camera_distance,
    }
}
#[derive(Debug)]
pub struct Face {
    pub id: usize,
    pub points: [Point; 3],
    pub fill: [u8; 3],
    pub depth: f64,
}
pub struct Pose {
    pub skin: Skin,
    pub faces: Vec<Face>,
}
/// 카메라 쪽을 향한 면만 먼 순서부터 반환한다. fill은 sRGB이다.
pub fn pose(values: &[f64], highlights: &[f64], accent: Vector) -> Pose {
    let skin = deform(values);
    let colours = colours(highlights, accent);
    let light = unit([-0.35, -0.45, -0.82]);
    let eye = add(VIEW.target, scale(VIEW.camera, VIEW.distance));
    let projected: Vec<_> = skin.positions.iter().copied().map(project).collect();
    let mut faces = vec![];
    for (id, tri) in RIG.indices.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, c] = [tri[0], tri[1], tri[2]];
        let sum = |vs: &[Vector]| add(add(vs[a], vs[b]), vs[c]);
        let normal = unit(sum(&skin.normals));
        let centre = scale(sum(&skin.positions), 1. / 3.);
        if dot(normal, sub(eye, centre)) <= 0. {
            continue;
        }
        let shade = 0.78 + 0.22 * smooth((dot(normal, light) + 0.1) / 0.6);
        let fill = scale(sum(&colours), 1. / 3.).map(|v| (v * shade).round() as u8);
        let depth = tri
            .iter()
            .map(|&i| dot(skin.positions[i], VIEW.camera))
            .sum::<f64>()
            / 3.;
        faces.push(Face {
            id,
            points: [projected[a], projected[b], projected[c]],
            fill,
            depth,
        });
    }
    faces.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    Pose { skin, faces }
}

/// Samples per pixel along each axis, like the 4x MSAA of the WebGL canvas.
pub const SUPERSAMPLE: usize = 2;
/// Renders the posed hand into `width` x `height` RGBA pixels with straight
/// alpha. It ports the 0.3.2 WebGL shader: perspective-correct normals and
/// colours per sample, a depth test and the same light.
pub fn raster(
    values: &[f64],
    highlights: &[f64],
    accent: Vector,
    width: usize,
    height: usize,
    mirror: bool,
) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    if width == 0 || height == 0 {
        return out;
    }
    let skin = deform(values);
    let colours = colours(highlights, accent);
    let light = unit([-0.35, -0.45, -0.82]);
    let (sw, sh) = (width * SUPERSAMPLE, height * SUPERSAMPLE);
    let (kx, ky) = (sw as f64 / VIEW.width, sh as f64 / VIEW.height);
    let points: Vec<_> = skin
        .positions
        .iter()
        .map(|&p| {
            let q = project(p);
            let x = if mirror { VIEW.width - q.x } else { q.x };
            [x * kx, q.y * ky, q.camera_distance]
        })
        .collect();
    let mut depth = vec![f64::INFINITY; sw * sh];
    let mut colour = vec![[0f32; 3]; sw * sh];
    for tri in RIG.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| points[i]);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-12 {
            continue;
        }
        let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.) as usize;
        let max_x = (a[0].max(b[0]).max(c[0]).ceil() as usize).min(sw);
        let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.) as usize;
        let max_y = (a[1].max(b[1]).max(c[1]).ceil() as usize).min(sh);
        let inv = [1. / a[2], 1. / b[2], 1. / c[2]];
        let [na, nb, nc] = tri.map(|i| skin.normals[i]);
        let [ca, cb, cc] = tri.map(|i| colours[i]);
        for y in min_y..max_y {
            let py = y as f64 + 0.5;
            for x in min_x..max_x {
                let px = x as f64 + 0.5;
                let edge = |p: [f64; 3], q: [f64; 3]| {
                    ((q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0])) / area
                };
                let (w0, w1, w2) = (edge(b, c), edge(c, a), edge(a, b));
                if w0 < 0. || w1 < 0. || w2 < 0. {
                    continue;
                }
                let (p0, p1, p2) = (w0 * inv[0], w1 * inv[1], w2 * inv[2]);
                let sum = p0 + p1 + p2;
                let distance = 1. / sum;
                let i = y * sw + x;
                if distance >= depth[i] {
                    continue;
                }
                depth[i] = distance;
                let mix = |u: Vector, v: Vector, t: Vector| {
                    add(add(scale(u, p0), scale(v, p1)), scale(t, p2)).map(|e| e / sum)
                };
                let normal = unit(mix(na, nb, nc));
                let shade = 0.65 + 0.35 * smooth((dot(normal, light) + 0.1) / 0.6);
                let rgb = mix(ca, cb, cc);
                colour[i] = rgb.map(|e| (e * shade) as f32);
            }
        }
    }
    let n = (SUPERSAMPLE * SUPERSAMPLE) as f32;
    for y in 0..height {
        for x in 0..width {
            let (mut sum, mut covered) = ([0f32; 3], 0f32);
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let i = (y * SUPERSAMPLE + sy) * sw + x * SUPERSAMPLE + sx;
                    if depth[i].is_finite() {
                        covered += 1.;
                        for (s, c) in sum.iter_mut().zip(colour[i]) {
                            *s += c;
                        }
                    }
                }
            }
            if covered > 0. {
                let o = (y * width + x) * 4;
                for k in 0..3 {
                    out[o + k] = (sum[k] / covered).round().clamp(0., 255.) as u8;
                }
                out[o + 3] = (255. * covered / n).round() as u8;
            }
        }
    }
    out
}
