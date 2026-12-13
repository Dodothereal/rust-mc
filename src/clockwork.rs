//! Mechanical details for a live circuit. The pads, keys and contact lamps
//! are animated parts; only the light-blocking states need a terrain remesh.
use super::*;
use crate::choir::{Control, Gesture};
use glam::IVec3;
use std::f32::consts::TAU;

const BRASS: u32 = 0xd78943;
const RED: u32 = 0xc84934;
const INDIGO: u32 = 0x26373e;
const LIGHT: u32 = 0xffef99;
const JADE: u32 = 0x70e8c1;
const WALNUT: u32 = 0x873a2b;

fn picker(j: &mut Joint<'_>, event: Option<&Gesture>, t: f32, region: Vec3) {
    let pivot = vec3(0., 0.126, 0.);
    let home = vec3(0.218, 0.38, 0.);
    let mut at = home;
    let mut loaded = false;
    let mut grip = 0.084;
    if let Some(e) = event {
        let d = t - e.when;
        let berry = e.target - region - j.p;
        let coffer = e.bin - region - j.p;
        let end = coffer + Vec3::Y * 0.17;
        let curve = |a: Vec3, b: Vec3, f: f32, h: f32| {
            let u = smooth(f.clamp(0., 1.));
            a.lerp(b, u) + Vec3::Y * (4. * u * (1. - u) * h)
        };
        at = if d < 0.37 {
            curve(home, berry, d / 0.37, 0.47)
        } else if d < 0.79 {
            curve(berry, end, (d - 0.37) / 0.42, 0.88)
        } else {
            curve(end, home, (d - 0.79) / 0.32, 0.3)
        };
        loaded = (0.37..0.79).contains(&d);
        if loaded {
            grip = 0.048;
        }
        if (0.79..0.91).contains(&d) {
            let falling = end - Vec3::Y * ((d - 0.79) * 1.48);
            j.part(falling, Vec3::splat(0.106), 0xf94a48);
        }
    }
    let elbow = (pivot + at) * 0.5 + Vec3::Y * (0.24 + (pivot.y - at.y).abs() * 0.48);
    j.part(vec3(0., 0.035, 0.), vec3(0.46, 0.07, 0.43), WALNUT);
    j.part(vec3(0., 0.079, 0.), vec3(0.33, 0.076, 0.33), BRASS);
    j.part(pivot, vec3(0.23, 0.134, 0.24), INDIGO);
    for side in [-1., 1.] {
        let dz = Vec3::Z * side * 0.065;
        j.spar(pivot + dz, elbow + dz, 0.048, BRASS);
        j.spar(elbow + dz, at + dz, 0.037, RED);
        j.spar(
            at + Vec3::Y * 0.043,
            at + Vec3::X * grip * side - Vec3::Y * 0.065,
            0.024,
            MILK,
        );
    }
    j.part(elbow, vec3(0.12, 0.112, 0.223), INDIGO);
    j.part(elbow, vec3(0.065, 0.065, 0.238), GOLD);
    j.part(at + Vec3::Y * 0.027, vec3(0.116, 0.097, 0.157), WALNUT);
    if loaded {
        j.part(at - Vec3::Y * 0.068, Vec3::splat(0.102), 0xd62d45);
        j.part(
            at - Vec3::Y * 0.114 + Vec3::Z * 0.025,
            Vec3::splat(0.064),
            0xff6742,
        );
    }
}
fn pipe(j: &mut Joint<'_>, u: Control, age: f32) {
    let spring = (1. - age * 2.7).max(0.);
    for n in 0..5 {
        let x = (n as f32 - 2.) * 0.145;
        let h = 0.46 - (n as f32) * 0.054 - (u.dial as f32) * 0.016
            + spring * (age * 21. + (n as f32) * 0.49).sin() * 0.055;
        j.part(vec3(x, h * 0.5, 0.), vec3(0.115, h, 0.15), BRASS);
        j.part(vec3(x, h, 0.), vec3(0.126, 0.048, 0.16), GOLD);
        j.part(vec3(x, h + 0.026, 0.), vec3(0.078, 0.007, 0.1), INDIGO);
        j.part(vec3(x, h * 0.5, 0.077), vec3(0.031, h, 0.014), 0xffdc81);
    }
    for k in 0..8 {
        j.lit(
            vec3((k as f32 - 3.5) * 0.088, 0.018, 0.254),
            vec3(0.064, 0.036, 0.108),
            if k == u.dial { LIGHT } else { INDIGO },
            if k == u.dial { 10 } else { 0 },
        );
        if k < u.delay {
            j.lit(
                vec3((k as f32 - 3.5) * 0.088, 0.025, -0.26),
                vec3(0.065, 0.05, 0.05),
                JADE,
                8,
            )
        }
    }
    if age < 0.82 {
        let fade = (1. - age / 0.82).sqrt();
        let lift = vec3((age * 4.).sin() * 0.125, 0.59 + age * 1.14, 0.);
        let rot = Quat::from_rotation_y(age * 4.) * Quat::from_rotation_z(-0.2 + age * 0.6);
        let mut note = j.child(lift, rot);
        note.s = fade;
        note.lit(Vec3::ZERO, vec3(0.103, 0.069, 0.074), LIGHT, 14);
        note.lit(vec3(0.048, 0.085, 0.), vec3(0.021, 0.18, 0.02), LIGHT, 14);
        note.lit(vec3(0.088, 0.168, 0.), vec3(0.091, 0.031, 0.02), LIGHT, 14);
    }
}
fn clock(j: &mut Joint<'_>, phase: f32) {
    j.part(vec3(0., 0.028, 0.), vec3(0.068, 0.126, 0.068), INDIGO);
    j.part(vec3(0., 0.099, 0.), vec3(0.097, 0.032, 0.097), RED);
    for (a, length, width, col, y) in [
        (phase * TAU, 0.27, 0.030, INDIGO, 0.041),
        (phase * TAU * 4., 0.184, 0.037, RED, 0.071),
    ] {
        let q = Quat::from_rotation_y(-a);
        j.paint(
            q * vec3(0., y, -length * 0.5),
            vec3(width, 0.021, length),
            q,
            col,
            Air,
        );
    }
    for n in 0..8 {
        let q = Quat::from_rotation_y(-(n as f32) * TAU / 8.);
        let glow = phase * 8. >= n as f32;
        j.lit(
            q * vec3(0., 0.016, -0.374),
            vec3(0.046, 0.032, 0.046),
            if glow { JADE } else { INDIGO },
            if glow { 11 } else { 0 },
        );
    }
}
fn chute(j: &mut Joint<'_>, u: Control, hot: bool, t: f32) {
    let angle = -(u.dial as f32) * TAU * 0.25;
    let mut rail = j.child(Vec3::ZERO, Quat::from_rotation_y(angle));
    let mode = crate::supply::goods(u);
    let dye = if mode == Air { MILK } else { mode.color() };
    for s in [-1., 1.] {
        rail.part(vec3(0., 0.055, s * 0.319), vec3(0.984, 0.102, 0.07), WALNUT);
        rail.part(vec3(0., 0.112, s * 0.319), vec3(0.984, 0.019, 0.062), BRASS);
        for x in [-0.38, 0.38] {
            rail.part(vec3(x, 0.072, s * 0.319), vec3(0.067, 0.128, 0.084), GOLD);
        }
        rail.spar(
            vec3(0.068, 0.147, s * 0.179),
            vec3(0.308, 0.147, 0.),
            0.056,
            dye,
        );
    }
    for i in -3..=3 {
        let x = i as f32 * 0.141;
        let twist = if hot {
            (-t * 7. + i as f32 * 0.8).rem_euclid(TAU)
        } else {
            0.
        };
        rail.paint(
            vec3(x, 0.058, 0.),
            vec3(0.093, 0.079, 0.575),
            Quat::from_rotation_z(twist),
            if i % 2 == 0 { 0x497069 } else { INDIGO },
            Air,
        );
    }
    rail.lit(
        vec3(-0.02, 0.147, 0.),
        vec3(0.603, 0.052, 0.055),
        dye,
        if hot { 9 } else { 3 },
    );
    rail.lit(
        vec3(-0.304, 0.145, 0.),
        vec3(0.068, 0.056, 0.177),
        dye,
        if hot { 10 } else { 3 },
    );
}
fn show_shipments(out: &mut Geometry, g: &Game, region: Vec3) {
    for parcel in &g.choir.parcels {
        let path = parcel.line.path();
        let progress = parcel.fraction(g.time);
        if progress >= 1. {
            continue;
        }
        let travel = progress * (path.len() - 1) as f32;
        let i = (travel as usize).min(path.len() - 2);
        let x = travel - i as f32;
        let lift = smooth((progress * 7.).min(1.)) * smooth(((1. - progress) * 7.).min(1.));
        let bob = (x * TAU).cos();
        let pos = (path[i].as_vec3() - region).lerp(path[i + 1].as_vec3() - region, x)
            + vec3(0.5, 0.959 + 0.367 * lift + 0.018 * bob, 0.5);
        let mut boxcar = Joint {
            g: out,
            p: pos,
            q: Quat::from_rotation_y(progress * 1.1) * Quat::from_rotation_z(bob * 0.113),
            s: 0.66 + 0.34 * lift,
            flags: 0,
        };
        if matches!(parcel.cargo, Berry | Meal) {
            let at = boxcar.p - Vec3::Y * 0.15;
            artifact(boxcar.g, parcel.cargo, at, boxcar.q, boxcar.s * 0.92, 0);
            continue;
        }
        boxcar.part(Vec3::ZERO, vec3(0.31, 0.255, 0.31), parcel.cargo.color());
        boxcar.part(Vec3::ZERO, vec3(0.044, 0.266, 0.323), MILK);
        boxcar.part(Vec3::ZERO, vec3(0.323, 0.264, 0.044), MILK);
        boxcar.part(Vec3::Y * 0.146, vec3(0.085, 0.034, 0.065), BRASS);
    }
}

const DETAIL_BUDGET: usize = 384;
/// Small builds stream directly from the ordered index. Only exceptionally
/// dense builds pay for distance ordering. Otherwise a remote line of coils
/// could consume all the animation slots before reaching a nearby switch.
fn visible(g: &Game) -> impl Iterator<Item = ([i32; 3], Kind)> + '_ {
    let saturated = g.world.devices.len() > DETAIL_BUDGET;
    let direct = g
        .world
        .devices
        .iter()
        .take(if saturated { 0 } else { DETAIL_BUDGET })
        .map(|(&p, &k)| (p, k));
    let closest = if saturated {
        g.circuits_nearby()
    } else {
        Vec::new()
    };
    direct
        .chain(closest.into_iter().map(|p| (p, g.world.devices[&p])))
        .filter(|&(cell, k)| {
            let p = IVec3::from_array(cell);
            let at = p.as_vec3() + vec3(0.5, 1., 0.5);
            at.distance_squared(g.player.p) <= 900. && g.world.get(p) == k
        })
        .take(DETAIL_BUDGET)
}
pub(super) fn scene(out: &mut Geometry, g: &Game) {
    let region = g.view().origin;
    for (cell, k) in visible(g) {
        let p = IVec3::from_array(cell);
        let origin = p.as_vec3() - region + vec3(0.5, 1., 0.5);

        let mut j = Joint {
            g: out,
            p: origin,
            q: Quat::IDENTITY,
            s: 1.,
            flags: 0,
        };
        let hot = g.choir.live.contains_key(&cell);
        let u = g.choir.unit(g.site(p));
        let gesture = g.choir.motion.get(&cell);
        let age = gesture.map_or(2., |a| g.time - a.when);
        let exposed = !g.world.get(p + IVec3::Y).solid();
        let lamp = if hot { LIGHT } else { 0x526560 };
        if hot && k != IrisOpen {
            // Live traces are visible from any exposed side, including risers.
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                if !g.world.get(p + d).solid() {
                    let n = d.as_vec3();
                    let at = n * 0.505 - Vec3::Y * 0.5;
                    j.lit(at, vec3(0.08, 0.08, 0.08), JADE, 12);
                }
            }
        }
        if exposed && k != IrisOpen {
            j.lit(
                vec3(-0.397, 0.021, 0.397),
                Vec3::splat(0.052),
                lamp,
                if hot { 13 } else { 0 },
            );
            match k {
                Coil => {
                    for (d, a) in [
                        (IVec3::X, 0.),
                        (IVec3::NEG_X, std::f32::consts::PI),
                        (IVec3::Z, -std::f32::consts::FRAC_PI_2),
                        (IVec3::NEG_Z, std::f32::consts::FRAC_PI_2),
                    ] {
                        if !g.world.get(p + d).device() {
                            continue;
                        }
                        let mut arm = j.child(Vec3::ZERO, Quat::from_rotation_y(a));
                        arm.lit(
                            vec3(0.252, 0.025, 0.),
                            vec3(0.5, 0.05, 0.066),
                            if hot { GOLD } else { BRASS },
                            if hot { 4 } else { 0 },
                        );
                        if hot {
                            let travel = (g.time * 1.9).fract();
                            arm.lit(
                                vec3(travel * 0.46, 0.057, 0.),
                                vec3(0.08, 0.028, 0.072),
                                LIGHT,
                                15,
                            );
                        }
                    }
                    j.part(Vec3::Y * 0.04, vec3(0.232, 0.098, 0.232), INDIGO);
                    j.lit(
                        Vec3::Y * 0.107,
                        vec3(0.158, 0.055, 0.158),
                        lamp,
                        if hot { 15 } else { 0 },
                    );
                }
                Tap => {
                    j.part(Vec3::Y * 0.063, vec3(0.24, 0.126, 0.258), INDIGO);
                    let angle =
                        if u.dial == 1 { 1. } else { -1. } * (2. * smooth((age * 6.).min(1.)) - 1.);
                    let mut lever = j.child(Vec3::Y * 0.104, Quat::from_rotation_x(angle));
                    lever.part(Vec3::Y * 0.15, vec3(0.073, 0.3, 0.073), BRASS);
                    lever.part(Vec3::Y * 0.32, vec3(0.353, 0.112, 0.108), RED);
                    lever.part(Vec3::Y * 0.32, vec3(0.386, 0.067, 0.062), GOLD);
                }
                Tread => {
                    j.part(
                        Vec3::Y * if hot { 0.006 } else { 0.039 },
                        vec3(0.68, 0.08, 0.66),
                        WALNUT,
                    );
                    for i in -3..=3 {
                        j.part(
                            vec3(0., if hot { 0.051 } else { 0.086 }, (i as f32) * 0.086),
                            vec3(0.526, 0.018, 0.038),
                            BRASS,
                        );
                    }
                }
                Rotor => {
                    let period = u.period();
                    clock(
                        &mut j,
                        ((g.choir.beat % period) as f32 + g.choir.rest * 8.) / period as f32,
                    );
                }
                Pipe => pipe(&mut j, u, age),
                Picker => picker(&mut j, gesture, g.time, region),
                Chute => chute(&mut j, u, hot, g.time),
                Lens | LensOn => {
                    for n in 0..3 {
                        let w = 0.51 - 0.092 * n as f32;
                        j.lit(
                            Vec3::Y * (0.032 + n as f32 * 0.065),
                            vec3(w, 0.064, w),
                            if hot { LIGHT } else { 0x59988f },
                            if hot { 14 } else { 0 },
                        );
                    }
                }
                _ => {}
            }
        }
        if k == IrisOpen && age < 0.22 {
            let amount = 1. - smooth(age / 0.22);
            for n in -3..=3 {
                let x = (n as f32) * 0.104;
                j.part(
                    vec3(x, -amount * 0.5, 0.),
                    vec3(0.087, amount, 0.108),
                    BRASS,
                );
            }
        }
    }
    show_shipments(out, g, region);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crowded_works_prioritize_the_clock_underfoot_over_a_distant_bus() {
        let mut g = Game::new(crate::terrain::SEED, false);
        g.world.fill(5);
        g.player.p = vec3(0.5, 41., 0.5);
        for x in -21..0 {
            for z in -10..10 {
                g.world.edit(IVec3::new(x, 40, z), Coil);
            }
        }
        let clock = IVec3::new(0, 40, 0);
        g.world.edit(clock, Rotor);
        let cells = visible(&g).collect::<Vec<_>>();
        assert_eq!(cells.len(), DETAIL_BUDGET);
        assert!(cells.contains(&(clock.to_array(), Rotor)));
        assert!(!cells.contains(&([-21, 40, -10], Coil)));
    }
}
