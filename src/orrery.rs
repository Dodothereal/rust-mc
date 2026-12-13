//! Brass graduations, moving sight rings and reflected annunciator sparks.
//! Never paint an opaque plate over a ray-picked core. The block at the
//! centre, not the orbiting filigree, is what a working telescope measures.
use super::*;
use crate::soundings::{INKS, LENSES, SITES};
use std::f32::consts::TAU;

fn arc(radius: f32, t: f32) -> Vec3 {
    vec3(t.cos() * radius, t.sin() * radius, 0.)
}
fn limb(m: &mut Joint<'_>, radius: f32, width: f32, colour: u32, steps: usize) {
    let delta = TAU / steps as f32;
    for i in 0..steps {
        m.spar(
            arc(radius, delta * i as f32),
            arc(radius, delta * (i + 1) as f32),
            width,
            colour,
        );
    }
}
fn dial(out: &mut Geometry, at: Vec3, i: usize, done: bool, t: f32) {
    let mut m = Joint {
        g: out,
        p: at + vec3(0., 0.516, 0.),
        q: Quat::from_rotation_x(-TAU / 4.),
        s: 1.,
        flags: 0,
    };
    let ink = if done { 0xd7ffcd } else { INKS[i] };
    limb(&mut m, 1.42, 0.036, 0xe3aa52, 32);
    limb(&mut m, 1.54, 0.039, 0x382d29, 32);
    for j in 0..24 {
        let angle = j as f32 * TAU / 24.;
        m.spar(
            arc(1.40, angle),
            arc(
                if j % 6 == 0 {
                    0.76
                } else if j % 3 == 0 {
                    1.10
                } else {
                    1.24
                },
                angle,
            ),
            0.033,
            if j % 3 == 0 { MILK } else { GOLD },
        );
    }
    for j in 0..4 {
        let a = TAU * j as f32 / 4.;
        let q = arc(0.5, a) + arc(0.5, a + TAU / 4.);
        m.spar(q, arc(1.06, a + TAU / 8.), 0.042, ink);
    }
    for k in 0..8 {
        let a = TAU * k as f32 / 8. + t * (if done { 0.05 } else { 0.39 });
        let p = arc(1.48, a) + vec3(0., 0., 0.062 + (a * 3. + t * 1.6).sin() * 0.03);
        m.lit(
            p,
            Vec3::splat(if k % 2 == 0 { 0.083 } else { 0.049 }),
            ink,
            12,
        );
    }
}
fn optic(out: &mut Geometry, at: Vec3, i: usize, done: bool, t: f32) {
    let direction = (SITES[i] - LENSES[i]).as_vec3().normalize();
    let mut m = Joint {
        g: out,
        p: at,
        q: Quat::from_rotation_arc(Vec3::Z, direction),
        s: 1.,
        flags: 0,
    };
    let ink = if done { 0xcfffcc } else { INKS[i] };
    let spin = if done { t * 0.52 } else { t * 0.16 };
    let parity = if i == 1 { -1. } else { 1. };
    let r = if i == 0 { 3.28 } else { 2.63 };
    {
        let mut rim = m.child(Vec3::ZERO, Quat::from_rotation_z(parity * spin));
        limb(&mut rim, r, 0.155, 0x673d2e, 36);
        for j in 0..36 {
            let u = TAU * j as f32 / 36.;
            let big = j % 3 == 0;
            let tick = arc(r, u);
            let d = if big { 0.32 } else { 0.162 };
            rim.spar(tick, arc(r + d, u), 0.095, if big { MILK } else { GOLD });
            if big {
                let tall = j % 9 == 0;
                let tip = arc(r + if tall { 1.1 } else { 0.53 }, u);
                rim.spar(tip, arc(r, u - 0.09), 0.086, GOLD);
                rim.spar(tip, arc(r, u + 0.09), 0.086, GOLD);
                rim.lit(tip, Vec3::splat(if tall { 0.225 } else { 0.14 }), ink, 13);
            }
        }
    }
    {
        let mut e = m.child(
            Vec3::ZERO,
            Quat::from_rotation_z(-parity * spin * 1.67)
                * Quat::from_rotation_x(0.45 + (t * 0.4 + i as f32).sin() * 0.47),
        );
        limb(&mut e, r * 0.77, 0.123, 0x64b5aa, 28);
        for j in 0..=i {
            let u = j as f32 * TAU / (i + 1) as f32;
            let p = arc(r * 0.77, u);
            e.part(p, Vec3::splat(0.358), 0x6a462b);
            e.lit(p + Vec3::Z * 0.13, Vec3::splat(0.27), ink, 13);
        }
    }
    let mut cage = m.child(Vec3::ZERO, Quat::from_rotation_z(TAU / 8.));
    for n in 0..4 {
        let a = n as f32 * TAU / 4.;
        cage.spar(arc(1.20, a), arc(1.20, a + TAU / 4.), 0.126, GOLD);
        cage.lit(arc(1.20, a), Vec3::splat(0.213), ink, 15);
    }
    if done {
        for j in 0..52 {
            let frac = (j as f32 / 52. + t * 0.42).fract();
            let d = direction.length() * (SITES[i] - LENSES[i]).as_vec3().length();
            let p = arc(0.08 + 0.36 * frac, (frac * 6. + t * 0.18) * TAU) + Vec3::Z * (d * frac);
            let s = 0.031 + (1. - frac) * 0.043;
            cage.lit(p, vec3(s, s, s * 2.9), ink, 13);
        }
    }
}
pub(super) fn scene(out: &mut Geometry, g: &Game) {
    let Some(local) = g.local_isle() else {
        return;
    };
    if local.length_squared() > 135. * 135. {
        return;
    }
    let q = g.world.edition.observatory().unwrap() - g.view().origin.as_ivec3();
    let at = |p: glam::IVec3| (p + q).as_vec3() + Vec3::splat(0.5);
    for i in 0..3 {
        let done = g.bearings.done(i);
        dial(out, at(SITES[i]), i, done, g.time);
        optic(out, at(LENSES[i]), i, done, g.time);
    }
}
