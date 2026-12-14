//! World-space articulated wildlife, hand-held instruments and diegetic cues.
use crate::{
    catalogue::Kind::{self, *},
    mesh::{GHOST, Geometry},
    sim::{Game, Pane, Wildlife},
    terrain::{Realm, smooth, unit},
};
use glam::{Quat, Vec3, vec3};

#[path = "footfall.rs"]
mod footfall;
use footfall::{Gait, bend};
#[path = "carpentry.rs"]
mod carpentry;
#[path = "clockwork.rs"]
mod clockwork;
#[path = "cutter.rs"]
mod cutter;
#[path = "gauntlet.rs"]
mod gauntlet;
#[path = "orrery.rs"]
mod orrery;
#[path = "wilds_art.rs"]
mod wilds_art;

struct Joint<'a> {
    g: &'a mut Geometry,
    p: Vec3,
    q: Quat,
    s: f32,
    flags: u8,
}
impl<'a> Joint<'a> {
    fn child(&mut self, delta: Vec3, rotation: Quat) -> Joint<'_> {
        Joint {
            g: self.g,
            p: self.p + self.q * (delta * self.s),
            q: self.q * rotation,
            s: self.s,
            flags: self.flags,
        }
    }
    fn paint(&mut self, pos: Vec3, size: Vec3, rotation: Quat, c: u32, kind: Kind) {
        self.g.cuboid(
            self.p + self.q * (pos * self.s),
            size * self.s,
            self.q * rotation,
            c,
            kind,
            self.flags,
        )
    }
    fn part(&mut self, pos: Vec3, size: Vec3, c: u32) {
        self.paint(pos, size, Quat::IDENTITY, c, Air);
    }
}
const INK: u32 = 0x25313c;
const GOLD: u32 = 0xf3b24d;
const MILK: u32 = 0xffefc9;

/// Interlocked reed panniers, with each of the three berries actually
/// present only for a loaded delivery. The little brass bell marks a
/// bonded animal even before its sling has been woven.
fn tack(m: &mut Joint<'_>, s: &crate::leaf::Post, pace: f32) {
    let motion = s.bob();
    let mut clasp = m.child(
        vec3(0., 0.07, -0.26),
        Quat::from_rotation_x(0.35 + 0.38 * motion + pace * 0.18),
    );
    clasp.part(Vec3::ZERO, vec3(0.422, 0.24, 0.054), 0x25565c);
    clasp.part(
        vec3(0., -0.108, -0.024),
        vec3(0.082, 0.096, 0.071),
        0xbd712d,
    );
    clasp.part(vec3(0., -0.12, -0.033), vec3(0.088, 0.052, 0.073), 0xffd66d);
    for d in [-1., 1.] {
        clasp.part(vec3(d * 0.207, 0., 0.), vec3(0.038, 0.09, 0.075), 0x94dbc0);
    }
    use crate::leaf::Sling;
    if s.sling == Sling::None {
        return;
    }
    let full = s.sling == Sling::Full;
    let branch = if let crate::leaf::Order::Stow { bush, tick } = s.order {
        let delta = glam::IVec3::from_array(bush) - glam::IVec3::from_array(s.feet);
        Some((m.p + delta.as_vec3() + Vec3::Y * 0.095, tick))
    } else {
        None
    };
    for z in [0.038, 0.215] {
        m.paint(
            vec3(0., 0.335, z),
            vec3(0.45, 0.037, 0.055),
            Quat::from_rotation_x(0.19),
            0x773923,
            Air,
        );
        m.part(vec3(0., 0.363, z), vec3(0.059, 0.021, 0.06), GOLD);
    }
    for d in [-1., 1.] {
        let mut bag = m.child(
            vec3(d * 0.242, 0.308, 0.119),
            Quat::from_rotation_z(d * (0.1 + 0.08 * pace))
                * Quat::from_rotation_x(-0.15 * pace + 0.12 * s.pluck()),
        );
        bag.part(vec3(0., -0.122, 0.), vec3(0.144, 0.186, 0.278), 0x6a3726);
        for j in 0..5 {
            let height = -0.193 + j as f32 * 0.034;
            bag.part(
                vec3(d * 0.006, height, 0.),
                vec3(0.157, 0.026, 0.282),
                [0xac602c, 0xdc9444, 0x48776b, 0xce7f31, 0xecac61][j],
            );
            for k in 0..3 {
                bag.part(
                    vec3(
                        d * 0.088,
                        height,
                        -0.114 + k as f32 * 0.093 + (j % 2) as f32 * 0.041,
                    ),
                    vec3(0.013, 0.035, 0.023),
                    0xf3c473,
                );
            }
        }
        bag.part(vec3(0., -0.038, 0.), vec3(0.181, 0.028, 0.304), 0xffc575);
        bag.part(vec3(0., -0.021, 0.), vec3(0.137, 0.011, 0.258), 0x4c2928);
        if full {
            for j in 0..if d < 0. { 2 } else { 1 } {
                let z = if d < 0. {
                    -0.059 + j as f32 * 0.118
                } else {
                    0.005
                };
                let y = 0.005 + 0.012 * (pace + j as f32) * motion;
                let mut fruit = bag.child(vec3(0., y, z), Quat::IDENTITY);
                if let Some((source, tick)) = branch {
                    // Three separate arcs, each with a soft landing.
                    let index = if d < 0. { j } else { 2 };
                    let t = ((tick as f32 - index as f32 * 8.) / (crate::leaf::STOW as f32 - 17.))
                        .clamp(0., 1.);
                    let start = source + vec3(0.09 * d, 0., 0.07 * (index as f32 - 1.));
                    let target = fruit.p;
                    fruit.p = start.lerp(target, smooth(t))
                        + Vec3::Y * (0.37 * (t * std::f32::consts::PI).sin());
                    fruit.q *= Quat::from_rotation_x(2. * std::f32::consts::PI * smooth(t));
                }
                fruit.part(Vec3::ZERO, vec3(0.118, 0.111, 0.112), 0xcd3443);
                fruit.part(
                    vec3(d * 0.056, 0.031, -0.022),
                    vec3(0.014, 0.024, 0.026),
                    0xffaa83,
                );
                fruit.paint(
                    vec3(0., 0.066, 0.),
                    vec3(0.086, 0.017, 0.048),
                    Quat::from_rotation_z(-0.35 * d),
                    0x688c39,
                    Air,
                );
            }
        } else {
            bag.part(vec3(0., -0.013, 0.), vec3(0.185, 0.039, 0.313), 0xa1512e);
            bag.part(
                vec3(d * 0.092, -0.046, 0.),
                vec3(0.036, 0.095, 0.081),
                0x276664,
            );
            bag.part(vec3(d * 0.117, -0.066, 0.), Vec3::splat(0.033), 0xffc555);
        }
    }
}

fn skipper(out: &mut Geometry, a: &Wildlife, realm: Realm, post: Option<&crate::leaf::Post>) {
    let pick = post.map_or(0., |s| s.pluck());
    let greet = post.map_or(0., |s| s.bob());
    let spring = post.map_or(0., |s| s.spring());
    // Do not resize a creature when it gains its bell. Including ears,
    // shell and tail, a full turn fits inside a single dry square.
    let scale = 0.70;
    let t = a.phase;
    let gait = post.map_or_else(
        || Gait::free(a.goal - a.pos, a.heading),
        |s| Gait::on_edge(s.trail(), a.heading, false),
    );
    let pace = gait.sway(3);
    let lift = (0.269 + gait.rock(3) * 0.041 + 0.006 * (t * 2.7).sin()) * scale
        + 0.042 * greet
        + 0.042 * spring;
    let colour = match realm {
        Realm::Sound => 0xba5130,
        Realm::Orchard => 0xf2c274,
        Realm::Hollow => 0x42858c,
    };
    let mut m = Joint {
        g: out,
        p: a.pos + Vec3::Y * lift,
        q: Quat::from_rotation_y(-a.heading),
        s: scale,
        flags: 0,
    };
    for d in [-1., 1.] {
        for z in [-1., 1.] {
            let hip = vec3(d * 0.132, 0.016, z * 0.132);
            let ankle = vec3(d * 0.145, 0.041 - lift / scale, z * 0.155)
                + gait.toe(d * z > 0., 3, 0.052) / scale;
            let knee = bend(hip, ankle, -Vec3::Z * z, 0.272);
            m.shaft(hip, knee, 0.098, 0.11, colour);
            m.shaft(knee, ankle, 0.07, 0.073, INK);
            m.part(
                ankle + vec3(0., -0.017, -0.027),
                vec3(0.10, 0.048, 0.129),
                0x6a483d,
            );
            m.part(
                ankle + vec3(0., -0.012, -0.083),
                vec3(0.075, 0.037, 0.042),
                MILK,
            );
        }
    }
    let mut m = m.child(
        Vec3::ZERO,
        Quat::from_rotation_z(0.057 * pace) * Quat::from_rotation_x(-0.049 * greet),
    );
    m.part(vec3(0.0, 0.105, 0.0), vec3(0.4, 0.33, 0.62), colour);
    m.part(vec3(0.0, 0.008, -0.06), vec3(0.315, 0.12, 0.43), MILK);
    m.part(vec3(0., 0.122, 0.182), vec3(0.432, 0.353, 0.267), colour);
    for d in [-1., 1.] {
        m.paint(
            vec3(d * 0.194, 0.098, -0.164),
            vec3(0.067, 0.194, 0.211),
            Quat::from_rotation_x(0.21),
            MILK,
            Air,
        );
        for f in 0..3 {
            let t = f as f32;
            m.part(
                vec3(d * 0.217, 0.151 - 0.041 * t, 0.115 + 0.06 * t),
                vec3(0.018, 0.041, 0.088),
                0x743c37,
            );
        }
    }
    // Shell of overlapping wax leaves.
    for j in 0..4 {
        m.paint(
            vec3(0., 0.295 - j as f32 * 0.022, -0.115 + j as f32 * 0.135),
            vec3(0.42 - j as f32 * 0.03, 0.128, 0.21),
            Quat::from_rotation_x(
                0.23 + 0.092 * pace * (j as f32 / 3.) + 0.02 * (2.5 * t - j as f32).sin(),
            ),
            if j == 0 {
                0x3e835f
            } else if j == 3 {
                0x7ca448
            } else {
                0x5c9b5b
            },
            Air,
        );
    }
    {
        let tilt = 0.09 * (t * 2.7).sin() + 0.23 * smooth((t * 0.38).sin() * 0.8) - 0.91 * pick
            + 0.22 * greet
            + if post.is_some() { 0.57 * a.mood } else { 0. }
            + 0.076 * pick * (t * 31.).sin();
        let mut h = m.child(
            vec3(0., 0.236 - 0.1 * pick, -0.328 - 0.04 * pick),
            Quat::from_rotation_y((t * 1.7).sin() * 0.21) * Quat::from_rotation_x(tilt),
        );
        h.part(Vec3::ZERO, vec3(0.364, 0.30, 0.286), colour);
        h.part(vec3(0., -0.055, -0.133), vec3(0.325, 0.134, 0.138), MILK);
        h.part(vec3(0., -0.01, -0.213), vec3(0.093, 0.056, 0.031), INK);
        for d in [-1., 1.] {
            h.part(
                vec3(d * 0.123, -0.021, -0.126),
                vec3(0.122, 0.097, 0.077),
                MILK,
            );
            h.part(
                vec3(d * 0.119, 0.066, -0.131),
                vec3(0.122, 0.091, 0.036),
                0x844434,
            );
            let blink = smooth(1. - ((t + 0.011 * d).rem_euclid(4.7) - 1.4).abs() * 10.);
            let size = 0.087 - 0.081 * blink;
            h.part(
                vec3(0.117 * d, 0.033, -0.165),
                vec3(0.048, size, 0.032),
                0x1d1b29,
            );
            if size > 0.04 {
                h.part(
                    vec3(0.117 * d - 0.007, 0.053, -0.184),
                    Vec3::splat(0.018),
                    0xffffff,
                );
            }
            let mut ear = h.child(
                vec3(0.125 * d, 0.14, 0.026),
                Quat::from_rotation_z(
                    d * (-0.19 + (t * 3.).sin() * 0.10 - 0.54 * pick + 0.29 * greet
                        - 0.33 * smooth(((t * 3.1 + d).sin() - 0.92) * 12.)),
                ),
            );
            ear.part(vec3(0., 0.065, 0.), vec3(0.10, 0.169, 0.073), INK);
            ear.part(
                vec3(-d * 0.008, 0.151, 0.),
                vec3(0.062, 0.057, 0.068),
                0x603333,
            );
            ear.part(vec3(0., 0.048, -0.018), vec3(0.067, 0.098, 0.056), 0xf08d65);
            for j in -1..=1 {
                let ny = j as f32;
                h.paint(
                    vec3(0.169 * d, -0.029 + ny * 0.022, -0.186),
                    vec3(0.117, 0.011, 0.012),
                    Quat::from_rotation_z(d * ny * 0.20),
                    0xeab77f,
                    Air,
                )
            }
        }
    }
    if let Some(s) = post {
        tack(&mut m, s, pace);
    }
    let mut tail = m.child(
        vec3(0., 0.175, 0.28),
        Quat::from_rotation_y((t * 5.).sin() * 0.43 + greet * (t * 18.).sin() * 0.43)
            * Quat::from_rotation_x(-0.31 - 0.45 * pick),
    );
    tail.part(vec3(0., 0., 0.137), vec3(0.113, 0.118, 0.3), colour);
    tail.part(vec3(0., 0., 0.214), vec3(0.134, 0.136, 0.070), INK);
    tail.paint(
        vec3(0., 0.008, 0.293),
        vec3(0.134, 0.138, 0.129),
        Quat::from_rotation_x(-0.139 * (t * 5. - 0.51).sin()),
        MILK,
        Air,
    );
}
fn tern(out: &mut Geometry, a: &Wildlife, realm: Realm) {
    let t = a.phase;
    let beat = t * 5.7;
    let paddle = smooth((t * 1.77).cos() + 0.46);
    let flap = (beat.sin() + 0.18 * (2. * beat).sin()) * paddle * 0.67;
    let mut m = Joint {
        g: out,
        p: a.pos + Vec3::Y * (t * 5.7).cos() * 0.08,
        q: Quat::from_rotation_y(-a.heading) * Quat::from_rotation_z(0.15 * (t * 0.8).sin()),
        s: 1.04,
        flags: 0,
    };
    let wing = match realm {
        Realm::Sound => 0xdde8e3,
        Realm::Hollow => 0x78ced7,
        Realm::Orchard => 0xf4bfd1,
    };
    m.part(Vec3::ZERO, vec3(0.22, 0.19, 0.56), MILK);
    m.part(vec3(0., 0.066, -0.281), vec3(0.196, 0.17, 0.197), MILK);
    m.part(vec3(0., 0.081, -0.306), vec3(0.202, 0.063, 0.17), INK);
    m.part(vec3(0., 0.036, -0.421), vec3(0.081, 0.061, 0.16), GOLD);
    for d in [-1., 1.] {
        m.part(
            vec3(d * 0.104, 0.084, -0.345),
            vec3(0.025, 0.022, 0.024),
            0xffcf6e,
        );
        m.part(
            vec3(d * 0.052, -0.072, 0.196),
            vec3(0.047, 0.047, 0.174),
            0xd97542,
        );
        m.paint(
            vec3(d * 0.073, 0.023, 0.249),
            vec3(0.127, 0.056, 0.224),
            Quat::from_rotation_y(0.197 * d),
            wing,
            Air,
        );
        let mut inner = m.child(
            vec3(d * 0.094, 0.054, 0.014),
            Quat::from_rotation_z(d * (0.14 + flap)),
        );
        inner.part(vec3(d * 0.209, 0., 0.), vec3(0.446, 0.069, 0.29), wing);
        for j in 0..4 {
            let f = j as f32;
            inner.paint(
                vec3(d * (0.058 + 0.104 * f), -0.003, 0.155),
                vec3(0.119, 0.053, 0.187 - 0.027 * f),
                Quat::from_rotation_x(-0.19 * flap),
                if j == 3 { 0x889da7 } else { 0xcad3ce },
                Air,
            );
        }
        let mut outer = inner.child(
            vec3(d * 0.411, 0., -0.053),
            Quat::from_rotation_z(d * (-0.12 + 0.51 * paddle * (beat - 0.67).sin()))
                * Quat::from_rotation_y(-d * 0.17 * (1. - paddle)),
        );
        for j in 0..4 {
            outer.part(
                vec3(d * (0.056 + j as f32 * 0.11), 0., 0.04 + j as f32 * 0.056),
                vec3(0.127, 0.049, 0.255 - j as f32 * 0.033),
                if j > 1 { INK } else { wing },
            );
        }
        m.paint(
            vec3(d * 0.069, 0.0, 0.374),
            vec3(0.081, 0.04, 0.325),
            Quat::from_rotation_y(d * 0.26),
            INK,
            Air,
        );
        if realm == Realm::Orchard {
            let mut end = vec3(d * 0.102, 0.0, 0.427);
            for j in 0..5 {
                let u = j as f32;
                let q = Quat::from_rotation_y(d * (0.17 + 0.13 * (t * 3.43 - u * 0.76).sin()))
                    * Quat::from_rotation_x(0.17 + 0.235 * (t * 4.2 - u * 0.73).sin());
                let step = q * vec3(0., 0.0, 0.141);
                m.paint(
                    end + step * 0.5,
                    vec3(0.084 - 0.008 * u, 0.027, 0.154),
                    q,
                    [0xc76381, 0xd76d8e, 0xff8ca8, 0xffc179, 0xffe6c6][j],
                    Air,
                );
                end += step;
            }
        }
    }
}
/// A small cave-dwelling filter feeder. Four joints per fin pass a slow wave
/// outward, out of phase with the tail and with the two ventral lights.
fn lantern_ray(out: &mut Geometry, a: &Wildlife) {
    let t = a.phase;
    let mut m = Joint {
        g: out,
        p: a.pos + Vec3::Y * (t * 2.9).cos() * 0.067,
        q: Quat::from_rotation_y(-a.heading) * Quat::from_rotation_x((t * 3.1).sin() * 0.1),
        s: 1.04,
        flags: 0,
    };
    m.part(Vec3::ZERO, vec3(0.445, 0.144, 0.664), 0x357787);
    m.part(vec3(0., -0.07, -0.018), vec3(0.46, 0.058, 0.579), 0x91cfbc);
    m.part(vec3(0., 0.062, 0.028), vec3(0.286, 0.076, 0.541), 0x305374);
    m.part(vec3(0., 0., -0.308), vec3(0.322, 0.11, 0.149), 0x55aaa4);
    for side in [-1., 1.] {
        m.part(
            vec3(side * 0.131, 0.046, -0.303),
            vec3(0.081, 0.087, 0.113),
            INK,
        );
        m.flags = 13;
        m.part(
            vec3(side * 0.136, 0.063, -0.35),
            vec3(0.046, 0.037, 0.036),
            0x90f4c8,
        );
        m.flags = 0;
        m.paint(
            vec3(side * 0.167, -0.018, -0.402),
            vec3(0.069, 0.055, 0.217),
            Quat::from_rotation_y(side * 0.215),
            0x9fe0c8,
            Air,
        );
        let mut horn = m.child(
            vec3(side * 0.164, 0.018, -0.424),
            Quat::from_rotation_y(side * (0.22 + 0.14 * (t * 2.1).sin()))
                * Quat::from_rotation_x(0.235 * (t * 2.51 + side).sin()),
        );
        horn.part(vec3(0., 0.005, -0.038), vec3(0.068, 0.044, 0.143), 0x63c8b6);
        horn.flags = 9;
        horn.part(vec3(0., 0.005, -0.119), vec3(0.045, 0.032, 0.063), 0x9dffe2);
        for j in 0..4 {
            let z = j as f32;
            m.part(
                vec3(side * 0.082, -0.099, -0.153 + z * 0.074),
                vec3(0.133, 0.023, 0.027),
                0x457876,
            );
            m.part(
                vec3(side * 0.113, 0.103, -0.151 + z * 0.13),
                vec3(0.056, 0.013, 0.044),
                0x82d0bb,
            );
        }
        let mut p = vec3(side * 0.192, 0.01, 0.0);
        let mut q = Quat::IDENTITY;
        for j in 0..5 {
            let u = j as f32;
            q *= Quat::from_rotation_z(
                side * (t * 3.2 - u * 0.7).sin() * if j == 0 { 0.39 } else { 0.19 },
            );
            let w = 0.191 - u * 0.015;
            let center = p + q * vec3(w * side * 0.5, 0., 0.0);
            let len = 0.617 - u * 0.102;
            m.paint(
                center,
                vec3(w + 0.019, 0.091 - 0.013 * u, len),
                q,
                [0x378592, 0x337892, 0x336786, 0x3e6683, 0x4ca3b1][j],
                Air,
            );
            m.flags = 12;
            m.paint(
                center + q * vec3(0., 0., len * 0.5 - 0.026),
                vec3(w + 0.008, 0.108 - 0.013 * u, 0.04),
                q,
                0x6eedcd,
                Air,
            );
            m.paint(
                center + q * vec3(0., -0.034 + 0.004 * u, -len * 0.24),
                vec3(0.042, 0.037, 0.061),
                q,
                0xf5c566,
                Air,
            );
            m.flags = 0;
            p += q * vec3(side * w, 0.0, 0.061);
        }
    }
    let mut p = vec3(0.0, 0., 0.288);
    for j in 0..7 {
        let q = Quat::from_rotation_y((t * 2.25 - j as f32 * 0.48).sin() * 0.38)
            * Quat::from_rotation_x((t * 1.35 + j as f32 * 0.32).sin() * 0.12);
        let d = q * vec3(0., 0., 0.119);
        let r = 0.103 - j as f32 * 0.011;
        m.paint(p + d * 0.5, vec3(r, r, 0.136), q, 0x324265, Air);
        p += d;
    }
    m.flags = 15;
    m.part(p, vec3(0.067, 0.069, 0.101), 0x72ffd8);
}
// A pollinator can cross the ray between the player's eye and a blossom.
// Fold its silhouette away inside arm's reach instead of cutting through the
// camera. Its world position, pollination radius and other visitors are fixed.
fn flight_scale(range: f32) -> f32 {
    0.62 * smooth((range - 0.18) / 1.44)
}
fn moth(out: &mut Geometry, a: &Wildlife, realm: Realm, scale: f32) {
    if scale < 0.001 {
        return;
    }
    let mut m = Joint {
        g: out,
        p: a.pos,
        q: Quat::from_rotation_y(-a.heading),
        s: scale,
        flags: 5,
    };
    let colour = match realm {
        Realm::Sound => 0xffb03b,
        Realm::Hollow => 0x84ffde,
        Realm::Orchard => 0xff99ca,
    };
    m.part(Vec3::ZERO, vec3(0.043, 0.047, 0.263), INK);
    for d in [-1., 1.] {
        m.shaft(
            vec3(0., 0.019, -0.09),
            vec3(d * 0.071, 0.063, -0.198),
            0.013,
            0.016,
            INK,
        );
        m.part(vec3(d * 0.071, 0.063, -0.198), Vec3::splat(0.023), MILK);
        let mut w = m.child(
            Vec3::ZERO,
            Quat::from_rotation_z(d * (0.66 + (a.phase * 16.).sin() * 0.79)),
        );
        w.part(vec3(d * 0.134, 0., -0.03), vec3(0.26, 0.021, 0.19), INK);
        w.part(
            vec3(d * 0.119, 0., -0.032),
            vec3(0.207, 0.026, 0.153),
            colour,
        );
        w.part(vec3(d * 0.186, 0., -0.105), vec3(0.111, 0.032, 0.043), MILK);
        let mut train = w.child(
            vec3(d * 0.011, 0., 0.053),
            Quat::from_rotation_z(-0.28 * d * (a.phase * 16. - 0.62).sin()),
        );
        train.part(vec3(d * 0.084, 0., 0.061), vec3(0.16, 0.027, 0.131), colour);
        train.part(vec3(d * 0.139, 0., 0.163), vec3(0.041, 0.021, 0.116), INK);
        train.part(
            vec3(d * 0.097, 0., 0.085),
            vec3(0.045, 0.032, 0.048),
            0x5c3460,
        );
        w.part(vec3(d * 0.157, 0., -0.061), vec3(0.059, 0.037, 0.057), MILK);
    }
}

/// A held sprig is a solid, jointed specimen rather than the field sprite
/// painted on all six sides of a transparent cube.
fn specimen(m: &mut Joint<'_>, k: Kind) {
    use std::f32::consts::TAU;
    let stems = match k {
        Seedling => 1,
        Rush => 7,
        Fern => 3,
        _ => 3,
    };
    for j in 0..stems {
        let d = if j == 0 {
            0.
        } else if j % 2 == 1 {
            -1.
        } else {
            1.
        };
        let reach = if k == Seedling {
            0.264
        } else {
            0.423 + 0.172 * unit(j, 16, k as u32)
        };
        let mut stem = m.child(
            Vec3::ZERO,
            Quat::from_rotation_x(d * (0.37 + (j as f32) * 0.05)) * Quat::from_rotation_z(d * 0.14),
        );
        let leaf = if k == Glowcap {
            0xf6e3ff
        } else if k == Rush {
            0x90ad43
        } else {
            0x478441
        };
        let thickness = if k == Glowcap { 0.063 } else { 0.033 };
        stem.part(
            vec3(0., reach * 0.5 - 0.035, 0.),
            vec3(thickness, reach + 0.084, thickness),
            leaf,
        );
        match k {
            Fern | Seedling => {
                let pairs = if k == Fern { 6 } else { 2 };
                for i in 0..pairs {
                    let u = i as f32 / pairs as f32;
                    let width = if k == Fern { 0.127 - 0.069 * u } else { 0.131 };
                    for side in [-1., 1.] {
                        let mut pinna = stem.child(
                            Vec3::Y * reach * (0.42 + 0.59 * u),
                            Quat::from_rotation_y(u * 2.9) * Quat::from_rotation_x(-side * 0.48),
                        );
                        pinna.part(
                            vec3(0., 0., width * side * 0.48),
                            vec3(0.07, 0.022, width),
                            if side < 0. { 0x91bd4e } else { 0x49975c },
                        );
                        pinna.part(
                            vec3(0., 0.014, width * side * 0.51),
                            vec3(0.017, 0.009, width),
                            0xb2cb61,
                        );
                    }
                }
            }
            Glowcap => {
                stem.flags |= 10;
                for (i, (r, c)) in [
                    (0.256, 0xd5ffed),
                    (0.27, 0x6de9df),
                    (0.201, 0x44cfc0),
                    (0.127, 0x30aeb1),
                ]
                .into_iter()
                .enumerate()
                {
                    stem.part(vec3(0., reach + i as f32 * 0.038, 0.), vec3(r, 0.04, r), c);
                }
            }
            Rush => {
                let mut tip = stem.child(Vec3::Y * reach, Quat::from_rotation_x(d * 0.52));
                tip.part(vec3(0., 0.058, 0.), vec3(0.019, 0.138, 0.025), 0xc9cd5c);
                if j % 2 == 0 {
                    tip.part(vec3(0., 0.116, 0.), vec3(0.041, 0.107, 0.041), 0xb5733c);
                }
            }
            _ => {
                for i in 0..4 {
                    let y = reach * (0.3 + 0.14 * i as f32);
                    let mut blade = stem.child(
                        Vec3::Y * y,
                        Quat::from_rotation_y(i as f32 * 2.18) * Quat::from_rotation_x(-0.43),
                    );
                    blade.part(
                        vec3(0., 0., 0.067),
                        vec3(0.084, 0.028, 0.143),
                        if i % 2 == 0 { 0x538c42 } else { 0x71a44a },
                    );
                }
                let mut flower =
                    stem.child(Vec3::Y * reach, Quat::from_rotation_z(0.96 + d * 0.34));
                if k == Bush {
                    flower.part(Vec3::ZERO, Vec3::splat(0.118), 0xb1383c);
                    flower.part(vec3(-0.03, 0.026, 0.027), Vec3::splat(0.089), 0xee5447);
                } else {
                    for i in 0..5 {
                        let a = TAU * i as f32 / 5.;
                        flower.paint(
                            vec3(a.cos() * 0.067, 0.0, a.sin() * 0.067),
                            vec3(0.115, 0.049, 0.09),
                            Quat::from_rotation_y(-a),
                            if i == 0 { MILK } else { k.color() },
                            Air,
                        );
                    }
                    flower.part(vec3(0., 0.03, 0.), vec3(0.081, 0.068, 0.081), GOLD);
                }
            }
        }
    }
}
fn artifact(g: &mut Geometry, k: Kind, at: Vec3, rot: Quat, scale: f32, flags: u8) {
    let mut m = Joint {
        g,
        p: at,
        q: rot,
        s: scale,
        flags,
    };
    match k {
        Oilcap | Slicker | Waders | Boots => gauntlet::clothes(&mut m, k),
        Reel => carpentry::winding(&mut m, -0.74),
        Skiff => cutter::folded(&mut m),
        Pick | Ax | Spade | Reed => {
            gauntlet::detail(&mut m, k);
            m.part(vec3(0., 0.21, 0.0), vec3(0.102, 1.08, 0.105), 0x83452b);
            m.part(vec3(0., -0.297, 0.0), vec3(0.135, 0.12, 0.14), 0x4c3434);
            for j in 0..4 {
                m.part(
                    vec3(0., 0.08 + j as f32 * 0.065, 0.),
                    vec3(0.11, 0.033, 0.115),
                    if j % 2 == 0 { 0xefae4a } else { 0x4a594c },
                );
            }
            m.part(vec3(0., 0.54, 0.0), vec3(0.128, 0.07, 0.137), 0xb97f39);
            match k {
                Pick => {
                    m.part(vec3(0., 0.68, 0.0), vec3(0.13, 0.135, 0.492), 0x496469);
                    m.part(vec3(0., 0.7, 0.0), vec3(0.168, 0.188, 0.18), 0xde8b40);
                    for d in [-1., 1.] {
                        m.paint(
                            vec3(0.0, 0.63, 0.3 * d),
                            vec3(0.112, 0.111, 0.202),
                            Quat::from_rotation_x(0.44 * d),
                            0x79a3a0,
                            Air,
                        );
                        m.paint(
                            vec3(0.0, 0.549, 0.429 * d),
                            vec3(0.084, 0.083, 0.162),
                            Quat::from_rotation_x(0.72 * d),
                            0xcad6c9,
                            Air,
                        );
                    }
                }
                Ax => {
                    m.part(vec3(0., 0.65, -0.073), vec3(0.179, 0.235, 0.337), 0x4e6468);
                    m.part(vec3(0., 0.61, -0.273), vec3(0.115, 0.32, 0.183), 0x85a4a8);
                    m.part(vec3(0., 0.582, -0.366), vec3(0.069, 0.387, 0.061), 0xd6e0d1);
                    m.part(vec3(0., 0.68, 0.087), vec3(0.192, 0.133, 0.122), 0xc27541);
                }
                Spade => {
                    m.part(vec3(0., 0.784, 0.), vec3(0.085, 0.35, 0.343), 0x779293);
                    m.part(vec3(0., 0.955, 0.), vec3(0.065, 0.067, 0.259), 0xc2d0ba);
                    m.part(vec3(0., 0.997, 0.), vec3(0.057, 0.041, 0.134), 0xe2e1ca);
                }
                Reed => {
                    m.part(vec3(0., 0.68, 0.), vec3(0.102, 0.102, 0.41), GOLD);
                    for d in [-1., 1.] {
                        m.part(
                            vec3(0., 0.91, d * 0.156),
                            vec3(0.083, 0.493, 0.084),
                            0xf8c05e,
                        );
                        m.part(vec3(0., 1.16, d * 0.156), vec3(0.1, 0.081, 0.099), 0x7fe4cf);
                    }
                }
                _ => unreachable!(),
            }
        }
        Flute => {
            m.part(vec3(0., 0.327, 0.), vec3(0.132, 1.016, 0.134), 0xad5032);
            m.part(
                vec3(0.006, 0.302, 0.026),
                vec3(0.129, 0.951, 0.11),
                0xdd8748,
            );
            for (height, size, c) in [
                (-0.218, 0.149, 0x552f28),
                (-0.17, 0.155, GOLD),
                (-0.124, 0.142, 0x1f5553),
                (0.143, 0.148, 0xf2bc69),
                (0.181, 0.157, 0x36726d),
                (0.785, 0.144, 0x30736b),
                (0.827, 0.153, 0xf1ad4e),
            ] {
                m.part(vec3(0., height, 0.), vec3(size, 0.045, size), c);
            }
            for i in 0..6 {
                let y = 0.262 + i as f32 * 0.094;
                m.part(vec3(-0.066, y, 0.), vec3(0.016, 0.063, 0.071), 0xf3b665);
                m.part(vec3(-0.075, y, 0.), vec3(0.016, 0.044, 0.047), 0x241e28);
            }
            m.part(vec3(0., 0.862, 0.), vec3(0.132, 0.066, 0.132), 0xf8daa6);
            m.part(vec3(0., 0.924, 0.), vec3(0.104, 0.066, 0.097), 0xffead0);
            m.part(vec3(0., 0.955, 0.), vec3(0.045, 0.018, 0.062), 0x683836);
        }
        Berry => {
            // A single attached stem through the glove and three fruits.
            m.part(vec3(0., 0.177, 0.), vec3(0.047, 0.425, 0.045), 0x466439);
            for (p, colour) in [
                (vec3(-0.082, 0.262, -0.060), 0xd3443c),
                (vec3(0.085, 0.259, 0.004), 0xb93345),
                (vec3(-0.023, 0.391, 0.052), 0xf25749),
            ] {
                let mut b = m.child(p, Quat::from_rotation_y(p.x * 3.1));
                b.part(Vec3::ZERO, vec3(0.192, 0.135, 0.18), colour);
                b.part(vec3(0., -0.006, 0.), vec3(0.147, 0.185, 0.135), colour);
                b.part(
                    vec3(-0.063, 0.052, 0.082),
                    vec3(0.041, 0.045, 0.024),
                    0xffbd83,
                );
                b.part(
                    vec3(-0.093, 0.022, 0.032),
                    vec3(0.022, 0.032, 0.04),
                    0xf78962,
                );
                b.part(
                    vec3(0.026, 0.092, -0.005),
                    vec3(0.113, 0.029, 0.083),
                    0x4f7736,
                );
            }
            for d in [-1., 1.] {
                let mut leaf = m.child(
                    vec3(-0.021, 0.487, 0.043),
                    Quat::from_rotation_y(d * 0.52) * Quat::from_rotation_x(-d * 0.39),
                );
                leaf.part(vec3(0., 0., d * 0.086), vec3(0.118, 0.032, 0.199), 0x619c41);
                leaf.part(vec3(0., 0., d * 0.18), vec3(0.068, 0.03, 0.095), 0x8dae42);
                leaf.part(
                    vec3(0., 0.018, d * 0.094),
                    vec3(0.013, 0.008, 0.181),
                    0xa7c853,
                );
            }
        }
        Meal => {
            let mut slab = m.child(vec3(0., 0.216, 0.024), Quat::from_rotation_z(0.15));
            for (height, r, colour) in [
                (-0.09, 0.336, 0x964825),
                (-0.052, 0.386, 0xce7d39),
                (-0.004, 0.39, 0xf6b957),
                (0.034, 0.371, 0x963c37),
                (0.064, 0.373, 0xe68c41),
                (0.101, 0.34, 0xffda7c),
                (0.133, 0.292, 0xffe6ad),
            ] {
                slab.part(vec3(0., height, 0.), vec3(r, 0.042, r), colour);
                slab.part(
                    vec3(0., height, 0.),
                    vec3(r * 1.216, 0.041, r * 0.627),
                    colour,
                );
                slab.part(
                    vec3(0., height, 0.),
                    vec3(r * 0.627, 0.041, r * 1.216),
                    colour,
                );
            }
            for j in 0..5 {
                let a = j as f32 * 2.39;
                slab.part(
                    vec3(0.129 * a.cos(), 0.158, 0.129 * a.sin()),
                    vec3(0.047, 0.013, 0.043),
                    0xd28836,
                );
            }
            slab.part(vec3(0., 0.182, 0.), vec3(0.113, 0.062, 0.1), 0xc43e36);
            slab.part(
                vec3(-0.023, 0.22, 0.02),
                vec3(0.044, 0.018, 0.046),
                0xf8885a,
            );
        }
        Fibre => {
            for j in 0..13 {
                let a = j as f32 * 2.399;
                let tip = unit(j, 49, 21) * 0.19;
                let mut stem = m.child(
                    vec3(a.cos() * 0.039, -0.118, a.sin() * 0.039),
                    Quat::from_rotation_z(a.sin() * 0.22) * Quat::from_rotation_x(a.cos() * 0.24),
                );
                stem.part(
                    vec3(0., 0.258, 0.),
                    vec3(0.034, 0.61 + tip, 0.037),
                    if j % 3 == 0 { 0xebc86f } else { 0xb79348 },
                );
                stem.part(
                    vec3(0., 0.543 + tip * 0.5, 0.),
                    vec3(0.057, 0.158, 0.067),
                    if j % 3 == 0 { 0xffe99d } else { 0xe8c170 },
                );
                stem.part(
                    vec3(0., 0.624 + tip * 0.5, 0.),
                    vec3(0.031, 0.063, 0.029),
                    0xffefb7,
                );
            }
            for i in 0..3 {
                m.part(
                    vec3(0., 0.13 + i as f32 * 0.032, 0.),
                    vec3(0.22, 0.038, 0.196),
                    if i == 1 { 0xc56d32 } else { 0x82452f },
                );
            }
        }
        Bar => {
            for j in 0..3 {
                let mut strip = m.child(
                    vec3(0.047 * j as f32, 0.17 + j as f32 * 0.074, 0.0),
                    Quat::from_rotation_y(j as f32 * 0.14 - 0.08),
                );
                strip.part(Vec3::ZERO, vec3(0.255, 0.069, 0.552), 0xb65a34);
                strip.part(vec3(0.0, 0.028, 0.), vec3(0.23, 0.043, 0.522), 0xeb9158);
                strip.part(vec3(-0.111, 0.048, 0.), vec3(0.027, 0.009, 0.52), 0xffce81);
                strip.part(vec3(0.0, 0.05, 0.106), vec3(0.125, 0.01, 0.101), 0xb7532c);
                strip.part(vec3(0.0, 0.056, 0.106), vec3(0.082, 0.01, 0.066), 0xfda956);
                for d in [-1., 1.] {
                    strip.part(vec3(0., 0., d * 0.22), vec3(0.261, 0.073, 0.02), 0xf5a767);
                }
            }
        }
        Ribbon => {
            // A little three-ply braid tied to a dark wood spool.
            m.part(vec3(0., 0.12, 0.), vec3(0.138, 0.52, 0.138), 0x69402b);
            for d in [-1., 1.] {
                m.part(
                    vec3(0., 0.297 + d * 0.152, 0.),
                    vec3(0.339, 0.048, 0.329),
                    0x955032,
                );
            }
            for j in 0..18 {
                let a = j as f32 * 0.627;
                let mut strand = m.child(
                    vec3(0., 0.175 + j as f32 * 0.0138, 0.),
                    Quat::from_rotation_y(a),
                );
                strand.part(
                    vec3(0., 0., 0.111),
                    vec3(0.124, 0.134, 0.07),
                    [0xe7a142, 0xfec95e, 0xb56135][j % 3],
                );
            }
            m.paint(
                vec3(-0.173, 0.204, 0.117),
                vec3(0.061, 0.239, 0.05),
                Quat::from_rotation_x(-0.26),
                0xffc64a,
                Air,
            );
            m.part(
                vec3(-0.175, 0.124, 0.133),
                vec3(0.079, 0.067, 0.097),
                0x7d4733,
            );
        }
        Prism => {
            m.part(vec3(0., 0.101, 0.), vec3(0.168, 0.24, 0.167), 0x375058);
            m.part(vec3(0., 0.165, 0.), vec3(0.273, 0.057, 0.27), GOLD);
            m.part(vec3(0., 0.211, 0.), vec3(0.231, 0.05, 0.232), 0xad6336);
            m.flags |= 7;
            let mut shard = m.child(vec3(0., 0.241, 0.), Quat::from_rotation_y(0.23));
            for (i, (r, c)) in [
                (0.219, 0x209eab),
                (0.253, 0x27baa9),
                (0.25, 0x6ce1ce),
                (0.225, 0x84f1d7),
                (0.177, 0x9de8e3),
                (0.129, 0xc1f7e3),
                (0.071, 0xf3ffd9),
            ]
            .into_iter()
            .enumerate()
            {
                let at = vec3(0., i as f32 * 0.052, 0.);
                shard.part(at, vec3(r, 0.055, r), c);
                shard.paint(
                    at,
                    vec3(0.86 * r, 0.054, 1.05 * r),
                    Quat::from_rotation_y(0.77),
                    c,
                    Air,
                );
            }
            shard.part(
                vec3(-0.126, 0.115, 0.096),
                vec3(0.015, 0.139, 0.028),
                0xfffed0,
            );
        }
        Grips => {
            let mut pad = m.child(vec3(-0.02, 0.075, 0.), Quat::from_rotation_y(-0.19));
            pad.part(vec3(0., 0.07, 0.), vec3(0.116, 0.45, 0.117), 0x6a382a);
            for j in 0..5 {
                pad.part(
                    vec3(0., -0.09 + 0.075 * j as f32, 0.),
                    vec3(0.155, 0.029, 0.154),
                    0xb6744c,
                );
            }
            pad.part(vec3(0., 0.255, 0.), vec3(0.368, 0.146, 0.156), 0x1e4950);
            pad.part(vec3(0., 0.244, 0.), vec3(0.394, 0.054, 0.174), GOLD);
            for side in [-1., 1.] {
                let mut leaf = pad.child(
                    vec3(0.111 * side, 0.257, 0.),
                    Quat::from_rotation_z(-0.175 * side),
                );
                leaf.part(vec3(0., 0.121, 0.), vec3(0.129, 0.256, 0.143), 0x49998c);
                leaf.part(vec3(0., 0.28, -0.062), vec3(0.169, 0.115, 0.198), 0x88d6b6);
                leaf.part(vec3(0., 0.28, -0.179), vec3(0.179, 0.148, 0.064), 0x294348);
                leaf.part(vec3(0., 0.103, 0.076), vec3(0.065, 0.068, 0.04), GOLD);
            }
        }
        Air => {}
        plant if plant.sprig() => specimen(&mut m, plant),
        _ => {
            m.paint(
                vec3(0., 0.26, 0.0),
                Vec3::splat(0.64),
                Quat::from_rotation_y(0.22),
                0xffffff,
                k,
            );
        }
    }
}
// Independent torso/forearm, glove and instrument transforms. Coordinates
// are camera space. The end of the sleeve always stays outside the frustum;
// the working end of each tool lands exactly on the line of sight.
const SIZE: f32 = 0.344;
const SOCKET: Vec3 = Vec3::new(-0.028, 0.026, -0.006);
struct Rig {
    grip: Vec3,
    elbow: Vec3,
    shoulder: Vec3,
    rot: Quat,
}
fn tip(k: Kind) -> Vec3 {
    let local = match k {
        Pick => vec3(0., 0.495, -0.489),
        Ax => vec3(0., 0.571, -0.393),
        Spade => vec3(0., 1.010, -0.046),
        Reed => vec3(0., 1.160, -0.156),
        Flute => vec3(0., 0.940, -0.03),
        Air => return vec3(-0.054, 0.023, -0.075),
        Berry | Meal | Fibre | Bar | Ribbon | Prism => vec3(-0.10, 0.39, -0.11),
        _ => vec3(-0.18, 0.4, -0.28),
    };
    SOCKET + local * SIZE
}
fn rig(g: &Game, aspect: f32) -> Rig {
    let p = &g.player;
    let k = gauntlet::model(g);
    let song = k == Flute && g.whistle > 11.45 && !g.keys.left;
    let u = if song || g.motion.cue.is_some() {
        1.
    } else {
        1. - g.swing
    };
    let cycle = (u * std::f32::consts::PI).sin().max(0.);
    let tuck = smooth(u / 0.115) * (1. - smooth((u - 0.115) / 0.19));
    let hit = smooth((u - 0.083) / 0.237) * (1. - smooth((u - 0.47) / 0.46));
    let recoil = smooth((u - 0.44) / 0.19) * (1. - smooth((u - 0.63) / 0.37));
    let switch = smooth(1. - (g.lift * 2. - 1.).abs());
    let bob = p.stride.sin() * p.moving * (0.017 + 0.009 * p.sprint);
    let lag = g.motion.drift;
    let rest_delta = if k == Air {
        vec3(-0.019, 0.016, -0.05)
    } else if k.solid() {
        vec3(0.027, -0.009, -0.07)
    } else {
        Vec3::ZERO
    };
    let breath = (g.time * 1.76).sin() * 0.0058;
    let spread = aspect.clamp(1.05, 3.35);
    let at_rest = vec3(
        0.222 * spread + bob + lag.x + 0.048 * switch,
        -0.254 + breath + bob.abs() - 0.497 * switch + p.land * 0.04 + lag.y - 0.015 * p.sprint,
        -0.707 + p.stride.cos() * p.moving * 0.009,
    ) + rest_delta;
    let fallback = at_rest
        + vec3(
            0.03 * tuck - 0.022 * recoil,
            0.084 * tuck - 0.037 * recoil,
            0.036 * tuck - 0.03 * recoil,
        );
    let neutral = gauntlet::rest(k)
        * Quat::from_rotation_y(-0.21 * tuck - lag.x * 1.6)
        * Quat::from_rotation_z(
            bob * 2. - 0.21 * tuck + 0.16 * recoil + lag.x * 2. - switch * 0.21,
        )
        * Quat::from_rotation_x(0.45 * tuck - 0.29 * recoil + lag.y * 2. + p.sprint * 0.14);
    let impact =
        Quat::from_rotation_y(0.91) * Quat::from_rotation_z(0.45) * Quat::from_rotation_x(0.046);
    let rot = neutral.slerp(impact, hit);
    let tip_offset = impact * tip(k);
    let grip = fallback.lerp(vec3(-tip_offset.x, -tip_offset.y, -0.827), hit);
    let elbow = vec3(
        0.335 * spread + bob - 0.16 * hit,
        -0.375 - 0.044 * cycle - 0.16 * switch,
        -0.283 - 0.077 * hit,
    );
    let shoulder = vec3(0.3 * spread, -0.45, -0.078);
    if g.greeting > 0. && g.swing == 0. && matches!(k, Berry | Ribbon | Air) {
        // Offer the palm from the right without a mining strike or
        // covering the animal at the centre of the frame.
        let t = 1. - g.greeting;
        let f = smooth(t / 0.34) * (1. - smooth((t - 0.51) / 0.49));
        let present = Quat::from_rotation_y(0.38)
            * Quat::from_rotation_z(0.86)
            * Quat::from_rotation_x(-0.49);
        return Rig {
            shoulder,
            grip: grip.lerp(vec3(0.269, -0.165, -0.824), f),
            rot: rot.slerp(present, f),
            elbow: elbow.lerp(vec3(0.413, -0.364, -0.338), f),
        };
    }
    if k == Grips && p.cling > 0.001 && !g.keys.left {
        let lift = p.stride.sin();
        let press = p.stride.cos();
        let reach = vec3(
            0.23 + 0.044 * press,
            -0.188 + lift * 0.134,
            -0.758 + 0.068 * press,
        );
        return Rig {
            shoulder,
            grip: grip.lerp(reach, p.cling),
            elbow: elbow.lerp(vec3(0.473, -0.33 + lift * 0.071, -0.425), p.cling),
            rot: rot.slerp(
                Quat::from_rotation_x(-0.39 + press * 0.41) * Quat::from_rotation_z(-0.214),
                p.cling,
            ),
        };
    }
    if song {
        let t = 13. - g.whistle;
        let f = smooth(t / 0.218) * (1. - smooth((t - 1.08) / 0.462));
        let breath = (t * std::f32::consts::TAU / 0.17).cos() * 0.007;
        // Present the tone holes to the camera. The ivory end reaches the
        // lower centre of frame, not behind the forearm or near clipping plane.
        let axis = vec3(-0.93, -0.21, 0.295).normalize();
        let eye = vec3(-0.21, 0.18, 1.);
        let back = -(eye - axis * axis.dot(eye)).normalize();
        let held = Quat::from_mat3(&glam::Mat3::from_cols(back, axis, back.cross(axis)));
        return Rig {
            shoulder,
            grip: grip.lerp(vec3(0.349, -0.112 + breath, -0.586), f),
            rot: rot.slerp(held, f),
            elbow: elbow.lerp(vec3(0.495, -0.432, -0.314), f),
        };
    }
    gauntlet::gesture(
        g,
        Rig {
            grip,
            elbow,
            shoulder,
            rot,
        },
    )
}
fn sleeve(out: &mut Geometry, rig: &Rig, g: &Game, right: bool) {
    let storm = g.pack.gear[1].kind == Slicker;
    // Anchor shoulder and elbow independently. A light pleat, seam, and two
    // chevrons move with the forearm, not with the rotating grip.
    let Rig {
        grip,
        elbow,
        shoulder,
        ..
    } = *rig;
    let radius = 0.158;
    let upper = shoulder - elbow;
    let up = Quat::from_rotation_arc(Vec3::Z, upper.normalize());
    out.cuboid(
        (shoulder + elbow) * 0.5,
        vec3(0.195, 0.19, upper.length() + 0.048),
        up,
        if storm { 0xa06425 } else { 0x23505a },
        Air,
        GHOST,
    );
    let arm = elbow - grip;
    let length = arm.length();
    let q = Quat::from_rotation_arc(Vec3::Z, arm.normalize());
    let mut m = Joint {
        g: out,
        p: grip,
        q,
        s: 1.,
        flags: GHOST,
    };
    let fore = length - 0.067;
    m.part(
        vec3(0., 0., 0.08 + fore * 0.5),
        vec3(radius, radius - 0.005, fore + 0.025),
        if storm { 0xd89031 } else { 0x25535a },
    );
    m.part(
        vec3(-0.079, 0., 0.13 + fore * 0.47),
        vec3(0.005, 0.008, fore * 0.88),
        if storm { 0xffcd6b } else { 0x618787 },
    );
    m.part(vec3(0., 0.076, 0.19), vec3(0.082, 0.009, 0.137), 0x23474f);
    m.part(vec3(0., 0., 0.073), vec3(0.162, 0.158, 0.097), 0x724426);
    m.part(vec3(0., 0., 0.086), vec3(0.169, 0.161, 0.051), 0xb66d38);
    for z in [0.063, 0.115] {
        m.part(vec3(0., 0., z), vec3(0.171, 0.165, 0.011), 0xf4c26d);
    }
    for z in [0.162, 0.195] {
        for sign in [-1., 1.] {
            m.paint(
                vec3(sign * 0.018, 0.082, z),
                vec3(0.047, 0.004, 0.011),
                Quat::from_rotation_y(0.52 * sign),
                0x94b9a2,
                Air,
            );
        }
    }
    m.part(
        vec3(-0.084, 0.02, 0.092),
        vec3(0.025, 0.055, 0.064),
        0xe2a348,
    );
    m.part(
        vec3(-0.097, 0.02, 0.092),
        vec3(0.005, 0.033, 0.037),
        0x28444c,
    );
    if right {
        gauntlet::cuff(&mut m, g, length);
    }
}

/// The supporting hand is not a second mining tool. It swings out of phase
/// with the working wrist and never borrows its eat, strike or reel cues.
fn supporting(out: &mut Geometry, g: &Game, aspect: f32) {
    let spare = g.pack.gear[crate::wardrobe::LEFT];
    let k = g.support.model(spare.kind);
    if k == Air {
        if spare.empty()
            && g.support.swap_distance().is_none()
            && let Some(t) = g.motion.gathering(g.pack.active().kind)
        {
            gauntlet::pluck(out, g, aspect, t);
        }
        return;
    }
    let v = out.vertices.len();
    let i = out.indices.len();
    let p = &g.player;
    let spread = aspect.clamp(1.05, 3.35);
    let lag = g.motion.drift;
    let bob = p.stride.sin() * p.moving * (0.014 + 0.007 * p.sprint);
    let dip = g.support.swap_distance().map_or(0., |d| smooth(1. - d));
    let rig = Rig {
        grip: vec3(
            0.242 * spread + bob - lag.x,
            -0.275 + bob.abs() + (g.time * 1.76 + 0.22).sin() * 0.0048 - 0.44 * dip
                + p.land * 0.04
                + lag.y
                - 0.012 * p.sprint,
            -0.738 - p.stride.cos() * p.moving * 0.008,
        ) + if k.solid() {
            vec3(0.018, -0.012, -0.064)
        } else {
            Vec3::ZERO
        },
        elbow: vec3(0.345 * spread + bob, -0.395 - 0.162 * dip, -0.298),
        shoulder: vec3(0.315 * spread, -0.46, -0.078),
        rot: gauntlet::rest(k)
            * Quat::from_rotation_z(-bob * 2.0 - lag.x * 2. - dip * 0.17)
            * Quat::from_rotation_x(lag.y * 2. + p.sprint * 0.12),
    };
    sleeve(out, &rig, g, false);
    gauntlet::held(out, g, &rig, k, false);
    out.mirror_wrist(v, i);
    if let Some(distance) = g.support.swap_distance() {
        out.tuck_below(
            v,
            crate::render::rig_lens(aspect),
            1.35 * smooth(distance) - 0.045,
        );
    }
}

pub fn foreground(out: &mut Geometry, g: &Game, aspect: f32) {
    out.clear();
    if g.pane != Pane::Play
        || g.log.aboard
        || g.map_off
        || g.keys.has(winit::keyboard::KeyCode::KeyC)
    {
        return;
    }
    let arm = rig(g, aspect);
    sleeve(out, &arm, g, true);
    gauntlet::held(out, g, &arm, gauntlet::model(g), true);
    if let Some(distance) = g.motion.swap_distance() {
        // A soft ceiling only near the hand-off. Outgoing and incoming
        // geometry pass beneath the lower clip plane for at least one
        // simulation tick on either side of the swap.
        let limit = 1.35 * smooth(distance) - 0.045;
        out.tuck_below(0, crate::render::rig_lens(aspect), limit);
    }
    supporting(out, g, aspect);
}
/// Six little resonances leave the reed in lockstep with the six-note call.
/// They are separate from physical debris so they cannot perturb a save.
fn call_marks(out: &mut Geometry, g: &Game) {
    if g.whistle < 10.95 {
        return;
    }
    let look = g.player.look();
    let side = look.cross(Vec3::Y).normalize_or_zero();
    let up = side.cross(look);
    let at = g.view().local_eye();
    for j in 0..6 {
        let f = j as f32;
        let t = (13. - g.whistle - f * 0.17) / 1.1;
        if !(0.0..1.).contains(&t) {
            continue;
        }
        let a = f * 2.4 + t * 1.5;
        let p = at
            + look * (0.98 + 2.42 * t)
            + side * (0.04 + (0.23 + t * 0.33) * a.cos())
            + up * (-0.26 + t * 0.82 + t * 0.32 * a.sin());
        let d = 0.029 * (t * std::f32::consts::PI).sin();
        let q = Quat::from_rotation_y(-g.player.yaw) * Quat::from_rotation_z(t * 1.5 + f * 0.42);
        out.cuboid(
            p,
            vec3(d, d * 3.2, d),
            q,
            [0xffd77b, 0x99ffe0, 0xffbbd5][j % 3],
            Air,
            15,
        );
        out.cuboid(p, vec3(2.7 * d, d, d), q, 0xfff1bc, Air, 15);
    }
}
pub fn world(out: &mut Geometry, g: &Game) {
    out.clear();
    cutter::scene(out, g);
    orrery::scene(out, g);
    clockwork::scene(out, g);
    carpentry::scene(out, g);
    let t = g.time;
    let view = g.view();
    let region = view.origin;
    let eye = view.local_eye();
    for (p, lift) in g.world.moving_sand() {
        let local = (p - region.as_ivec3()).as_vec3() + vec3(0.5, 0.5 + lift, 0.5);
        out.cuboid(local, Vec3::splat(0.994), Quat::IDENTITY, 0xffffff, Sand, 0);
    }
    call_marks(out, g);
    wilds_art::draw(out, g);
    if let Some(s) = &g.post
        && s.shore == g.world.realm
        && s.at(g.player.p).length_squared() < (g.world.radius as f32 * 16.).powi(2)
        && g.world
            .chunks
            .contains_key(&crate::terrain::key_at(glam::IVec3::from_array(s.feet)))
    {
        let mut pose = s.pose(region);
        if matches!(s.order, crate::leaf::Order::Heel | crate::leaf::Order::Stay) {
            let at = g.player.carry - s.at(g.player.p);
            let dir = vec3(pose.heading.sin(), 0., -pose.heading.cos());
            let facing = at.with_y(0.).normalize_or_zero().dot(dir);
            pose.mood = smooth((3.7 - at.length()) / 2.5) * smooth(facing + 0.12);
        }
        skipper(out, &pose, g.world.realm, Some(s));
    }
    for a in &g.fauna {
        if a.resting {
            continue;
        }
        let mut local = *a;
        local.pos = (local.pos - region) + a.carry;
        local.goal -= region;
        let a = &local;
        match a.style {
            0 => {
                let fade = smooth((10. - eye.distance(a.pos)) * 0.5);
                if fade > 0. && a.pos.y.fract().abs() < 0.05 {
                    wilds_art::footprint(out, g, region, a.pos, 0.294, 0.39 * fade);
                }
                skipper(out, a, g.world.realm, None)
            }
            1 if g.world.realm == Realm::Hollow => lantern_ray(out, a),
            1 => tern(out, a, g.world.realm),
            _ => moth(out, a, g.world.realm, flight_scale(eye.distance(a.pos))),
        }
    }
    for (site, fire) in &g.fires {
        if site[0] != g.world.realm as i32 {
            continue;
        }
        let at = crate::tending::position(site).as_vec3() + vec3(0.5, 1.02, 0.5);
        if at.distance_squared(g.player.p) > 50. * 50. {
            continue;
        }
        let at = at - region;
        if fire.left <= 0. {
            artifact(
                out,
                fire.stock.kind,
                at + Vec3::Y * 0.24,
                Quat::from_rotation_y(t),
                0.38,
                0,
            );
        } else {
            for n in 0..23 {
                let seed = unit(n, site[1], 15);
                let u = (t * (0.39 + seed * 0.85) + seed * 4.).fract();
                let a = seed * 46. + u * 2.7;
                let drift = vec3(a.cos() * 0.13 + u * u * 0.18, u * 1.35, a.sin() * 0.13);
                let size = 0.009 + (1. - u) * 0.035;
                out.cuboid(
                    at + drift,
                    vec3(size, 2.3 * size, size),
                    Quat::from_rotation_z(a),
                    if u < 0.24 {
                        0xffe58b
                    } else if u < 0.71 {
                        0xfa8f37
                    } else {
                        0xac7773
                    },
                    Air,
                    if u < 0.6 { 15 } else { 3 },
                );
            }
        }
    }
    for d in &g.drops {
        let center = (d.pos - region) + d.carry;
        let air = center.floor().as_ivec3() + region.as_ivec3();
        let shade = g
            .world
            .chunks
            .get(&crate::terrain::key_at(air))
            .map_or(0.45, |ch| {
                let roof = i32::from(ch.roof[crate::terrain::Chunk::id(air.x, air.z)]);
                if air.y > roof {
                    1.
                } else {
                    (0.8 - (roof - air.y) as f32 * 0.12).max(0.08)
                }
            });
        let fade = smooth((10. - eye.distance(center)) * 0.5);
        if fade > 0. {
            let height = center.y - center.y.floor();
            wilds_art::footprint(
                out,
                g,
                region,
                center,
                0.245 + height * 0.088,
                0.53 * fade * (1. - height),
            );
        }
        let start = out.vertices.len();
        artifact(
            out,
            d.stack.kind,
            center + Vec3::Y * (t * 3. + d.pos.x).sin() * 0.048,
            Quat::from_rotation_y(t * 1.82),
            0.39,
            0,
        );
        for v in &mut out.vertices[start..] {
            v.pickup(shade);
        }
    }
    for m in &g.dust {
        let size = m.size * (1. - m.age / m.life).sqrt();
        out.cuboid(
            (m.pos - region) + m.carry,
            Vec3::splat(size),
            Quat::from_rotation_x(m.age * 8.) * Quat::from_rotation_y(m.age * 5.),
            m.colour,
            Air,
            2,
        );
    }
    if let Some((pos, n, age)) = g.impact {
        let t = age / 0.125;
        let u = if n.y.abs() > 0.5 {
            Vec3::X
        } else {
            n.cross(Vec3::Y)
        };
        let v = u.cross(n);
        let at = pos - region + n * 0.024;
        for i in 0..7 {
            let a = i as f32 * std::f32::consts::TAU / 7. + 0.27;
            let dir = u * a.cos() + v * a.sin();
            let size = 0.026 * (1. - t);
            let d = (0.07 + t * 0.22) * (0.8 + 0.38 * unit(i, 2, 22));
            let q = Quat::from_rotation_arc(Vec3::X, dir);
            out.cuboid(
                at + dir * d + n * 0.09 * t,
                vec3(size * 3.1, size * 0.65, size * 0.68),
                q,
                if i % 3 == 0 { 0xffb03a } else { 0xffe6a3 },
                Air,
                15,
            );
        }
    }
    let at = g.player.p;
    let p = g.view();
    let night = (0.32 - p.sun().y).max(0.);
    // Filaments orbit the landing in each world.
    let center = g.world.gate().as_vec3() - region + vec3(0.5, 1.9, 0.5);
    for n in 0..28 {
        let tau = n as f32 * 2.39 + t * (0.21 + unit(n, 9, 16) * 0.4);
        let s = if g.near_bell() { 0.047 } else { 0.022 };
        let r = 0.78 + (n as f32 * 0.42).sin() * 0.4;
        let pos = center
            + vec3(
                tau.cos() * r,
                (tau * 1.17).sin() * 1.47,
                tau.sin() * r * 0.65,
            );
        out.cuboid(
            pos,
            Vec3::splat(s),
            Quat::from_rotation_y(tau),
            g.world.realm.gem().color(),
            Air,
            14,
        );
    }
    for i in 0..117 {
        let u = unit(i, 2, 7);
        let pos = at.floor() - region
            + vec3(
                (u * 30. + t * 0.42 - at.x.floor()).rem_euclid(30.) - 15.,
                unit(i, 3, 7) * 7. - 1.9 + (t * 0.385 + u * 42.).sin() * 0.76,
                (unit(i, 4, 7) * 30. - at.z.floor()).rem_euclid(30.) - 15.,
            );
        let colour = match g.world.realm {
            Realm::Orchard => 0xfcbee4,
            Realm::Hollow => 0x77edda,
            _ => {
                if night > 0.27 {
                    0xffd06a
                } else {
                    0xffeda4
                }
            }
        };
        let size = 0.009 + u * 0.012 + night * 0.009;
        out.cuboid(
            pos,
            Vec3::splat(size),
            Quat::from_rotation_y(t),
            colour,
            Air,
            15,
        );
    }
    if g.pane == Pane::Play
        && !g.map_off
        && g.show_target()
        && (!g.has_reel() || g.keys.left)
        && (g.keys.left
            || g.keys.right
            || matches!(g.offer(), None | Some(crate::leaf::Offer::Send(_))))
        && let Some(hit) = g.focus
    {
        let (at, extent) = crate::terrain::local_box(hit.p, hit.k, region.as_ivec3());
        let line = 0.006 + hit.dist * 0.001;
        let col = if g.progress > 0.02 {
            0xffc25f
        } else {
            0xe2f3dd
        };
        for d in [-1., 1.] {
            for e in [-1., 1.] {
                for axis in 0..3 {
                    let mut size = Vec3::splat(line);
                    size[axis] = extent[axis] * 2. + 0.01;
                    let mut offset = Vec3::ZERO;
                    offset[(axis + 1) % 3] = d * (extent[(axis + 1) % 3] + 0.004);
                    offset[(axis + 2) % 3] = e * (extent[(axis + 2) % 3] + 0.004);
                    out.cuboid(at + offset, size, Quat::IDENTITY, col, Air, 8);
                }
            }
        }
        if g.progress > 0. && !hit.k.sprig() {
            let n = hit.normal.as_vec3();
            let u = if n.y.abs() > 0.5 {
                Vec3::X
            } else {
                n.cross(Vec3::Y)
            };
            let v = u.cross(n);
            let mut last = at + n * 0.506;
            for i in 0..(g.progress * 32.) as i32 {
                let a = (i / 5) as f32 * 2.36 + unit(i, 6, 9) * 0.8;
                if i % 5 == 0 {
                    last = at + n * 0.506;
                }
                let next = last + (u * a.cos() + v * a.sin()) * 0.085;
                let q = Quat::from_rotation_arc(Vec3::X, (next - last).normalize());
                out.cuboid(
                    (last + next) * 0.5,
                    vec3(0.09, 0.013, 0.013),
                    q,
                    0x44332e,
                    Air,
                    0,
                );
                last = next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pack::Stack, terrain::SEED};
    #[test]
    fn pollinators_do_not_fill_the_lens_or_pop_as_they_cross_it() {
        let mut last = 0.;
        for mm in 0..=2000 {
            let r = mm as f32 * 0.001;
            let s = flight_scale(r);
            assert!(s >= last && s - last < 0.001);
            // The full projected wingspan stays under about 14 degrees.
            assert!(s * 0.56 <= r * 0.25);
            if mm <= 180 {
                assert_eq!(s, 0.)
            }
            if mm >= 1621 {
                assert_eq!(s, 0.62)
            }
            last = s;
        }
    }

    #[test]
    fn immediate_wheel_retarget_preserves_the_visible_grip_at_every_tick() {
        let mut g = Game::prepared(SEED);
        for aspect in [1.05, 16. / 9., 21. / 9., 32. / 9.] {
            for n in 1..30 {
                g.motion.reset();
                g.lift = 0.;
                g.pack.selected = 0;
                g.select(1);
                for _ in 0..n {
                    g.motion.step(1. / 120., false, 0.);
                    g.lift = (g.lift - crate::hold::EQUIP_RATE / 120.).max(0.);
                }
                let this = rig(&g, aspect);
                let model = gauntlet::model(&g);
                let old = g.lift;
                g.select(3);
                let next = rig(&g, aspect);
                assert_eq!(g.pack.active().kind, Boards);
                assert_eq!(gauntlet::model(&g), model, "sample {n}, lift {old}");
                assert!(
                    this.grip.distance(next.grip) < 1e-5,
                    "teleport at {n}, lift {old}"
                );
                assert!(this.elbow.distance(next.elbow) < 1e-5);
                assert!(this.rot.dot(next.rot).abs() > 0.99999);
            }
        }
    }
    #[test]
    fn working_tip_meets_reticle_and_sleeve_extends_below_screen() {
        let mut game = Game::new(SEED, false);
        for aspect in [1.05, 4. / 3., 16. / 9., 21. / 9., 32. / 9.] {
            for k in [Pick, Ax, Spade, Air, Reed, Boards] {
                game.pack.slots[0] = Stack::new(k, 1);
                for i in 0..=100 {
                    game.swing = 1. - i as f32 / 100.;
                    let p = rig(&game, aspect);
                    let tip = p.grip + p.rot * tip(k);
                    let h = -tip.z * (29f32.to_radians()).tan();
                    assert!(
                        tip.x.abs() < h * aspect && tip.y.abs() < h,
                        "tip out of frame at {i} for {k:?} on {aspect}: {tip}"
                    );
                    if (32..=43).contains(&i) {
                        assert!(tip.truncate().length() < 0.0001);
                    }
                    assert!(
                        p.elbow.y + 0.12 < (p.elbow.z - 0.1) * 29f32.to_radians().tan(),
                        "sleeve cutoff"
                    );
                }
            }
        }
    }
    #[test]
    fn offering_a_berry_is_not_a_strike_on_the_crosshair() {
        let mut g = Game::new(SEED, false);
        for k in [Air, Berry, Ribbon] {
            g.pack.slots[0] = if k == Air {
                Stack::default()
            } else {
                Stack::new(k, 1)
            };
            for aspect in [1.05, 16. / 9., 2.4] {
                for step in 0..=60 {
                    g.greeting = step as f32 / 60.;
                    let hand = rig(&g, aspect);
                    let end = hand.grip + hand.rot * tip(k);
                    assert!(
                        end.x > 0.09 && hand.elbow.y < -0.34 && hand.grip.z < -0.66,
                        "{k:?} {step}: {end:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn flute_rises_to_the_mouth_and_returns_after_six_notes() {
        let mut g = Game::new(SEED, false);
        g.pack.slots[0] = Stack::new(Flute, 1);
        let rest = rig(&g, 16. / 9.);
        for seconds in [0.22, 0.48, 0.72, 1.02] {
            g.whistle = 13. - seconds;
            let pose = rig(&g, 16. / 9.);
            let end = pose.grip + pose.rot * tip(Flute);
            assert!(
                end.z < -0.38 && end.x.abs() < 0.057 && end.y < -0.137,
                "{end}"
            );
            let height = -end.z * (29f32.to_radians()).tan();
            assert!(end.y.abs() < height && pose.grip.x / pose.grip.z < end.x / end.z);
            assert!((pose.rot * Vec3::NEG_X).z > 0.75);
        }
        g.whistle = 11.;
        assert_eq!(rig(&g, 16. / 9.).grip, rest.grip);
    }
    #[test]
    fn contact_sound_and_flash_are_on_the_same_tick() {
        use crate::sim::Cue;
        let mut g = Game::prepared(SEED);
        let p = glam::ivec3(0, 17, 3);
        assert!(g.world.edit(p, Amber));
        g.player.face(p.as_vec3() + Vec3::splat(0.5));
        g.aim();
        assert_eq!(g.focus.unwrap().k, Amber);
        g.click(true, true);
        let mut contacts = Vec::new();
        for _ in 0..64 {
            g.tick(crate::sim::STEP);
            for cue in std::mem::take(&mut g.cues) {
                if matches!(cue, Cue::Break | Cue::Chisel) {
                    let p = rig(&g, 16. / 9.);
                    assert!((p.grip + p.rot * tip(Pick)).truncate().length() < 0.0001);
                    assert_eq!(g.impact.unwrap().2, 0.);
                    contacts.push(cue);
                }
            }
            if contacts.last() == Some(&Cue::Break) {
                break;
            }
        }
        assert_eq!(contacts, [Cue::Chisel, Cue::Break]);
    }
}

// Regression: projection must cover BOTH poses of the swap, including a
// complete tick on either side. Checking only the joint or the tool tip
// misses the upper corners of full cubes and the end of long instruments.
#[cfg(test)]
mod exchange_checks {
    use super::*;
    use crate::{catalogue::ALL, pack::Stack, sim::STEP, terrain::SEED};
    use winit::keyboard::KeyCode::*;

    #[test]
    fn grip_exchange_clears_the_actual_lens_for_the_whole_pack() {
        let mut g = Game::new(SEED, false);
        let mut mesh = Geometry::default();
        let mut worst = (f32::NEG_INFINITY, Air, 0, 0, 0.);
        let mut views = 0;
        let mut by_pose = [(f32::NEG_INFINITY, Air); 6];
        for &kind in ALL {
            g.pack.slots[0] = Stack::new(kind, 1);
            for (pose, (stride, sprint, land, drift, extra)) in [
                (0., 0., 0., [0., 0.], false),
                (0.25, 1., 1., [0., 0.025], false),
                (0.75, 0., 1., [0., 0.025], false),
                (0.5, 0., 1., [-0.025, 0.], false),
                (0.125, 1., 1., [0.015, 0.020], false),
                (0.625, 0., 1., [-0.015, 0.020], true),
            ]
            .into_iter()
            .enumerate()
            {
                g.player.moving = if pose == 0 { 0. } else { 1. };
                g.player.sprint = sprint;
                g.player.stride = stride * std::f32::consts::TAU;
                g.player.land = land;
                g.player.cling = if extra { 1. } else { 0. };
                g.whistle = if extra { 12.5 } else { 0. };
                g.greeting = if extra { 0.6 } else { 0. };
                g.time = std::f32::consts::FRAC_PI_2 / 1.76;
                for aspect in [1.05, 16. / 9., 32. / 9.] {
                    let lens = crate::render::rig_lens(aspect);
                    for tick in 14..=16 {
                        g.motion = Default::default();
                        g.motion.exchange(kind);
                        g.motion.step(tick as f32 * STEP, false, 0.);
                        g.motion.drift = glam::Vec2::from(drift);
                        g.lift = 1. - tick as f32 * STEP * crate::hold::EQUIP_RATE;
                        foreground(&mut mesh, &g, aspect);
                        assert!(!mesh.vertices.is_empty());
                        // A vertex within the lower clip half-space can
                        // contribute to an otherwise out-of-frame triangle.
                        for v in &mesh.vertices {
                            let p = Vec3::from(v.coordinates());
                            let projected = lens * p.extend(1.);
                            let margin = projected.y + projected.w;
                            assert!(margin.is_finite());
                            if margin > by_pose[pose].0 {
                                by_pose[pose] = (margin, kind);
                            }
                            if margin > worst.0 {
                                worst = (margin, kind, pose, tick, aspect);
                            }
                        }
                        views += 1;
                    }
                }
            }
        }
        eprintln!(
            "Projected {views} live meshes. Profile extrema: {by_pose:?}. Least clearance (y+w, kind, pose, tick, aspect): {worst:?}"
        );
        assert!(
            worst.0 < -0.003,
            "handoff breaks the lower clip plane: {worst:?}"
        );
    }

    #[test]
    #[ignore = "matched Metal foreground on/off, no window or player data"]
    fn grip_exchange_from_boards_to_lamp_has_a_clean_visual_gap() -> anyhow::Result<()> {
        use crate::proof;
        let mut c = proof::memory(1280, 720)?;
        let frame = c.r.picture();
        let view = frame.create_view(&Default::default());
        let mut arm = Geometry::default();
        let empty = Geometry::default();
        let mut actors = Geometry::default();
        let mut failures = Vec::new();
        let dir = std::env::var_os("CAIRNCURRENT_GRIP_DIR").map(std::path::PathBuf::from);
        if let Some(dir) = &dir {
            std::fs::create_dir(dir)?;
        }
        c.physical_key(KeyB, true);
        c.physical_key(KeyB, false);
        c.update(STEP);
        assert!(c.g.creative && c.g.pane == Pane::Play);
        // Load the game's real fonts/atlas once before the paired passes.
        c.draw(&view);
        c.r.wait()?;
        for walk in [false, true] {
            c.physical_key(Digit4, true);
            c.physical_key(Digit4, false);
            for _ in 0..34 {
                c.update(STEP);
            }
            assert_eq!(c.g.pack.active().kind, Boards);
            if walk {
                c.physical_key(KeyW, true);
                for _ in 0..5 {
                    c.update(STEP);
                }
            }
            proof::prewarm(&mut c);
            c.scroll(-1.);
            assert_eq!(c.g.pack.active().kind, Lamp);
            let mut deltas = Vec::new();
            for tick in 0..=30 {
                if tick > 0 {
                    c.update(STEP);
                }
                foreground(&mut arm, &c.g, 1280. / 720.);
                assert!(!arm.vertices.is_empty());
                world(&mut actors, &c.g);
                let pose = c.g.view();
                let mut draw = |gear: &Geometry| {
                    let hud = egui::FullOutput {
                        pixels_per_point: 1.,
                        ..Default::default()
                    };
                    c.r.draw(&view, &mut c.g.world, pose, &actors, gear, hud);
                    c.r.pixels(&frame)
                };
                let bare = draw(&empty)?;
                let shown = draw(&arm)?;
                let repeat = draw(&empty)?;
                assert!(bare == repeat, "unstable background {walk} / {tick}");
                let n = bare
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(shown.as_chunks::<4>().0)
                    .filter(|(a, b)| (0..3).any(|j| a[j].abs_diff(b[j]) > 12))
                    .count();
                deltas.push(n);
                if (14..=16).contains(&tick) && shown != bare {
                    failures.push((walk, tick, n));
                }
                if let Some(dir) = &dir {
                    crate::render::png(
                        &dir.join(format!(
                            "{}-{tick:02}.png",
                            if walk { "walk" } else { "stand" }
                        )),
                        1280,
                        720,
                        &shown,
                    )?;
                }
            }
            eprintln!("Projected held pixels, moving={walk}: {deltas:?}");
            assert!(deltas[0] > 5000 && deltas[30] > 5000);
            assert!(
                deltas[..=15].windows(2).all(|p| p[0] >= p[1]),
                "incoming flash"
            );
            assert!(
                deltas[15..].windows(2).all(|p| p[0] <= p[1]),
                "outgoing flash"
            );
            c.physical_key(KeyW, false);
        }
        assert!(failures.is_empty(), "visible swap on Metal: {failures:?}");
        Ok(())
    }
}
