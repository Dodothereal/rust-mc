//! A carved winding stock, moving brass crank, and depth-tested witness marks.
//! Everything here is local geometry; no painted-on belt sprite in the world.
use super::*;
use crate::reel::{Preview, Span};
use std::f32::consts::{PI, TAU};
const BRASS: u32 = 0xe99638;
const TWINE: u32 = 0xffdea0;
const CEDAR: u32 = 0x9e4b31;
const LACQUER: u32 = 0x15575a;
const MINT: u32 = 0x55dfc2;
const CHALK: u32 = 0xcbffdc;
const CORAL: u32 = 0xff5842;
const FAULT: u32 = 0xffaf7b;

pub(super) fn winding(m: &mut Joint<'_>, angle: f32) {
    let mut stock = m.child(Vec3::ZERO, Quat::from_rotation_y(0.23));
    stock.part(vec3(0., 0.008, 0.), vec3(0.113, 0.502, 0.123), CEDAR);
    stock.part(vec3(0., -0.25, 0.), vec3(0.149, 0.068, 0.142), LACQUER);
    stock.part(vec3(0., -0.223, 0.), vec3(0.153, 0.016, 0.147), BRASS);
    for j in 0..5 {
        stock.part(
            vec3(0., 0.049 * j as f32, -0.002),
            vec3(0.136, 0.024, 0.137),
            if j == 4 { BRASS } else { 0x623b30 },
        );
    }
    stock.part(vec3(0., 0.256, 0.), vec3(0.35, 0.07, 0.217), LACQUER);
    stock.part(vec3(0., 0.284, 0.), vec3(0.38, 0.026, 0.23), BRASS);
    // Two tall cheek pieces around a seven-winding reel. Dark recesses
    // are carved into the flanges rather than drawn onto flat planes.
    for sign in [-1., 1.] {
        stock.part(
            vec3(0.169 * sign, 0.387, 0.006),
            vec3(0.043, 0.212, 0.12),
            LACQUER,
        );
        stock.part(
            vec3(0.169 * sign, 0.333, 0.002),
            vec3(0.049, 0.023, 0.129),
            GOLD,
        );
        let mut cheek = stock.child(vec3(0.177 * sign, 0.49, 0.01), Quat::IDENTITY);
        for j in 0..4 {
            cheek.paint(
                Vec3::ZERO,
                vec3(0.05, 0.439, 0.182),
                Quat::from_rotation_x(j as f32 * PI / 4.),
                if j == 2 { 0x995032 } else { 0x813926 },
                Air,
            );
        }
        for j in 0..8 {
            let u = (j as f32 + 0.5) * TAU / 8.;
            let mut spoke = cheek.child(Vec3::ZERO, Quat::from_rotation_x(u));
            spoke.part(
                vec3(0., 0.214, 0.),
                vec3(0.06, 0.029, 0.186),
                if j == 0 || j == 4 { MILK } else { GOLD },
            );
            spoke.part(
                vec3(0.029 * sign, 0.117, 0.),
                vec3(0.021, 0.164, 0.063),
                LACQUER,
            );
            spoke.part(
                vec3(0.04 * sign, 0.163, 0.),
                vec3(0.011, 0.02, 0.018),
                TWINE,
            );
        }
        cheek.part(vec3(0.04 * sign, 0., 0.), Vec3::splat(0.091), BRASS);
    }
    for j in -3..=3 {
        let mut ply = stock.child(
            vec3(j as f32 * 0.041, 0.49, 0.01),
            Quat::from_rotation_x(j as f32 * 0.09),
        );
        for n in 0..5 {
            let u = n as f32 * PI / 5.;
            ply.paint(
                Vec3::ZERO,
                vec3(0.041, 0.333, 0.107),
                Quat::from_rotation_x(u),
                if j == 0 {
                    0x169289
                } else if n % 2 == 0 {
                    0xe8a456
                } else {
                    TWINE
                },
                Air,
            );
        }
    }
    let mut drive = stock.child(vec3(-0.263, 0.49, 0.01), Quat::from_rotation_x(angle));
    drive.part(Vec3::ZERO, vec3(0.063, 0.134, 0.134), INK);
    drive.part(vec3(-0.024, 0.071, 0.), vec3(0.042, 0.23, 0.049), BRASS);
    drive.part(vec3(-0.047, 0.003, 0.), vec3(0.019, 0.047, 0.045), MILK);
    drive.part(vec3(-0.078, 0.174, 0.), vec3(0.111, 0.045, 0.045), GOLD);
    drive.part(vec3(-0.132, 0.174, 0.), vec3(0.12, 0.078, 0.073), MINT);
    drive.part(vec3(-0.201, 0.174, 0.), vec3(0.028, 0.075, 0.075), INK);
    // The surveyor's painted tail and brass stop.
    stock.paint(
        vec3(0., 0.378, -0.18),
        vec3(0.094, 0.253, 0.023),
        Quat::from_rotation_x(0.18),
        MINT,
        Air,
    );
    stock.part(vec3(0., 0.259, -0.204), vec3(0.125, 0.053, 0.058), GOLD);
    for i in 0..4 {
        stock.part(
            vec3(-0.016, 0.291 + i as f32 * 0.037, -0.209 + i as f32 * 0.006),
            vec3(0.061, 0.007, 0.009),
            INK,
        );
    }
}
pub(super) fn handle(g: &Game, m: &mut Joint<'_>) {
    let a = if let Some(action) = g.spindle.last {
        let t = smooth((action.age / 0.58).clamp(0., 1.));
        if action.recover { -TAU * t } else { TAU * t }
    } else if g.spindle.held() {
        0.18 * (g.time * 5.).sin()
    } else {
        0.
    };
    winding(m, a - 0.74);
}
/// Each outline edge is on the integer cell plane. Rendering uses the
/// player's rebased origin, so the 11 mm edge does not shimmer far offshore.
fn skeleton(out: &mut Geometry, center: Vec3, tint: u32, alarm: bool) {
    let width = if alarm { 0.025 } else { 0.014 };
    for d in [Vec3::X, Vec3::Y, Vec3::Z] {
        let a = vec3(d.y, d.z, d.x);
        let b = vec3(d.z, d.x, d.y);
        for u in [-0.5, 0.5] {
            for v in [-0.5, 0.5] {
                let p = center + a * u + b * v;
                let local = if p.y > center.y - 0.5 && !alarm {
                    tint
                } else if alarm {
                    CORAL
                } else {
                    0x298575
                };
                out.cuboid(p, d + (a + b) * width, Quat::IDENTITY, local, Air, 12);
            }
        }
    }
}
fn marks(out: &mut Geometry, g: &Game, s: Span, plan: Option<Preview>) {
    let origin = g.view().origin;
    let upright = s.heading == 4;
    let direction = s.direction().as_vec3();
    let front = if upright {
        let q = g.player.p - glam::IVec3::from_array(s.start).as_vec3();
        if q.x.abs() > q.z.abs() {
            Vec3::X * q.x.signum()
        } else {
            Vec3::Z * q.z.signum()
        }
    } else {
        Vec3::Y
    };
    let across = front.cross(-direction);
    let col = match plan {
        Some(p) if p.warning.is_some() => CORAL,
        Some(p) if p.recover => GOLD,
        Some(_) => MINT,
        None => MILK,
    };
    let t = g.time;
    let held = g.spindle.held();
    let phase = (t * if held { 1.45 } else { 0.63 }).fract();
    for (i, p) in s.cells().enumerate() {
        let center = p.as_vec3() - origin + Vec3::splat(0.5);
        let panel = center + front * 0.519;
        let mut m = Joint {
            g: out,
            p: panel,
            q: Quat::from_mat3(&glam::Mat3::from_cols(across, front, -direction)),
            s: 1.,
            flags: 12,
        };
        if let Some(v) = plan {
            let bad = v.blocked & (1 << i) != 0 || v.warning.is_some() && v.blocked == 0;
            let tint = if !bad && col == CORAL { FAULT } else { col };
            skeleton(m.g, center, tint, bad);
            if bad {
                for sign in [-1., 1.] {
                    m.paint(
                        Vec3::ZERO,
                        vec3(0.055, 0.016, 0.54),
                        Quat::from_rotation_y(sign * std::f32::consts::FRAC_PI_4),
                        CORAL,
                        Air,
                    );
                }
            } else {
                for sign in [-1., 1.] {
                    m.part(vec3(sign * 0.42, 0., 0.), vec3(0.023, 0.011, 0.94), tint);
                    // Each bar in the folding rule is one eighth of a block.
                    for k in -3i32..=3 {
                        if sign < 0. && k % 2 != 0 {
                            continue;
                        }
                        let w = if k == 0 {
                            0.115
                        } else if k % 2 == 0 {
                            0.075
                        } else {
                            0.042
                        };
                        m.part(
                            vec3(sign * (0.42 - w * 0.5), 0., k as f32 * 0.125),
                            vec3(w, 0.014, 0.016),
                            if k == 0 { CHALK } else { tint },
                        );
                    }
                }
                let stride = if v.recover { -1. } else { 1. };
                let blink = 1.
                    - ((i as f32 + 0.5)
                        - if v.recover { 1. - phase } else { phase } * s.len as f32)
                        .abs()
                        .min(1.);
                let mut arrow = m.child(
                    vec3(0., 0.008, -stride * 0.1),
                    Quat::from_rotation_y(if v.recover { PI } else { 0. }),
                );
                for sign in [-1., 1.] {
                    arrow.paint(
                        vec3(sign * 0.086, 0., 0.),
                        vec3(0.043 + 0.035 * blink, 0.016, 0.25),
                        Quat::from_rotation_y(sign * 0.748),
                        if blink > 0.65 { MILK } else { tint },
                        Air,
                    );
                }
                if i == 0 || i + 1 == s.len as usize {
                    let z = if i == 0 { 0.39 } else { -0.39 };
                    for d in [-1., 1.] {
                        m.part(vec3(d * 0.399, 0.005, z), vec3(0.071, 0.061, 0.071), GOLD);
                    }
                }
            }
        } else if let Some(done) = g.spindle.last {
            let j = if done.recover {
                s.len as usize - 1 - i
            } else {
                i
            };
            let u = (done.age - j as f32 * 0.063) / 0.305;
            if (0.0..1.0).contains(&u) {
                let e = smooth(u);
                for sign in [-1., 1.] {
                    m.part(
                        vec3(sign * 0.416 * e, 0.21 * e, 0.),
                        vec3(0.022 * (1. - e), 0.022 * (1. - e), 0.82 * (1. - e)),
                        if done.recover { GOLD } else { CHALK },
                    );
                }
            }
        }
    }
}
pub(super) fn scene(out: &mut Geometry, g: &Game) {
    if g.pane != Pane::Play || g.map_off {
        return;
    }
    if let Some(done) = g.spindle.last.filter(|s| s.span.shore == g.world.realm) {
        marks(out, g, done.span, None);
        if g.joined().is_some() {
            return;
        }
    }
    if g.show_target()
        && !g.keys.left
        && let Some(p) = g.line_view()
    {
        marks(out, g, p.span, Some(p));
    }
}
