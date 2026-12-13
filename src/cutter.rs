//! The folding skiff. All moving parts are built in a local, right-handed
//! frame: bows toward -Z, starboard +X. The four singing spar buoys have
//! distinct caps and signal knots, so colour isn't their only identifier.
use super::*;
use crate::{
    pilotage::{BUOYS, LEVEL, PIGMENTS, horizontal, planar, wind},
    terrain::TOWER,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const TEAL: u32 = 0x13646a;
const DEEP: u32 = 0x143540;
const PINE: u32 = 0xcc894e;
const DARK: u32 = 0x6a3928;
const SEAM: u32 = 0xad5739;
const RED: u32 = 0xe65332;
const WHITE: u32 = 0xffebbe;
const ROPE: u32 = 0xc49b68;

impl Joint<'_> {
    pub(super) fn spar(&mut self, a: Vec3, b: Vec3, width: f32, color: u32) {
        let dir = b - a;
        if dir.length_squared() < 0.0000001 {
            return;
        }
        self.paint(
            (a + b) * 0.5,
            vec3(width, dir.length() + width * 0.42, width),
            Quat::from_rotation_arc(Vec3::Y, dir.normalize()),
            color,
            Air,
        );
    }
    pub(super) fn lit(&mut self, p: Vec3, size: Vec3, color: u32, amount: u8) {
        let old = self.flags;
        self.flags |= amount;
        self.part(p, size, color);
        self.flags = old;
    }
}
pub(super) fn folded(m: &mut Joint<'_>) {
    let mut m = m.child(vec3(-0.035, 0.16, 0.), Quat::from_rotation_y(-0.58));
    for n in 0..7 {
        let t = n as f32;
        let x = (t - 3.) * 0.106;
        let edge = if n == 0 || n == 6 { 0.10 } else { 0.0 };
        let beam = 0.40 - x.abs() * 0.58;
        m.part(
            vec3(x, 0.01 + edge, 0.),
            vec3(0.107, 0.205, beam),
            if n == 0 || n == 6 { DARK } else { TEAL },
        );
        m.part(
            vec3(x, 0.11 + edge, 0.),
            vec3(0.107, 0.046, beam + 0.018),
            GOLD,
        );
        if n > 0 && n < 6 {
            m.part(
                vec3(x, 0.155, 0.01),
                vec3(0.106, 0.06, beam - 0.035),
                if n % 2 == 0 { PINE } else { SEAM },
            );
        }
    }
    m.spar(
        vec3(0.29, 0.21, -0.105),
        vec3(-0.31, 0.35, -0.11),
        0.042,
        DARK,
    );
    m.spar(vec3(-0.268, 0.26, 0.), vec3(0.275, 0.26, 0.), 0.147, WHITE);
    for x in [-0.185, 0.14] {
        m.part(vec3(x, 0.253, 0.), vec3(0.05, 0.178, 0.165), RED);
    }
}
fn hull(m: &mut Joint<'_>, rudder: f32) {
    let stations = [
        (0.135, 0.16),
        (0.27, 0.105),
        (0.4, 0.055),
        (0.505, 0.02),
        (0.565, 0.002),
        (0.59, 0.0),
        (0.595, 0.0),
        (0.574, 0.018),
        (0.53, 0.04),
        (0.46, 0.065),
        (0.39, 0.085),
    ];
    for (i, (beam, rise)) in stations.into_iter().enumerate() {
        let z = i as f32 * 0.205 - 1.025;
        m.part(
            vec3(0., -0.08 + rise, z),
            vec3(beam * 1.72, 0.294, 0.206),
            DEEP,
        );
        m.part(
            vec3(0., 0.11 + rise, z),
            vec3(beam * 2., 0.185, 0.207),
            if i % 3 == 0 { 0x155561 } else { TEAL },
        );
        m.part(
            vec3(0., 0.218 + rise, z),
            vec3(beam * 1.78, 0.057, 0.198),
            [PINE, 0xe29d5b, 0xeca762, 0xba7945][i % 4],
        );
        for s in [-1., 1.] {
            let at = s * (beam - 0.035);
            let edge = s * (beam + 0.01);
            m.part(
                vec3(at, 0.265 + rise, z),
                vec3(0.102, 0.15, 0.206),
                if i % 2 == 0 { DARK } else { 0x7f4230 },
            );
            m.part(
                vec3(at, 0.344 + rise, z),
                vec3(0.128, 0.051, 0.208),
                if i % 2 == 0 { PINE } else { 0xd78043 },
            );
            m.part(vec3(edge, 0.197 + rise, z), vec3(0.031, 0.041, 0.201), MILK);
            m.part(vec3(at, 0.374 + rise, z), vec3(0.03, 0.017, 0.031), GOLD);
        }
    }
    for (z, y) in [(0.29, 0.343), (-0.39, 0.359), (0.81, 0.419)] {
        m.part(
            vec3(0., y, z),
            vec3(if z > 0.7 { 0.941 } else { 1.05 }, 0.08, 0.165),
            PINE,
        );
        m.part(vec3(0., y + 0.035, z), vec3(0.8, 0.026, 0.148), 0xe5a25e);
    }
    for (z, w) in [(-1.093, 0.24), (1.046, 0.788)] {
        let y = if z > 0. { 0.349 } else { 0.5 };
        m.part(vec3(0., y, z), vec3(w, 0.20, 0.129), TEAL);
        m.part(vec3(0., y + 0.11, z), vec3(w + 0.03, 0.032, 0.141), GOLD);
    }
    {
        let mut r = m.child(vec3(0., 0.249, 1.109), Quat::from_rotation_y(rudder * 1.85));
        r.part(vec3(0., 0.0, 0.07), vec3(0.085, 0.82, 0.16), DARK);
        r.part(vec3(0., -0.214, 0.196), vec3(0.069, 0.409, 0.15), TEAL);
        r.spar(vec3(0., 0.346, 0.051), vec3(0.219, 0.4, -0.86), 0.059, DARK);
        r.spar(
            vec3(0.177, 0.39, -0.74),
            vec3(0.243, 0.4, -0.96),
            0.075,
            GOLD,
        );
    }
    m.spar(vec3(0., 0.374, -0.953), vec3(0., 0.725, -1.34), 0.091, DARK);
    m.lit(
        vec3(0., 0.764, -1.32),
        vec3(0.117, 0.138, 0.136),
        0xffc448,
        13,
    );
    m.part(vec3(0., 0.853, -1.32), vec3(0.157, 0.044, 0.157), TEAL);
    for side in [-1., 1.] {
        let mut o = m.child(
            vec3(side * 0.59, 0.372, 0.03),
            Quat::from_rotation_z(side * 0.13),
        );
        o.part(Vec3::ZERO, vec3(0.068, 0.072, 1.273), ROPE);
        o.part(vec3(0., 0., 0.56), vec3(0.085, 0.195, 0.30), 0xaf6235);
        for z in [-0.4, 0.225] {
            o.part(vec3(0., 0., z), vec3(0.094, 0.112, 0.053), INK);
        }
    }
    // A coil just astern, plus two seams of copper caulking.
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2;
        m.paint(
            vec3(-0.184 + 0.096 * a.cos(), 0.483, 0.812 + 0.096 * a.sin()),
            vec3(0.053, 0.047, 0.207),
            Quat::from_rotation_y(-a),
            ROPE,
            Air,
        );
    }
}
fn helmsman(m: &mut Joint<'_>, bank: f32, t: f32) {
    let mut sailor = m.child(
        vec3(-0.075, 0.405, 0.324),
        Quat::from_rotation_z(bank * 0.52),
    );
    let m = &mut sailor;
    for s in [-1., 1.] {
        m.part(
            vec3(s * 0.091, 0.052, -0.15),
            vec3(0.144, 0.143, 0.374),
            INK,
        );
        m.part(
            vec3(s * 0.115, -0.018, -0.324),
            vec3(0.144, 0.149, 0.206),
            DARK,
        );
    }
    m.part(vec3(0., 0.272, 0.), vec3(0.389, 0.451, 0.27), TEAL);
    m.part(vec3(0., 0.119, 0.0), vec3(0.392, 0.072, 0.272), DEEP);
    m.part(vec3(0., 0.409, 0.), vec3(0.444, 0.143, 0.302), 0x198286);
    m.part(vec3(0., 0.475, 0.), vec3(0.38, 0.083, 0.32), RED);
    m.part(vec3(0.02, 0.346, 0.155), vec3(0.2, 0.181, 0.036), PINE);
    m.part(vec3(0.021, 0.386, 0.18), vec3(0.127, 0.032, 0.029), GOLD);
    for s in [-1., 1.] {
        let hand = if s > 0. {
            vec3(0.296, 0.281, -0.179)
        } else {
            vec3(-0.337, 0.109, -0.21)
        };
        let elbow = vec3(0.242 * s, 0.21, 0.019);
        m.spar(vec3(0.196 * s, 0.4, 0.021), elbow, 0.127, TEAL);
        m.spar(elbow, hand, 0.116, 0x1e9292);
        m.part(hand, Vec3::splat(0.132), 0xcc7745);
    }
    {
        let mut h = m.child(
            vec3(0., 0.654, 0.),
            Quat::from_rotation_y(-0.15 * (t * 1.54).sin() - bank * 1.16),
        );
        h.part(Vec3::ZERO, vec3(0.32, 0.334, 0.319), 0xbd6e44);
        h.part(vec3(0., 0.027, 0.073), vec3(0.341, 0.313, 0.22), 0x542a24);
        for s in [-1., 1.] {
            h.part(vec3(s * 0.076, 0., -0.163), vec3(0.038, 0.062, 0.025), INK);
            h.part(
                vec3(s * 0.159, 0.043, -0.055),
                vec3(0.047, 0.149, 0.077),
                DARK,
            );
        }
        h.part(vec3(0., 0.153, -0.014), vec3(0.461, 0.054, 0.417), 0x9a431f);
        h.part(vec3(0., 0.206, 0.), vec3(0.36, 0.129, 0.332), GOLD);
        h.part(vec3(0., 0.168, 0.), vec3(0.365, 0.04, 0.339), RED);
        h.part(
            vec3(0.026, 0.281, 0.017),
            vec3(0.222, 0.043, 0.20),
            0xeb8d30,
        );
    }
    let mut a = vec3(-0.102, 0.477, 0.147);
    for i in 1..=6 {
        let d = i as f32;
        let b = vec3(
            -0.102 - 0.011 * d + bank * 1.2 * d * 0.15,
            0.477 + 0.035 * (t * 11. - d * 0.82).sin() - 0.007 * d,
            0.147 + 0.091 * d,
        );
        m.spar(a, b, 0.072, if i == 5 { GOLD } else { RED });
        a = b;
    }
}
fn canvas(m: &mut Joint<'_>, g: &Game) {
    let t = g.time;
    let tack = wind(t).dot(horizontal(g.log.heading + FRAC_PI_2));
    let angle = 0.38 + 0.29 * tack + 0.031 * (3. * t).sin();
    let mast = vec3(0.297, 0.272, -0.449);
    let mut s = m.child(mast, Quat::from_rotation_z(-0.042));
    s.spar(Vec3::ZERO, vec3(0., 2.74, 0.), 0.068, DARK);
    s.spar(vec3(0., 2.658, 0.), vec3(-0.28, 0.074, -0.632), 0.017, ROPE);
    s.spar(vec3(0., 2.52, 0.), vec3(0.036, 0.103, 1.245), 0.017, ROPE);
    for i in [0.19, 0.284, 0.89, 2.4, 2.64] {
        s.part(vec3(0., i, 0.), vec3(0.083, 0.047, 0.081), GOLD);
    }
    // The clew moves out as pressure rises. Consecutive courses
    // are bowed, with two pigments woven into the canvas.
    {
        let luff = 1.945 * (0.27 + 0.73 * g.wake.sail);
        let mut l = s.child(vec3(0.028, 0.673, 0.0), Quat::from_rotation_y(-angle));
        let breadth = 1.241 * (0.51 + 0.49 * g.wake.sail);
        let spar = vec3(breadth, -0.024, 0.019);
        l.spar(Vec3::ZERO, spar, 0.046, SEAM);
        l.spar(spar, vec3(0., luff, 0.015), 0.026, ROPE);
        for i in 0..18 {
            let u = (i as f32 + 0.5) / 18.;
            let h = luff / 18.;
            let w = breadth * (1. - u);
            let f = 0.51 + 0.49 * g.wake.sail;
            let flutter = 0.025 * (t * 7.6 - u * 3.).sin() * (1. - g.wake.sail);
            let arc = 0.168 * w * f + flutter;
            for j in 0..3 {
                let v0 = j as f32 / 3.;
                let v1 = (j + 1) as f32 / 3.;
                let edge = |v: f32| vec3(0.014 + w * v, u * luff, -arc * (PI * v).sin());
                let (a, b) = (edge(v0), edge(v1));
                let shade = match (i, j) {
                    (0 | 1 | 11 | 12, _) => RED,
                    (8 | 9, 0..=1) | (6 | 7, 1) => TEAL,
                    (2 | 13 | 16 | 17, _) => GOLD,
                    (_, 0) => 0xffd597,
                    (_, 1) => WHITE,
                    _ => 0xeec092,
                };
                l.paint(
                    (a + b) * 0.5,
                    vec3(a.distance(b) + 0.01, h + 0.009, 0.035),
                    Quat::from_rotation_y((a.z - b.z).atan2(b.x - a.x)),
                    shade,
                    Air,
                );
            }
        }
        for y in [0., luff * 0.33, luff * 0.66, luff] {
            l.part(vec3(-0.037, y, 0.), vec3(0.099, 0.028, 0.091), MILK);
        }
    }
    let mut root = vec3(0., 2.71, 0.);
    for n in 0..7 {
        let d = (n + 1) as f32 * 0.1;
        let next = vec3(
            0.21 * d * tack + 0.042 * (t * 9. - d * 5.).sin(),
            2.71 + 0.06 * (t * 7. - d * 6.).cos(),
            d,
        );
        s.spar(root, next, 0.083, if n == 4 { GOLD } else { RED });
        root = next;
    }
}

fn seamark(out: &mut Geometry, g: &Game, i: usize) {
    let t = g.time;
    let at = BUOYS[i];
    let d = planar(g.player.p).distance(at);
    if d > 122. {
        return;
    }
    let lit = g.log.lit(i);
    let echo = if i == g.wake.source {
        g.wake.echo * 0.5
    } else {
        0.
    };
    let phase = t * 2.7 + at.x + at.y;
    let bob = phase.sin() * 0.07 + echo * (t * 12.).cos() * 0.081;
    let a = at + g.wake.drift[i];
    let c = PIGMENTS[i];
    let mut m = Joint {
        g: out,
        p: vec3(a.x, LEVEL + bob, a.y),
        q: Quat::from_rotation_x((phase + 1.).cos() * 0.084)
            * Quat::from_rotation_z(phase.sin() * 0.07 + echo * 0.177 * (t * 8.).cos()),
        s: 1.,
        flags: 0,
    };
    m.part(Vec3::ZERO, vec3(0.713, 0.28, 0.715), DEEP);
    m.part(vec3(0., 0.169, 0.), vec3(0.748, 0.141, 0.748), c);
    m.part(vec3(0., 0.265, 0.), vec3(0.502, 0.088, 0.502), WHITE);
    m.part(vec3(0., 0.556, 0.), vec3(0.156, 0.669, 0.156), DARK);
    for j in 0..=i {
        m.part(
            vec3(0., 0.372 + 0.107 * j as f32, 0.),
            vec3(0.195, 0.072, 0.191),
            c,
        );
    }
    for j in 0..4 {
        let mut f = m.child(Vec3::ZERO, Quat::from_rotation_y(j as f32 * FRAC_PI_2));
        f.spar(
            vec3(0.303, 0.241, 0.011),
            vec3(0.065, 0.854, 0.011),
            0.033,
            ROPE,
        );
        f.part(vec3(0.32, 0.08, 0.23), vec3(0.19, 0.254, 0.101), DARK);
        f.part(vec3(0.331, 0.139, 0.23), vec3(0.188, 0.055, 0.105), TEAL);
    }
    let pulse = (phase * 1.12).sin() * 0.5 + 0.5;
    m.part(vec3(0., 0.865, 0.), vec3(0.54, 0.107, 0.54), DEEP);
    m.lit(
        vec3(0., 1.092, 0.),
        vec3(0.327, 0.394, 0.326),
        if lit { 0xffedac } else { c },
        if lit { 15 } else { (4. + pulse * 6.) as u8 },
    );
    m.part(vec3(0., 1.308, 0.), vec3(0.52, 0.064, 0.52), DARK);
    m.part(vec3(0., 1.402, 0.), vec3(0.363, 0.147, 0.36), c);
    for s in [-1., 1.] {
        for z in [-1., 1.] {
            m.part(
                vec3(s * 0.183, 1.08, z * 0.183),
                vec3(0.031, 0.431, 0.031),
                INK,
            );
        }
    }
    match i {
        0 => {
            for j in 0..4 {
                let w = 0.321 - 0.08 * j as f32;
                m.part(vec3(0., 1.523 + j as f32 * 0.094, 0.), vec3(w, 0.101, w), c);
            }
        }
        1 => {
            for s in [-1., 1.] {
                m.spar(vec3(0., 1.49, 0.), vec3(0.199 * s, 1.911, 0.), 0.082, c);
            }
        }
        2 => {
            m.paint(
                vec3(0., 1.686, 0.),
                vec3(0.281, 0.281, 0.281),
                Quat::from_rotation_z(0.785),
                c,
                Air,
            );
        }
        _ => {
            m.part(vec3(0., 1.676, 0.), vec3(0.065, 0.473, 0.066), c);
            m.part(vec3(0., 1.714, 0.), vec3(0.449, 0.063, 0.071), c);
        }
    }
    if d < 29. {
        for j in 0..16 {
            let a = TAU * j as f32 / 16. + phase * 0.079;
            let r = 0.584 + 0.069 * (phase + a).cos();
            let y = 0.031 + 0.045 * (2. * a + phase).sin() - bob;
            m.lit(
                vec3(a.cos() * r, y, a.sin() * r),
                vec3(0.083, 0.013, 0.043),
                0xd6efe0,
                4,
            );
        }
    }
    if echo > 0. {
        for j in 0..35 {
            let u = j as f32 / 35.;
            let a = TAU * u + t;
            let r = 0.388 + (1. - echo) * 1.92;
            let v = vec3(r * a.cos(), 1.08 + (1. - echo) * (1. + 2. * u), r * a.sin());
            m.lit(
                v,
                Vec3::splat(0.092 * echo + 0.007),
                if j % 3 == 0 { MILK } else { c },
                15,
            );
        }
    }
}
fn beam(out: &mut Geometry, g: &Game) {
    // Visible counterpart to the final harmony. Two opposite sweeps of
    // motes are located in the original high gallery, not on the HUD.
    let center = vec3(TOWER.x as f32 + 0.5, 28.8, TOWER.y as f32 + 0.5);
    if g.player.p.distance_squared(center) > 120. * 120. {
        return;
    }
    let mut m = Joint {
        g: out,
        p: center,
        q: Quat::from_rotation_y(-g.time * 0.832),
        s: 1.,
        flags: 15,
    };
    for d in [-1., 1.] {
        let mut local = m.child(
            Vec3::ZERO,
            Quat::from_rotation_y(if d < 0. { PI } else { 0. }),
        );
        for i in 0..62 {
            let phase = (g.time * 0.66 + unit(i, 10, 57)).fract();
            let side = unit(i, 4, 43) * 2. - 1.;
            let h = unit(i, 63, 267) * 2. - 1.;
            let pos = vec3(
                3.92 + phase * 31.,
                h * (0.41 + 1.93 * phase) - phase * 6.,
                side * (0.56 + phase * 2.3),
            );
            let sz = 0.04 + 0.143 * (1. - phase);
            local.part(
                pos,
                vec3(sz * 1.72, sz, sz),
                if i % 3 == 0 { MILK } else { 0xffbd55 },
            );
        }
        local.part(vec3(2.42, 0., 0.), vec3(0.53, 1.78, 1.48), 0xffeb9b);
    }
}
pub(super) fn scene(out: &mut Geometry, g: &Game) {
    if g.world.realm != Realm::Sound {
        return;
    }
    for i in 0..BUOYS.len() {
        seamark(out, g, i);
    }
    if g.gallery()[3] > 0. {
        beam(out, g);
    }
    if !g.log.aboard {
        return;
    }
    let t = g.time;
    let player = &g.player;
    let speed = player.vel.length().min(14.);
    let wave = (t * 2.71).sin();
    let bob = 0.05 * wave + speed * 0.0027 * (6.47 * t).cos();
    let bank = g.wake.bank;
    let mut m = Joint {
        g: out,
        p: player.p - g.view().origin + player.carry + Vec3::Y * bob,
        q: Quat::from_rotation_y(-g.log.heading)
            * Quat::from_rotation_x(0.022 * wave + speed * 0.0048)
            * Quat::from_rotation_z(bank + 0.023 * (t * 3.).sin()),
        s: 1.,
        flags: 0,
    };
    hull(&mut m, bank);
    canvas(&mut m, g);
    if g.view().eye.distance(player.eye()) > 1.8 {
        helmsman(&mut m, bank, t);
    }
    if speed > 1.0 {
        for sign in [-1., 1.] {
            for i in 0..21 {
                let u = (t * 1.31 + unit(i, 86, 34)).fract();
                let spread = unit(i, 22, 13) * 0.28;
                let x = 0.48 + u * (0.65 + spread);
                let y =
                    0.064 - bob + (u * PI).sin() * (0.061 + speed * 0.015) * (0.28 + 1.93 * spread);
                let z = -0.607 + u * (1.06 + speed * 0.115);
                let sz = (1. - u) * 0.032 + 0.012;
                m.lit(
                    vec3(x * sign, y, z),
                    vec3(sz, sz * 0.4, sz * 2.),
                    0xe1f6e5,
                    5,
                );
            }
        }
    }
}
