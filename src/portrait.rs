//! A tiny live dressing mirror. The paper doll is actually a voxel mariner:
//! an orthographic local renderer resolves all six faces and the depth of
//! bangs, buttons, gloves and pockets at the same scale as the inventory.
//! The gaze and body have different travel, and the hands project to screen
//! anchors for the two real item stacks.
use super::*;
use crate::wardrobe::LEFT;
use glam::{Mat3, Vec3, vec3};
const W: usize = 54;
const H: usize = 78;
const S: usize = 2;
const WIDTH: usize = W * S;
const HEIGHT: usize = H * S;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Pose {
    turn: i8,
    nod: i8,
    breath: i8,
    blink: bool,
    gear: u8,
    holding: [bool; 2],
}
impl Pose {
    fn new(g: &Game, delta: egui::Vec2) -> Self {
        Self {
            turn: ((delta.x * 0.18).atan() * 21.) as i8,
            nod: ((delta.y * 0.085).atan() * 17.) as i8,
            breath: (4. * (g.kit_age * 2.46).sin()).round() as i8,
            blink: ((g.kit_age + 1.23) % 3.78) < 0.147,
            gear: g.pack.gear[..LEFT]
                .iter()
                .enumerate()
                .fold(0, |mask, (i, s)| mask | (u8::from(!s.empty()) << i)),
            holding: [!g.pack.active().empty(), !g.pack.gear[LEFT].empty()],
        }
    }
}
pub(super) struct Portrait {
    key: Pose,
    tex: egui::TextureHandle,
    anchors: [egui::Vec2; 2],
}
#[derive(Clone, Copy)]
pub(super) struct Print {
    pub texture: egui::TextureId,
    pub anchors: [egui::Vec2; 2],
}
pub(super) fn prepare(
    ctx: &egui::Context,
    cache: &mut Option<Portrait>,
    g: &Game,
    delta: egui::Vec2,
) -> Print {
    let key = Pose::new(g, delta);
    if cache.as_ref().is_none_or(|p| p.key != key) {
        let (image, anchors) = portrait(key);
        if let Some(p) = cache {
            p.key = key;
            p.anchors = anchors;
            p.tex.set(image, egui::TextureOptions::NEAREST);
        } else {
            *cache = Some(Portrait {
                key,
                tex: ctx.load_texture("Harbour mirror", image, egui::TextureOptions::NEAREST),
                anchors,
            });
        }
    }
    let p = cache.as_ref().unwrap();
    Print {
        texture: p.tex.id(),
        anchors: p.anchors,
    }
}
#[derive(Clone, Copy)]
struct Bone {
    origin: Vec3,
    q: Mat3,
}
impl Bone {
    fn at(self, p: Vec3) -> Vec3 {
        self.origin + self.q * p
    }
    fn child(self, p: Vec3, q: Mat3) -> Self {
        Self {
            origin: self.at(p),
            q: self.q * q,
        }
    }
}
struct Blockprint {
    image: Vec<C>,
    depths: Vec<f32>,
}
impl Blockprint {
    fn new() -> Self {
        let mut image = vec![C::TRANSPARENT; WIDTH * HEIGHT];
        // Muted evening water. The horizon stays behind the waist.
        for (i, c) in image.iter_mut().enumerate() {
            let x = (i % WIDTH / S) as i32;
            let y = (i / WIDTH / S) as i32;
            let edge = x.min(W as i32 - x - 1);
            let d = if edge < 2 || y < 2 {
                10
            } else if edge < 6 {
                4
            } else {
                0
            };
            let t = if y < 50 { y / 3 } else { (78 - y) / 4 };
            let wave = y > 50 && (x * 7 + y * 41).rem_euclid(81) < 16 && y % 3 == 0;
            *c = if (x - 27) * (x - 27) + 7 * (y - 72) * (y - 72) < 280 {
                rgb(0x0d1822)
            } else if wave {
                rgb(0x32606a)
            } else if [
                (7, 25),
                (8, 25),
                (45, 39),
                (40, 15),
                (12, 44),
                (44, 9),
                (43, 10),
                (44, 11),
                (45, 10),
            ]
            .contains(&(x, y))
            {
                rgb(0x578088)
            } else {
                C::from_rgb(
                    (27 + t - d) as u8,
                    (40 + t * 2 - d) as u8,
                    (55 + t * 2 - d) as u8,
                )
            }
        }
        Self {
            image,
            depths: vec![-500.; WIDTH * HEIGHT],
        }
    }
    fn block(&mut self, b: Bone, local: [f32; 3], dims: [f32; 3], colour: u32) {
        let center = b.at(Vec3::from_array(local)) * S as f32;
        let size = Vec3::from_array(dims) * (S as f32 * 0.5);
        let edge = [
            b.q.x_axis * size.x,
            b.q.y_axis * size.y,
            b.q.z_axis * size.z,
        ];
        let bounds = edge[0].abs() + edge[1].abs() + edge[2].abs();
        let lower = center - bounds;
        let upper = center + bounds;
        for i in 0..3 {
            let u = edge[(i + 1) % 3];
            let v = edge[(i + 2) % 3];
            let det = u.x * v.y - u.y * v.x;
            if det.abs() < 0.00001 {
                continue;
            }
            let o = center + edge[i] * edge[i].z.signum();
            let n = b.q.col(i) * edge[i].z.signum();
            let f = 0.76 + 0.24 * n.dot(vec3(-0.4, -0.69, 0.65)) + 0.055 * n.z;
            let mix = |j| (((colour >> j) & 255u32) as f32 * f) as u8;
            let shade = C::from_rgb(mix(16), mix(8), mix(0));
            for y in (lower.y.max(0.) as usize)..(upper.y.ceil() as usize).min(HEIGHT) {
                let py = y as f32 + 0.5 - o.y;
                for x in (lower.x.max(0.) as usize)..(upper.x.ceil() as usize).min(WIDTH) {
                    let pick = y * WIDTH + x;
                    let px = x as f32 + 0.5 - o.x;
                    let a = (px * v.y - py * v.x) / det;
                    let b = (py * u.x - px * u.y) / det;
                    if a.abs() <= 1.0001 && b.abs() <= 1.0001 {
                        let z = o.z + u.z * a + v.z * b;
                        if z > self.depths[pick] {
                            self.depths[pick] = z;
                            self.image[pick] = shade;
                        }
                    }
                }
            }
        }
    }
}
fn portrait(p: Pose) -> (egui::ColorImage, [egui::Vec2; 2]) {
    let mut image = Blockprint::new();
    let turn = p.turn as f32 * 0.022;
    let nod = p.nod as f32 * 0.0168;
    let drift = p.breath as f32 * 0.105;
    let geared = |i: usize| p.gear & (1u8 << i) != 0;
    let sleeves = if geared(1) { 0xf7a337 } else { 0x2d686c };
    let trim = if geared(1) { 0xffda78 } else { 0x7bc7af };
    let base = Bone {
        origin: vec3(27., 41., 0.),
        q: Mat3::from_rotation_x(0.074) * Mat3::from_rotation_y(0.15 + turn * 0.52),
    };
    let body = base.child(vec3(0., drift, 0.), Mat3::IDENTITY);
    let mut anchors = [v(0., 0.); 2];
    let mut part = |bone, at, dims, c| image.block(bone, at, dims, c);
    // Warm canvas jacket, contrasting storm bib and brass hardware.
    part(body, [0., -2., 0.], [15., 21., 9.2], sleeves);
    part(body, [0., -2., 4.7], [1., 20., 0.5], 0x173e46);
    part(body, [0., 5.8, 0.], [15.6, 3., 10.0], 0x6d3e2f);
    part(body, [0., 5.8, 5.1], [4., 2.8, 0.6], 0xf7b64c);
    part(body, [0., 5.8, 5.5], [1.8, 1.3, 0.4], 0x286069);
    part(body, [0., -12., 0.], [16., 3., 11.], 0x963c32);
    part(body, [0., -11., 0.3], [15.6, 2., 11.4], 0xf96737);
    part(body, [2., -7.5, 5.5], [3.1, 7., 1.4], 0xc84e39);
    part(body, [2., -5., 5.6], [3.1, 1., 1.4], 0xffbb60);
    for y in [-7.3, -4.2, -1.1, 2.] {
        part(body, [-0.5, y, 5.2], [1.4, 1.4, 0.5], 0xffcb64);
    }
    part(body, [-4.3, -5., 4.7], [3.5, 3.8, 0.8], 0x285154);
    part(body, [-4.3, -5.7, 5.3], [2.5, 1.2, 0.5], 0xffdf8b);
    part(body, [5., 3., 4.9], [4.3, 4., 1.2], 0x94603b);
    part(body, [5., 2., 5.7], [4.3, 0.8, 0.4], 0xe8a958);
    for (i, side) in [-1., 1.].into_iter().enumerate() {
        let leg = base.child(
            vec3(side * 3.6, 8., side * 0.8),
            Mat3::from_rotation_z(-0.055 * side),
        );
        part(
            leg,
            [0., 9., 0.],
            [6.9, 19., 7.6],
            if geared(2) { 0x3d8781 } else { 0x374864 },
        );
        part(
            leg,
            [side * 2., 7., 3.9],
            [2., 8., 0.5],
            if geared(2) { 0x75b6a1 } else { 0x485779 },
        );
        if geared(2) {
            part(leg, [0., 10., 0.], [7.2, 1.8, 7.9], 0xcfad60);
            part(leg, [0., 12., 4.], [5., 4., 1.], 0x234d56);
        }
        let shoe = if geared(3) { 0x9c5434 } else { 0x4b3336 };
        part(leg, [0., 18., 0.], [7.3, 8., 7.8], shoe);
        part(leg, [0., 20., 1.6], [7.4, 4., 11.1], shoe);
        part(leg, [0., 22.5, 1.5], [7.7, 1.4, 11.4], 0x221f2e);
        part(
            leg,
            [0., 15., 0.],
            [7.6, 1.5, 8.2],
            if geared(3) { 0xf5a647 } else { 0x7e543c },
        );
        if geared(3) {
            part(leg, [0., 19., 5.3], [6.8, 1.3, 3.8], 0xfaba56)
        }
        let lift = if p.holding[i] { 0.68 } else { 0.13 };
        let arm = body.child(
            vec3(side * 10.6, -10., 0.),
            Mat3::from_rotation_z(-side * (0.059 + drift * 0.04))
                * Mat3::from_rotation_x(lift + side * 0.065 + drift * 0.08),
        );
        part(arm, [0., 7., 0.], [6.6, 18., 8.5], sleeves);
        part(arm, [0., 2.0, 0.], [6.9, 1.3, 8.8], trim);
        part(arm, [0., 14.8, 0.], [7.1, 3.5, 9.1], 0x743c26);
        part(arm, [0., 13.4, 0.], [7.3, 1., 9.2], 0xffc867);
        part(arm, [0., 15., 4.7], [3., 1.8, 0.6], 0xf5b451);
        part(arm, [0., 18., 0.5], [6., 5., 7.8], 0xc87847);
        part(arm, [0., 18., 3.8], [5.4, 3.4, 2.1], 0xf0ad6c);
        part(arm, [-2.8 * side, 17.1, 3.6], [2., 3.6, 2.7], 0xffc37b);
        let at = arm.at(vec3(side * 2., 14., 7.5));
        anchors[i] = v(at.x, at.y);
    }
    let face = body.child(
        vec3(0., -22., 0.),
        Mat3::from_rotation_y(turn * 0.72) * Mat3::from_rotation_x(-nod),
    );
    part(face, [0., 0., 0.], [18.6, 18., 17.8], 0xe69d61);
    part(face, [0., 0.6, 8.75], [17.7, 15.2, 0.65], 0xf6b578);
    part(face, [0., -6., 0.], [19.9, 7.5, 19.5], 0x4e2f31);
    part(face, [0., 0., -8.3], [19.7, 15., 3.6], 0x482733);
    part(face, [0., 5., 9.2], [3.8, 1.05, 0.4], 0x8e4732);
    part(face, [0., 2.8, 9.4], [2.4, 2., 1.1], 0xe69962);
    for side in [-1., 1.] {
        part(face, [side * 9.4, 0., 0.], [1.1, 11.3, 16.9], 0x613633);
        part(face, [side * 9.9, 2., 1.4], [2., 4.2, 4.], 0xed9b62);
        part(face, [side * 10.5, 3.4, 2.8], [1.4, 2., 1.], 0xffce68);
        part(face, [side * 7.9, -1.8, 9.0], [3.1, 6.1, 1.4], 0x673b33);
        part(face, [side * 4.3, -0.93, 9.12], [4.2, 0.83, 0.33], 0x7c4031);
        let x = side * 4.4;
        if p.blink {
            part(face, [x, 1.7, 9.1], [3.8, 1., 0.6], 0x513237);
        } else {
            part(face, [x, 1.5, 9.2], [4., 3., 0.4], 0xffefd7);
            part(face, [x + turn * 1.16, 1.5, 9.46], [2., 3., 0.4], 0x192939);
            part(face, [x + turn * 1.16, 2.55, 9.7], [2., 1., 0.4], 0x276270);
            part(face, [x + turn - 0.58, 0.6, 9.8], [1., 1., 0.3], 0xffebce);
        }
        part(face, [side * 6.4, 3.7, 9.1], [2.4, 1., 0.5], 0xdf8158);
    }
    for (x, y, w, c) in [
        (-6., -3.1, 4., 0x4b2c2d),
        (-3., -4.1, 2., 0x714137),
        (0., -3.6, 4., 0x603333),
        (3., -3.1, 2., 0x673933),
        (5., -2.7, 3.1, 0x513036),
    ] {
        part(face, [x, y, 9.4], [w, 2.3, 1.6], c)
    }
    if geared(0) {
        part(face, [0., -8.4, 0.], [21., 6.8, 19.8], 0xf3a035);
        part(face, [0., -11.4, 0.], [18., 1.2, 18.3], 0xffcd6a);
        part(face, [0., -6., 0.], [21.4, 2.1, 20.2], 0x256169);
        part(face, [0., -4.55, 1.], [24., 1.8, 22.5], 0xffbf47);
        part(face, [0., -6.5, 10.3], [3.1, 3.1, 1.], 0xffdc87);
        part(face, [0., -6.5, 10.9], [1.4, 1.4, 0.6], 0x307865);
    } else {
        part(face, [-3., -9., 1.], [12., 3., 14.], 0x60342c);
        part(face, [-2., -7., 9.6], [3., 2., 0.8], 0x875037);
        part(face, [5., -8., 9.4], [5., 1.2, 0.9], 0x794135);
    }
    (egui::ColorImage::new([WIDTH, HEIGHT], image.image), anchors)
}
