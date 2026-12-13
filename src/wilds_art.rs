//! Tidewatch field models. Each part belongs to its parent's coordinate
//! system; leg angles follow a physical crossing, not elapsed wall time.
use super::{Air, Game, Geometry, Joint, Quat, Vec3, vec3};
use crate::{terrain::smooth, wilds::Species::*};
use std::f32::consts::{PI, TAU};

#[path = "wilds_material.rs"]
mod material;
use super::{Gait, bend};
use material::{coat, contact};

const INK: u32 = 0x192139;
const BONE: u32 = 0xffefc9;
const BRASS: u32 = 0xf8b340;
const TOMATO: u32 = 0xf45937;
const FOAM: u32 = 0x8cfbd6;
const L: [f32; 2] = [-1., 1.];
fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
fn ry(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
fn rz(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}
fn light(m: &mut Joint<'_>, at: Vec3, size: Vec3, c: u32, level: u8) {
    let save = m.flags;
    m.flags = level;
    m.part(at, size, c);
    m.flags = save;
}
fn eye(m: &mut Joint<'_>, pos: Vec3, d: f32, s: f32, blink: f32, c: u32) {
    let b = (1. - 0.91 * blink).max(0.06);
    m.part(pos, vec3(1., b, 0.82) * s, INK);
    if b > 0.36 {
        light(
            m,
            pos + vec3(0.23 * d, 0.07, -0.27) * s,
            vec3(0.64, b * 0.68, 0.47) * s,
            c,
            6,
        );
        m.part(
            pos + vec3(0.39 * d, 0.18, -0.425) * s,
            Vec3::splat(s * 0.26),
            0xfff9e1,
        );
    }
}
#[derive(Clone, Copy)]
struct Beat {
    t: f32,
    stride: f32,
    grazing: f32,
    gait: Gait,
    near: bool,
    detailed: bool,
    shy: f32,
    blink: f32,
    yaw: f32,
    draw: f32,
    wave: f32,
    sleep: f32,
    focused: bool,
}
impl Beat {
    fn glow(self) -> u32 {
        if self.sleep > 0.05 {
            return FOAM;
        }
        if self.draw > 0.0 {
            return if self.draw > 0.8 { 0xfffabc } else { 0xff5836 };
        }
        if self.wave > 0.0 { 0xffb84f } else { 0xff8e47 }
    }
    fn heat(self) -> f32 {
        0.13 + self.draw * (0.76 + 0.11 * (self.t * 36.).sin())
    }
}
fn spoonbill(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let pinch = smooth(((1.46 * t).cos() - 0.57) * 2.4) * (1. - b.shy);
    let stride = b.gait.sway(2);
    let sweep = 0.052 * (t * 2.7).sin() + 0.12 * b.gait.rock(2);
    let bob = 0.526 + 0.021 * b.gait.rock(2);
    for d in L {
        let travel = b.gait.toe(d > 0., 2, 0.102);
        let hip = vec3(d * 0.070, bob - 0.037, 0.);
        let heel = vec3(d * 0.082, 0.025, -0.013) + travel;
        let knee = bend(hip, heel, Vec3::Z, 0.495);
        m.shaft(hip, knee, 0.046, 0.05, 0x793d47);
        m.shaft(knee, heel, 0.029, 0.035, 0xe98456);
        m.part(knee, Vec3::splat(0.046), 0xbb5443);
        m.part(
            heel + vec3(0., -0.010, -0.038),
            vec3(0.060, 0.030, 0.09),
            0x973b3c,
        );
        if b.near {
            for j in -1..=1 {
                m.paint(
                    heel + vec3(0.031 * j as f32, -0.015, -0.083),
                    vec3(0.025, 0.020, 0.075),
                    ry(-0.31 * j as f32),
                    0xe57d50,
                    Air,
                );
            }
        }
    }
    let mut body = m.child(
        vec3(0.017 * stride, bob, 0.),
        rx(sweep - 0.20 * pinch) * rz(0.057 * stride),
    );
    coat(&mut body, vec3(0.285, 0.237, 0.453), 0xf1dfd0, b.detailed);
    body.part(vec3(0., 0.028, -0.119), vec3(0.251, 0.276, 0.209), BONE);
    body.paint(
        vec3(0., 0.046, 0.255),
        vec3(0.196, 0.102, 0.211),
        rx(-0.18),
        0x364358,
        Air,
    );
    for d in L {
        let mut wing = body.child(
            vec3(d * 0.126, 0.091, -0.108),
            rz(d * (0.15 + b.shy * 0.53)),
        );
        wing.part(
            vec3(d * 0.036, -0.049, 0.14),
            vec3(0.081, 0.147, 0.343),
            0xf49b8b,
        );
        for i in 0..if b.near { 5 } else { 2 } {
            let f = i as f32;
            wing.paint(
                vec3(
                    d * (0.050 + f * 0.008),
                    -0.102 + f * 0.028,
                    0.178 + f * 0.038,
                ),
                vec3(0.077, 0.042, 0.199),
                rx(-0.12 - f * 0.043),
                [0xffcba3, 0xfd927a, 0xe76861, 0x68435c, 0x283548][i],
                Air,
            );
        }
    }
    let mut neck = body.child(vec3(0., 0.053, -0.155), rx(-0.32 - pinch * 0.78));
    neck.part(vec3(0., 0.113, 0.), vec3(0.115, 0.28, 0.119), 0xffcca1);
    let mut throat = neck.child(vec3(0., 0.234, 0.), rx(0.7 - pinch * 0.61));
    throat.part(vec3(0., 0.107, 0.), vec3(0.089, 0.25, 0.091), BONE);
    let mut head = throat.child(vec3(0., 0.234, 0.), ry(b.yaw) * rx(-0.36 - pinch * 0.19));
    coat(&mut head, vec3(0.175, 0.164, 0.211), BONE, b.detailed);
    head.part(
        vec3(0., -0.018, -0.098),
        vec3(0.143, 0.102, 0.084),
        0xf38570,
    );
    head.part(
        vec3(0., -0.013, -0.185),
        vec3(0.078, 0.044, 0.178),
        0x4d4651,
    );
    // Hinged spatulate bill with a bright edge underneath the scoop.
    let snap = smooth(((t * 3.1).cos() - 0.72) * 3.58);
    head.part(
        vec3(0., -0.013, -0.299),
        vec3(0.166, 0.039, 0.107),
        0x253349,
    );
    let mut chin = head.child(vec3(0., -0.035, -0.107), rx(-0.025 - 0.18 * snap));
    chin.part(vec3(0., -0.008, -0.085), vec3(0.064, 0.023, 0.17), 0xb96958);
    chin.part(
        vec3(0., -0.007, -0.194),
        vec3(0.137, 0.021, 0.106),
        0xf0af6b,
    );
    if b.near {
        head.part(vec3(0., 0.086, -0.038), vec3(0.092, 0.023, 0.086), 0xffb393);
    }
    head.part(vec3(0., -0.014, -0.354), vec3(0.103, 0.036, 0.022), BRASS);
    for d in L {
        eye(
            &mut head,
            vec3(d * 0.081, 0.024, -0.061),
            d,
            0.049,
            b.blink,
            BRASS,
        );
        head.paint(
            vec3(d * 0.03, 0.074, 0.104),
            vec3(0.035, 0.028, 0.175),
            rx(-0.27 + 0.1 * sweep),
            0xf5ebca,
            Air,
        );
    }
}
fn flagbuck(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let graze = smooth(((1.04 * t).sin() - 0.12) * 1.14) * (1. - b.shy) * b.grazing;
    let cinnamon = 0xb65a32;
    let back = 0x6a3132;
    let stride = b.gait.sway(2);
    let bob = 0.48 + 0.023 * b.gait.rock(2) + 0.006 * (2.71 * t).sin();
    let roll = 0.039 * stride;
    let pitch = 0.031 * b.gait.rock(2) + 0.087 * graze;
    let torso = vec3(0.014 * stride, bob, 0.);
    let attitude = rx(pitch) * rz(roll);
    for d in L {
        for a in L {
            let toe = b.gait.toe(d * a > 0., 2, 0.114);
            let hip = torso + attitude * vec3(d * 0.103, -0.052, a * 0.178);
            let ankle = vec3(d * 0.114, 0.054, a * 0.187) + toe;
            let knee = bend(hip, ankle, -Vec3::Z * a, 0.416);
            // Hind hocks and front knees fold in opposite directions.
            let pastern = ankle.lerp(knee, 0.21) + vec3(0., 0., 0.018 * a);
            m.shaft(hip, knee, 0.087, 0.101, cinnamon);
            m.shaft(knee, pastern, 0.049, 0.059, 0xe7be86);
            m.shaft(pastern, ankle, 0.052, 0.054, 0x814231);
            m.part(knee, vec3(0.074, 0.065, 0.079), 0x93492b);
            // The dark horn is a short cloven tip, not one long shoe.
            // Roll only a lifted hoof: planted sole and toe stay flush.
            let curl = (-toe.z * 7.9 * (toe.y / 0.114)).clamp(-0.53, 0.44);
            let mut hoof = m.child(ankle, rx(curl));
            hoof.part(
                vec3(0., -0.0345, -0.003),
                vec3(0.062, 0.039, 0.063),
                0x6a392a,
            );
            hoof.part(vec3(0., -0.012, 0.003), vec3(0.051, 0.034, 0.047), 0xbb7144);
            if b.detailed {
                for side in L {
                    hoof.part(
                        vec3(0.016 * side, -0.036, -0.041),
                        vec3(0.026, 0.031, 0.025),
                        0x4c3025,
                    );
                }
                hoof.part(vec3(0., 0.008, 0.), vec3(0.058, 0.021, 0.061), 0xffcf95);
            }
        }
    }
    let mut body = m.child(torso, attitude);
    // Drop shoulder, separate rump and a short dark ridge. The saddle
    // flattens near the withers rather than following one long cuboid.
    body.part(vec3(0., 0.003, -0.19), vec3(0.298, 0.333, 0.23), 0xad5030);
    body.part(vec3(0., 0.011, 0.173), vec3(0.361, 0.316, 0.237), 0xb55a31);
    body.part(vec3(0., 0.163, 0.196), vec3(0.143, 0.031, 0.198), 0x663431);
    coat(&mut body, vec3(0.336, 0.291, 0.554), cinnamon, b.detailed);
    body.part(vec3(0., 0.109, 0.061), vec3(0.292, 0.104, 0.391), back);
    body.part(vec3(0., -0.085, 0.02), vec3(0.339, 0.069, 0.42), BONE);
    body.paint(
        vec3(0., 0.116, 0.321),
        vec3(0.11, 0.078, 0.19),
        rx(-0.78 + 0.24 * (t * 4.).sin()),
        BONE,
        Air,
    );
    for d in L {
        if b.near {
            for j in 0..7 {
                let x = j as f32;
                body.part(
                    vec3(
                        0.181 * d,
                        0.051 + 0.035 * (x * 2.76).sin(),
                        -0.13 + 0.054 * x,
                    ),
                    vec3(0.011, 0.035, 0.03),
                    0xffcf78,
                );
            }
        }
    }
    let mut neck = body.child(
        vec3(0., 0.055, -0.181),
        rx(-0.4 - 1.65 * graze - 0.026 * b.gait.rock(2)),
    );
    neck.part(vec3(0., 0.133, 0.), vec3(0.197, 0.375, 0.204), cinnamon);
    neck.part(vec3(0., 0.11, -0.096), vec3(0.119, 0.284, 0.042), 0xffdda8);
    let mut head = neck.child(
        vec3(0., 0.323, -0.027),
        ry(b.yaw) * rx(0.28 + 0.46 * graze + 0.053 * (t * 3.).sin()),
    );
    coat(&mut head, vec3(0.245, 0.22, 0.258), 0xcc7243, b.detailed);
    head.part(
        vec3(0., -0.044, -0.149),
        vec3(0.186, 0.127, 0.148),
        0xffdda8,
    );
    head.part(vec3(0., -0.027, -0.221), vec3(0.132, 0.072, 0.05), INK);
    head.part(vec3(0., 0.06, -0.128), vec3(0.045, 0.092, 0.013), BONE);
    for d in L {
        eye(
            &mut head,
            vec3(0.118 * d, 0.022, -0.08),
            d,
            0.064,
            b.blink,
            BRASS,
        );
        let mut crest = head.child(vec3(0.068 * d, 0.111, 0.036), rz(-0.34 * d) * rx(0.34));
        crest.part(vec3(0., 0.082, 0.), vec3(0.041, 0.214, 0.04), 0x65443e);
        crest.paint(
            vec3(d * 0.017, 0.181, -0.031),
            vec3(0.032, 0.142, 0.033),
            rx(-0.63),
            0xffc880,
            Air,
        );
        crest.paint(
            vec3(0., 0.162, 0.032),
            vec3(0.037, 0.168, 0.041),
            rx(0.41),
            0xf79c45,
            Air,
        );
        crest.part(vec3(0., 0.242, 0.067), Vec3::splat(0.04), BONE);
        crest.shaft(
            vec3(0., 0.121, 0.),
            vec3(0.080 * d, 0.212, 0.038),
            0.033,
            0.035,
            0x9d6943,
        );
        crest.shaft(
            vec3(0.080 * d, 0.212, 0.038),
            vec3(0.087 * d, 0.263, 0.024),
            0.023,
            0.024,
            BONE,
        );
        head.part(
            vec3(0.060 * d, -0.013, -0.241),
            vec3(0.032, 0.022, 0.021),
            0x624048,
        );
        head.paint(
            vec3(0.119 * d, 0.055, -0.063),
            vec3(0.035, 0.023, 0.09),
            rx(-0.17),
            0x723031,
            Air,
        );
        let mut ear = head.child(
            vec3(0.12 * d, 0.063, 0.061),
            rz(-d
                * (1.02
                    - 0.09 * (t * 4. + d).sin()
                    - 0.29 * b.shy
                    - 0.36 * smooth(((t * 3.1 + d).sin() - 0.91) * 11.))),
        );
        ear.part(vec3(0., 0.068, 0.), vec3(0.079, 0.154, 0.051), back);
        ear.part(vec3(0., 0.062, -0.017), vec3(0.047, 0.115, 0.027), 0xf8966c);
    }
}
fn hermit(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let sway = b.gait.sway(3);
    let chest = vec3(0., 0.212 + 0.028 * b.gait.rock(3), 0.);
    for d in L {
        for j in 0..3 {
            let z = j as f32 - 1.;
            let toe = b.gait.toe((j % 2 == 0) == (d > 0.), 3, 0.068);
            let base = chest + vec3(0.119 * d, -0.024, z * 0.081);
            let spur = chest + vec3(0.275 * d, 0.014 + 0.44 * toe.y, z * 0.141) + toe * 0.25;
            let tip = vec3(0.333 * d, 0.023, z * 0.164) + toe;
            m.shaft(base, spur, 0.053, 0.061, 0xf06e42);
            m.shaft(spur, tip, 0.038, 0.035, 0x8e3753);
            m.part(spur, vec3(0.057, 0.064, 0.058), 0xffbc68);
            m.part(tip, vec3(0.054, 0.046, 0.042), 0x412c45);
        }
    }
    let mut shell = m.child(chest, rz(0.089 * sway) * rx(0.036 * (t * 4.1).sin()));
    coat(&mut shell, vec3(0.373, 0.143, 0.297), 0xcf4a38, b.detailed);
    for d in L {
        if b.near {
            let tip = vec3(0.128 * d, -0.014, -0.325);
            let bend = vec3(0.080 * d, 0.045, -0.22);
            shell.shaft(vec3(0.041 * d, 0.043, -0.125), bend, 0.019, 0.019, 0xbc5454);
            shell.shaft(
                bend,
                tip + Vec3::Y * (0.055 * (t * 6.2 + d).sin()),
                0.013,
                0.013,
                BRASS,
            );
        }
        let mut eye_stalk = shell.child(
            vec3(0.071 * d, 0.034, -0.155),
            rx(-0.24 - 0.55 * b.shy) * rz(d * 0.122),
        );
        eye_stalk.part(vec3(0., 0.073, 0.), vec3(0.039, 0.137, 0.047), 0xff8041);
        eye(&mut eye_stalk, vec3(0., 0.169, 0.), d, 0.075, b.blink, FOAM);
        let snap = 0.5 + 0.5 * (t * 3.1 + d).sin();
        let mut palm = shell.child(
            vec3(d * 0.132, -0.02, -0.111),
            rx(0.18 + 0.33 * snap + 0.42 * b.shy) * ry(-0.19 * d),
        );
        palm.part(
            vec3(d * 0.058, 0., -0.093),
            vec3(0.137, 0.113, 0.137),
            TOMATO,
        );
        palm.part(
            vec3(d * 0.081, 0.018, -0.171),
            vec3(0.06, 0.092, 0.099),
            0xffb074,
        );
        palm.part(
            vec3(d * (0.006 - 0.028 * snap), -0.008, -0.175),
            vec3(0.047, 0.071, 0.087),
            0xf58a6b,
        );
    }
    let mut spiral = shell.child(
        vec3(0., 0.145, 0.073),
        rx(0.064 * (t * 2.).sin()) * ry(0.23) * rz(-0.10 * sway),
    );
    spiral.part(
        vec3(0.111, 0.083, 0.066),
        vec3(0.127, 0.193, 0.148),
        0xc8763c,
    );
    spiral.paint(
        vec3(0.15, 0.157, 0.086),
        vec3(0.076, 0.117, 0.082),
        rz(-0.36),
        0xffdd86,
        Air,
    );
    for i in 0..7 {
        let a = i as f32 * TAU / 7.;
        spiral.paint(
            vec3(0., a.cos() * 0.107, a.sin() * 0.107),
            vec3(0.312, 0.14, 0.144),
            rx(a),
            [
                0xf8ba62, 0x426e83, 0x398986, 0xde8b48, 0x986065, 0x436681, 0x62b394,
            ][i],
            Air,
        );
    }
    for d in L {
        for i in 0..if b.near { 12 } else { 4 } {
            let x = i as f32;
            let a = x * 0.66;
            let u = 0.145 - x * 0.012;
            spiral.paint(
                vec3(d * (0.147 + 0.004 * x), a.cos() * u, a.sin() * u),
                vec3(0.05, 0.055, 0.093 - 0.004 * x),
                rx(a),
                if i < 8 { 0xffe6af } else { 0xf6ac5d },
                Air,
            );
        }
    }
}
fn axolotl(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let wriggle = b.gait.sway(3);
    let at = vec3(0., 0.128 + 0.017 * b.gait.rock(3), 0.);
    let twist = ry(0.162 * wriggle);
    for d in L {
        for a in L {
            let foot = b.gait.toe(d * a > 0., 3, 0.041);
            let hip = at + twist * vec3(0.087 * d, -0.032, 0.105 * a);
            let ankle = vec3(0.211 * d, 0.024, 0.153 * a) + foot;
            let elbow = bend(hip, ankle, vec3(d, 0., -a), 0.202);
            m.shaft(hip, elbow, 0.061, 0.068, 0x617fd0);
            m.shaft(elbow, ankle, 0.048, 0.042, 0x96a6d7);
            m.part(ankle, vec3(0.072, 0.042, 0.064), 0xd3c0e0);
            for j in -1..=1 {
                m.paint(
                    ankle
                        + vec3(
                            d * (0.039 - 0.007 * (j as f32).abs()),
                            -0.014,
                            j as f32 * 0.026,
                        ),
                    vec3(0.052, 0.020, 0.017),
                    ry(-d * j as f32 * 0.39),
                    0xf3cbcf,
                    Air,
                );
            }
        }
    }
    let mut back = m.child(at, twist);
    coat(&mut back, vec3(0.233, 0.179, 0.345), 0x506cb8, b.detailed);
    back.part(vec3(0., -0.056, 0.), vec3(0.215, 0.075, 0.332), 0xb6ccc9);
    // A row of irregular chrome spots follows the flexible spine.
    if b.near {
        for i in -2..=2 {
            let z = i as f32;
            back.part(
                vec3(0., 0.087, 0.061 * z),
                vec3(0.026, 0.036 + 0.011 * (t * 3. + z).sin(), 0.054),
                0x6bbbc7,
            );
            for d in L {
                back.part(
                    vec3(0.117 * d, 0.042 + 0.014 * (z + d).sin(), 0.059 * z),
                    vec3(0.015, 0.031, 0.037),
                    0x95e1cf,
                );
            }
        }
    }
    let mut line = vec3(0., 0., 0.137);
    for j in 0..5 {
        let x = j as f32;
        let rot =
            ry(0.31 * (t * 3. - x * 0.55).sin() + wriggle * (0.6 - x * 0.067) - 0.25 * b.gait.turn)
                * rx(-0.043 * x);
        let seg = rot * vec3(0., 0., 0.057);
        back.paint(
            line + 0.5 * seg,
            vec3(0.156 - x * 0.028, 0.13 - x * 0.023, 0.09),
            rot,
            0x4768a1,
            Air,
        );
        light(
            &mut back,
            line + Vec3::Y * (0.069 - x * 0.01),
            vec3(0.034, 0.047, 0.062),
            FOAM,
            8,
        );
        line += seg;
    }
    let mut head = back.child(
        vec3(0., 0.045, -0.2),
        ry(b.yaw) * rx(0.11 + 0.055 * (PI * t).sin()),
    );
    coat(&mut head, vec3(0.375, 0.222, 0.239), 0x8e91d6, b.detailed);
    head.part(vec3(0., -0.065, -0.048), vec3(0.35, 0.101, 0.189), 0xf8adbd);
    head.part(
        vec3(0., -0.048, -0.144),
        vec3(0.131, 0.015, 0.013),
        0x7d4860,
    );
    for d in L {
        eye(
            &mut head,
            vec3(0.121 * d, 0.021, -0.121),
            d,
            0.064,
            b.blink,
            0xffd57f,
        );
        for j in 0..3 {
            let x = j as f32;
            let mut frond = head.child(
                vec3(0.148 * d, 0.046, 0.002 + x * 0.044),
                rz(-d * (0.49 + x * 0.42 + 0.106 * (t * 4.8 + x).sin())) * rx(x * 0.31),
            );
            frond.part(vec3(0., 0.096, 0.), vec3(0.029, 0.182, 0.035), 0xe75187);
            for k in 0..if b.near { 5 } else { 2 } {
                let s = if k % 2 == 0 { -1. } else { 1. };
                frond.paint(
                    vec3(0.021 * s, 0.055 + 0.033 * k as f32, 0.),
                    vec3(0.023, 0.061, 0.029),
                    rz(-s * 0.7),
                    0xff9fbc,
                    Air,
                );
            }
            light(
                &mut frond,
                vec3(0., 0.192, 0.),
                Vec3::splat(0.038),
                0xffb8cb,
                11,
            );
        }
    }
}
fn thistle(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let jump = b.stride.abs();
    let spring = jump.powf(0.73);
    let recoil = smooth(((t * 1.73).cos() - 0.77) * 4.3) * (1. - spring);
    let mut body = m.child(
        vec3(0., 0.202 + 0.23 * spring - 0.012 * recoil, 0.),
        rx(0.17 * b.stride + 0.06 * recoil),
    );
    if b.near {
        let mut ruff = body.child(vec3(0., 0.137, 0.045), rx(0.062 * (t * 3.).sin()));
        for i in -2..=2 {
            let x = i as f32;
            ruff.paint(
                vec3(x * 0.051, -0.012 * x.abs(), 0.02),
                vec3(0.053, 0.092, 0.17),
                rx(-0.2 - 0.17 * (x + t * 2.).sin()),
                if i % 2 == 0 { 0xfce6be } else { 0xdbab99 },
                Air,
            );
        }
    }
    coat(&mut body, vec3(0.312, 0.275, 0.381), 0xc7a3a2, b.detailed);
    body.part(vec3(0., 0.011, 0.11), vec3(0.363, 0.313, 0.255), 0xc99387);
    body.part(vec3(0., 0.054, 0.281), vec3(0.159, 0.145, 0.13), BONE);
    body.part(vec3(0., -0.031, -0.141), vec3(0.267, 0.22, 0.194), BONE);
    for d in L {
        let mut hind = body.child(vec3(0.133 * d, -0.076, 0.103), rx(0.27 + 0.61 * jump));
        coat(&mut hind, vec3(0.12, 0.224, 0.184), 0xa06e76, b.detailed);
        hind.part(
            vec3(0., -0.089, -0.104),
            vec3(0.109, 0.061, 0.208),
            0xffd1ab,
        );
        let mut front = body.child(vec3(0.09 * d, -0.08, -0.141), rx(-0.3 + 0.68 * b.stride));
        front.part(vec3(0., -0.05, 0.), vec3(0.075, 0.141, 0.078), BONE);
        front.part(
            vec3(0., -0.095, -0.032),
            vec3(0.084, 0.050, 0.119),
            0xf4cbad,
        );
    }
    let mut head = body.child(
        vec3(0., 0.141 + 0.037 * b.shy, -0.176),
        ry(b.yaw) * rx(0.06 * (t * 2.93).cos()),
    );
    coat(&mut head, vec3(0.307, 0.253, 0.246), 0xe4b68f, b.detailed);
    head.part(vec3(0., -0.064, -0.101), vec3(0.211, 0.103, 0.102), BONE);
    head.part(
        vec3(0., -0.037 + 0.008 * (t * 11.).sin(), -0.158),
        vec3(0.058, 0.036, 0.025),
        0xae4450,
    );
    for d in L {
        eye(
            &mut head,
            vec3(0.124 * d, 0.01, -0.113),
            d,
            0.061,
            b.blink,
            0x90d6ce,
        );
        let mut ear = head.child(
            vec3(0.083 * d, 0.087, 0.042),
            rz(-d * (0.16 + 0.084 * (t * 3.7 + d).sin()))
                * rx(0.24
                    + 0.66 * jump
                    + 0.14 * (t * 2.14 + d).cos()
                    + 0.52 * smooth(((t * 3.3 + d).cos() - 0.92) * 12.)),
        );
        ear.part(vec3(0., 0.145, 0.), vec3(0.098, 0.311, 0.079), 0x905374);
        ear.part(vec3(0., 0.127, -0.023), vec3(0.067, 0.253, 0.053), 0xffa191);
        ear.part(vec3(0., 0.285, 0.), vec3(0.083, 0.062, 0.083), 0x46344f);
        ear.paint(
            vec3(-0.019 * d, 0.315, 0.005),
            vec3(0.048, 0.052, 0.059),
            rz(0.38 * d),
            0x46344f,
            Air,
        );
        head.part(
            vec3(0.142 * d, -0.041, -0.052),
            vec3(0.058, 0.102, 0.124),
            0xfae3ba,
        );
        if b.near {
            for j in 0..3 {
                head.paint(
                    vec3(0.134 * d, -0.039 + j as f32 * 0.018, -0.143),
                    vec3(0.166, 0.008, 0.009),
                    rz(d * (j as f32 - 1.) * 0.138),
                    BONE,
                    Air,
                );
            }
        }
    }
}

// A red crown of moving beads winds inward. A missed charge simply folds;
// a completed wave travels out; a truce makes the same lights turn sea green.
fn warning(m: &mut Joint<'_>, b: Beat) {
    if b.draw <= 0. && b.wave <= 0. && (b.sleep <= 0.0 || b.sleep > 0.999) {
        return;
    }
    let c = b.glow();
    let radius = if b.wave > 0. {
        0.31 + (1. - b.wave) * 0.82
    } else {
        0.52 - 0.23 * smooth(b.draw)
    };
    let rise = if b.wave > 0. {
        -0.21 * (1. - b.wave)
    } else {
        0.22 + 0.12 * b.draw
    };
    for k in 0..10 {
        let a = k as f32 * TAU / 10. + b.t * 2. + b.draw * 2.7;
        let mut spark = m.child(
            vec3(
                radius * a.cos(),
                rise + 0.061 * (a * 2. + b.t * 3.).sin(),
                radius * a.sin(),
            ),
            ry(-a) * rz(b.draw * PI),
        );
        let s = if b.wave > 0. {
            0.055 * b.wave
        } else {
            0.024 + 0.015 * b.draw
        };
        // Opposed warm pinlights on the charge ring are the signal that a
        // right-click here will reach this creature rather than the terrain.
        let highlight = b.focused && k % 5 == 0;
        let tint = if highlight { 0xfff0ac } else { c };
        let height = if highlight { 3.2 } else { 2.1 };
        light(&mut spark, Vec3::ZERO, vec3(s, height * s, s), tint, 14);
    }
}
fn sawtooth(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let sleeping = b.sleep;
    let flare = b.heat();
    let up = 0.404 + 0.026 * b.stride.abs() + 0.082 * flare - 0.10 * sleeping;
    let attitude = rx(0.06 * (t * 2.3).sin() + 0.34 * flare - 0.39 * b.wave);
    let center = vec3(0., up + 0.019 * b.gait.rock(3), 0.);
    for d in L {
        for k in 0..3 {
            let a = k as f32 - 1.;
            let foot = b.gait.toe((k % 2 == 0) == (d > 0.), 3, 0.083);
            let hip = center + attitude * vec3(0.157 * d, -0.052, 0.138 * a);
            let pivot = hip + vec3(0.131 * d, -0.067 + 0.38 * foot.y, 0.049 * a) + 0.3 * foot;
            let point = vec3(d * (0.337 + 0.035 * sleeping), 0.034, 0.207 * a) + foot;
            m.shaft(hip, pivot, 0.084, 0.08, 0x932838);
            m.shaft(pivot, point, 0.052, 0.065, 0x3f2438);
            m.part(pivot, vec3(0.092, 0.097, 0.092), 0xe45135);
            m.part(point, vec3(0.062, 0.068, 0.065), 0xffbd68);
            m.part(pivot.lerp(point, 0.72), vec3(0.068, 0.039, 0.072), 0x934352);
        }
    }
    let mut body = m.child(center, attitude);
    // Two pairs of paired plates ratchet apart before the charge lands.
    for d in L {
        for i in 0..2 {
            let slide = 0.034 * (i as f32 + 1.) * flare;
            body.paint(
                vec3(0.196 * d, 0.13 + slide, 0.051 + i as f32 * 0.124),
                vec3(0.132, 0.074, 0.167),
                rz(-d * (0.43 - 0.09 * flare)) * rx(-0.24),
                if i == 0 { 0x9b2b36 } else { 0xce4330 },
                Air,
            );
        }
    }
    coat(&mut body, vec3(0.416, 0.294, 0.485), 0x6a2840, b.detailed);
    body.part(vec3(0., 0.116, 0.064), vec3(0.478, 0.189, 0.38), 0xa52b35);
    body.part(vec3(0., 0.208, 0.057), vec3(0.347, 0.103, 0.283), 0xce4633);
    for j in -2..=2 {
        let f = j as f32;
        let mut plate = body.child(
            vec3(0.086 * f, 0.199, 0.053),
            rz(-0.15 * f) * rx(0.46 + flare * 0.49),
        );
        plate.part(vec3(0., 0.076, 0.064), vec3(0.065, 0.158, 0.089), 0x382643);
        light(
            &mut plate,
            vec3(0., 0.164, 0.064),
            vec3(0.049, 0.04, 0.073),
            b.glow(),
            10,
        );
    }
    for d in L {
        let mut palm = body.child(
            vec3(d * 0.153, 0.011, -0.121),
            ry(-0.49 * d) * rx(0.03 + flare * 0.96 + 0.066 * (t * 6. + d).sin() - 0.92 * b.wave),
        );
        palm.part(vec3(0., 0., -0.091), vec3(0.132, 0.134, 0.189), 0x5c2537);
        let mut claw = palm.child(
            vec3(0., 0., -0.194),
            ry(d * (0.49 + 0.51 * b.wave)) * rz(d * 0.23),
        );
        claw.s *= if d > 0. { 1.11 } else { 0.83 };
        coat(&mut claw, vec3(0.164, 0.187, 0.184), 0xd34431, b.detailed);
        claw.paint(
            vec3(0., 0.069, -0.109),
            vec3(0.121, 0.073, 0.176),
            rx(0.08 + 0.47 * flare),
            0xff8c46,
            Air,
        );
        claw.part(
            vec3(0., -0.057, -0.129),
            vec3(0.105, 0.064, 0.149),
            0xf98b57,
        );
        light(
            &mut claw,
            vec3(0., -0.042, -0.206),
            Vec3::splat(0.046),
            b.glow(),
            10,
        );
        eye(
            &mut body,
            vec3(d * 0.142, 0.105, -0.213),
            d,
            0.108,
            sleeping.max(b.blink),
            b.glow(),
        );
    }
    body.part(vec3(0., 0.032, -0.233), vec3(0.175, 0.137, 0.061), INK);
    light(
        &mut body,
        vec3(0., 0.044, -0.27),
        vec3(0.132, 0.049 + 0.048 * flare, 0.028),
        b.glow(),
        14,
    );
    warning(&mut body, b);
}
fn deep_iris(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let spread = b.heat();
    let mut head = m.child(
        vec3(0., 0.842 + 0.046 * (t * 3.4).sin() - 0.263 * b.sleep, 0.),
        rz(0.054 * (t * 2.).sin()),
    );
    let mut iris = head.child(Vec3::ZERO, rz(0.785 + 0.04 * (t * 2.).sin()));
    coat(&mut iris, vec3(0.347, 0.347, 0.353), 0x28375a, b.detailed);
    iris.part(vec3(0., 0., -0.154), vec3(0.32, 0.32, 0.09), 0x697ac5);
    light(
        &mut iris,
        vec3(0., 0., -0.19),
        vec3(0.258, 0.258, 0.058),
        b.glow(),
        12,
    );
    // A close iris follows a visitor; its inner shutter contracts as it
    // charges. The outer ring moves with a delayed opposite phase.
    let follow = 0.033 * b.yaw * (1. - spread);
    let mut pupil = iris.child(vec3(-follow, follow, -0.234), rz(-0.785));
    if b.near {
        for i in 0..8 {
            let a = i as f32 * TAU / 8. - t * 0.52 + spread * 0.68;
            let len = 0.116 + 0.017 * (a * 3. + t).sin() - 0.038 * spread;
            pupil.paint(
                vec3(len * a.sin(), len * a.cos(), -0.014),
                vec3(0.023, 0.047, 0.012),
                rz(-a),
                if i % 2 == 0 { 0xffcd86 } else { 0x97eae9 },
                Air,
            )
        }
    }
    pupil.part(Vec3::ZERO, vec3(0.093 - 0.04 * spread, 0.224, 0.042), INK);
    pupil.part(vec3(0.034, 0.061, -0.032), Vec3::splat(0.033), BONE);
    let shut = b.sleep.max(b.blink);
    for d in L {
        pupil.part(
            vec3(0., d * (0.206 - 0.123 * shut), -0.036),
            vec3(0.241, 0.139, 0.028),
            0x514778,
        );
    }
    for i in 0..8 {
        let a = i as f32 * TAU / 8. + t * 0.37 + b.draw * PI;
        let mut ring = head.child(Vec3::ZERO, rz(a));
        let open = 0.237 + spread * 0.093 + 0.024 * (t * 2.4 + i as f32).sin() - 0.041 * b.sleep;
        let mut panel = ring.child(
            vec3(0., open, 0.),
            rx(0.42 + spread * 0.76 - 0.81 * b.sleep),
        );
        // Alternate textured vanes with smooth shutters. The eight-part
        // halo is the densest rig in the field; the two finishes also
        // make its rotation easier to follow.
        coat(
            &mut panel,
            vec3(0.117, 0.153, 0.289),
            0x31445e,
            b.detailed && i % 2 == 0,
        );
        if i % 2 == 0 {
            let mut fan = panel.child(
                vec3(0., 0.147, 0.033),
                rx(0.61 - 0.39 * spread + 0.11 * (t * 3. + a).sin() + 1.25 * b.sleep),
            );
            fan.part(vec3(0., 0.077, 0.), vec3(0.060, 0.155, 0.050), 0x4e68a5);
            fan.part(vec3(0., 0.155, 0.), vec3(0.037, 0.067, 0.03), FOAM);
        }
        panel.part(vec3(0., 0.073, -0.049), vec3(0.084, 0.094, 0.191), 0x54aeb3);
        light(
            &mut panel,
            vec3(0., 0.061, -0.147),
            vec3(0.059, 0.06, 0.028),
            if i % 2 == 0 { FOAM } else { b.glow() },
            12,
        );
        if b.near {
            panel.part(vec3(0., 0.116, 0.056), vec3(0.033, 0.096, 0.092), 0xe5cf9f);
        }
    }
    for i in -1..=1 {
        let side = i as f32;
        let mut at = vec3(0.111 * side, -0.209, 0.12);
        for k in 0..5 {
            let f = k as f32;
            let turn = rz(0.4 * side + 0.43 * (t * 3.1 - f * 0.6 + side).sin())
                * rx(-0.22 - 1.10 * b.sleep);
            let offset = turn * vec3(0., -0.097, 0.);
            head.paint(
                at + offset * 0.5,
                vec3(0.059 - f * 0.007, 0.113, 0.052),
                turn,
                0x596a97,
                Air,
            );
            at += offset;
        }
        light(&mut head, at, Vec3::splat(0.049), FOAM, 11);
    }
    warning(&mut head, b);
}
fn sunwheel(m: &mut Joint<'_>, b: Beat) {
    let t = b.t;
    let mut crown = m.child(
        vec3(
            0.,
            1.02 + 0.083 * (t * 2.89).cos() * (1. - b.sleep * 0.82) - b.sleep * 0.54,
            0.,
        ),
        rx(-0.11 + 0.07 * (t * 3.).sin()),
    );
    coat(&mut crown, vec3(0.304, 0.283, 0.315), 0x4c2859, b.detailed);
    crown.part(vec3(0., 0.08, -0.113), vec3(0.343, 0.163, 0.179), 0xab4c6c);
    // Five sweeping streamers trail the flight path. A second hinge folds
    // each tip inward as the lamp goes to sleep.
    for i in -2..=2 {
        let side = i as f32;
        let mut plume = crown.child(
            vec3(side * 0.043, -0.011, 0.112),
            ry(side * (0.205 + 0.142 * b.draw) + 0.25 * b.gait.turn)
                * rx(0.39 + 0.14 * (t * 4. + side).sin() + 0.37 * b.sleep),
        );
        let span = 0.321 - 0.048 * side.abs();
        plume.part(
            vec3(0., 0., span * 0.5),
            vec3(0.080, 0.061, span),
            if i % 2 == 0 { 0xffab45 } else { 0xc64851 },
        );
        let mut flag = plume.child(
            vec3(0., 0., span),
            rx(-0.26 + 0.3 * (t * 5.2 + side).sin() + 0.58 * b.sleep),
        );
        flag.part(vec3(0., 0., 0.056), vec3(0.067, 0.052, 0.126), 0x892d56);
        light(
            &mut flag,
            vec3(0., 0., 0.098),
            vec3(0.034, 0.057, 0.036),
            b.glow(),
            6,
        );
    }
    crown.paint(
        vec3(0., -0.018, -0.184),
        Vec3::splat(0.136),
        rz(0.785),
        BRASS,
        Air,
    );
    for d in L {
        eye(
            &mut crown,
            vec3(0.122 * d, 0.079, -0.201),
            d,
            0.084,
            b.sleep.max(b.blink),
            b.glow(),
        );
        let flap = (t * 8. + 0.08 * d).sin() * (1. - b.sleep * 0.91);
        let mut wing = crown.child(
            vec3(d * 0.098, 0.049, -0.005),
            rz(d * (0.23 + 0.58 * flap - 0.91 * b.sleep + b.draw * 0.44)),
        );
        for j in 0..5 {
            let f = j as f32;
            let mut feather = wing.child(vec3(d * 0.165, 0., 0.057 * f), ry(d * (0.19 - 0.21 * f)));
            let span = 0.374 - 0.038 * f + 0.092 * b.draw;
            feather.q *= rz(d * (0.13 * (t * 8. - 0.81 - 0.22 * f).sin() - 0.31 * b.sleep));
            feather.part(
                vec3(span * d * 0.41, 0., 0.),
                vec3(span, 0.049, 0.086),
                [0xffedb5, 0xf5bd50, 0xe7643d, 0xbf4f5c, 0x643864][j],
            );
            light(
                &mut feather,
                vec3(span * d * 0.88, 0., 0.),
                vec3(0.038, 0.057, 0.089),
                b.glow(),
                9,
            );
        }
        for j in 0..4 {
            let f = j as f32;
            let reach = 0.139 + (t * 3.6 + f * 0.73).sin() * 0.052;
            crown.paint(
                vec3(
                    d * reach,
                    -0.151 - (0.12 - 0.078 * b.sleep) * f,
                    0.14 + (0.047 + 0.051 * b.sleep) * f,
                ),
                vec3(0.064, 0.175, 0.067),
                rz(0.4 * d * (t * 3.6 + f * 0.73).sin()),
                if j % 2 == 0 { BRASS } else { 0xd74150 },
                Air,
            );
        }
    }
    for i in 0..12 {
        let angle = i as f32 * TAU / 12. + t * 0.43 + b.draw * PI;
        let mut ray = crown.child(Vec3::ZERO, rz(angle));
        ray.part(vec3(0., 0.344, 0.195), vec3(0.188, 0.033, 0.036), 0x78483f);
        let mut tip = ray.child(vec3(0., 0.392, 0.191), rz(0.785));
        light(
            &mut tip,
            Vec3::ZERO,
            Vec3::splat(if i % 2 == 0 { 0.067 } else { 0.041 }),
            b.glow(),
            10,
        );
    }
    warning(&mut crown, b);
}

/// Small, plant-aware contacts use the matching earth pigment. A contact
/// is never emitted on water, an absent tile, or levitating over a step.
pub(super) fn footprint(
    out: &mut Geometry,
    g: &Game,
    origin: Vec3,
    at: Vec3,
    radius: f32,
    depth: f32,
) {
    let mut m = Joint {
        g: out,
        p: at.with_y(at.y.floor()),
        s: 1.,
        q: Quat::IDENTITY,
        flags: 0,
    };
    contact(&mut m, g, origin, radius, depth);
}
pub(super) fn draw(out: &mut Geometry, g: &Game) {
    if g.during_title {
        return;
    }
    let view = g.view();
    let realm = g.world.realm;
    let target = g.wild_target();
    for (index, r) in g.wilds.locals(realm).iter().enumerate() {
        let at = r.at(view.origin);
        let to = at - view.local_eye() + Vec3::Y * r.animal.core();
        let dsq = to.length_squared();
        if dsq > 35. * 35. || to.dot(view.forward) < -1.6 {
            continue;
        }
        let t = r.phase();
        let dir = (-to).with_y(0.).normalize_or_zero();
        let right = vec3(r.yaw.cos(), 0., r.yaw.sin());
        let shy = smooth((4. - dsq.sqrt()) * 0.53);
        let blink = smooth(1. - (t.rem_euclid(4.1) - 1.9).abs() * 10.);
        let gait = Gait::on_edge(r.trail(), r.yaw, r.animal == Hermit);
        let cycle = Beat {
            t,
            gait,
            stride: r.pace(),
            grazing: r.grazing(),
            near: dsq < 14. * 14.,
            detailed: dsq < 8. * 8.,
            shy,
            blink,
            // The muzzle leads the turn. This also keeps an approaching
            // visitor on the near side of the gaze, not its mirror image.
            yaw: 0.15 * (1.9 * t).sin() * (1. - shy)
                - 0.54 * shy * right.dot(dir)
                - 0.47 * gait.turn,
            draw: r.charge(),
            wave: r.pulse(),
            sleep: g.wilds.asleep(realm, r),
            focused: target == Some(index),
        };
        let mut m = Joint {
            g: out,
            p: at,
            q: ry(-r.yaw),
            s: 1.,
            flags: 0,
        };
        if r.level() && dsq < 16. * 16. {
            let (radius, depth) = match r.animal {
                Hermit | Thistle | Axolotl => (0.32, 0.48),
                DeepIris | Sunwheel => (0.45, 0.21 + cycle.sleep * 0.18),
                Spoonbill => (0.29, 0.27),
                _ => (0.43, 0.45),
            };
            contact(
                &mut m,
                g,
                view.origin,
                radius,
                depth * smooth((16. - dsq.sqrt()) * 0.25),
            );
        }
        rig(&mut m, r.animal, cycle);
    }
}

fn rig(m: &mut Joint<'_>, animal: crate::wilds::Species, cycle: Beat) {
    match animal {
        Spoonbill => spoonbill(m, cycle),
        Flagbuck => flagbuck(m, cycle),
        Hermit => hermit(m, cycle),
        Axolotl => axolotl(m, cycle),
        Thistle => thistle(m, cycle),
        Sawtooth => sawtooth(m, cycle),
        DeepIris => deep_iris(m, cycle),
        Sunwheel => sunwheel(m, cycle),
    }
}

/// Keep every articulated family reproducible and small. This catches
/// discontinuous rotations, invisible poses and runaway close-up geometry.
#[cfg(test)]
#[test]
fn rigs_move_reproducibly_including_the_resting_forms() {
    fn sample(
        animal: crate::wilds::Species,
        t: f32,
        stride: f32,
        sleep: f32,
        detailed: bool,
    ) -> Vec<[f32; 3]> {
        let mut geo = Geometry::default();
        let b = Beat {
            t,
            stride,
            grazing: 1.,
            gait: Gait::default(),
            near: true,
            detailed,
            shy: 0.43,
            blink: 0.,
            yaw: 0.19,
            draw: if animal.hostile() && sleep == 0. {
                0.72
            } else {
                0.
            },
            wave: 0.,
            sleep,
            focused: false,
        };
        let mut m = Joint {
            g: &mut geo,
            p: Vec3::ZERO,
            q: Quat::IDENTITY,
            s: 1.,
            flags: 0,
        };
        rig(&mut m, animal, b);
        assert!(
            geo.indices
                .iter()
                .all(|&i| (i as usize) < geo.vertices.len())
        );
        let verts = geo
            .vertices
            .iter()
            .map(|v| v.coordinates())
            .collect::<Vec<_>>();
        assert!(
            (180..6_100).contains(&verts.len()),
            "{animal:?} {} vertices",
            verts.len()
        );
        let bottom = verts.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
        let top = verts.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(verts.iter().all(|&v| Vec3::from(v).is_finite()));
        assert!(
            bottom > -0.10 && top < 2. && top - bottom > 0.18,
            "{animal:?} vertical range {bottom} .. {top} at {t}s, stride {stride}, sleep {sleep}"
        );
        verts
    }
    for animal in [
        Spoonbill, Flagbuck, Hermit, Axolotl, Thistle, Sawtooth, DeepIris, Sunwheel,
    ] {
        let a = sample(animal, 0., 0., 0., true);
        assert_eq!(a, sample(animal, 0., 0., 0., true));
        assert!(sample(animal, 0., 0., 0., false).len() < a.len());
        assert_ne!(a, sample(animal, 0.3, 1., 0., true));
        for n in 0..50 {
            let time = n as f32 * 0.21;
            sample(animal, time, (time * 5.).sin(), 0., false);
            if animal.hostile() {
                sample(animal, time, 0., 1., false);
            }
        }
    }
}
