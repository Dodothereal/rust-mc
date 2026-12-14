//! Motion relative to the nearest representable coordinate. A 120 Hz
//! walking step is only 36.5 mm. Far along a chart even a single f32
//! increment is 125 mm. Keep the missing fraction instead of losing it
//! every tick, including when a skiff starts from rest.
use glam::Vec3;

/// Coordinates in the on-disk journal have always been strictly inside
/// these limits. The negative-most legal *cell* is therefore -1,999,999.
pub const LIMIT: u32 = 2_000_000;
pub fn on_chart(x: i32, z: i32) -> bool {
    x.unsigned_abs() < LIMIT && z.unsigned_abs() < LIMIT
}
pub fn valid_position(p: Vec3) -> bool {
    p.is_finite() && p.abs().max_element() < LIMIT as f32
}

// Round safety margins *up* to a representable coordinate at the edge.
// At a centre just beyond the new safe boundary (a legacy save), never snap
// across a wall. Retreat is possible without allowing any further outward step.
pub const BOOTS: f32 = 0.375;
pub const HULL: f32 = 1.25;
pub const PARCEL: f32 = 0.125;
pub fn within(p: Vec3, margin: f32) -> Vec3 {
    p.clamp(
        Vec3::splat(1. - LIMIT as f32 + margin),
        Vec3::splat(LIMIT as f32 - margin),
    )
}

// Near the settlements, preserve the original solver bit-for-bit, including
// the 5.1 lift contact cases. Beyond 256 m the chart and camera share this
// same small correction. It is measured in world units, not velocity.
pub const INNER: f32 = 256.;
/// Keep each mesh and the camera in its own zero-centred patch. Meshes
/// never need to be rebuilt because the eye crossed a patch boundary.
pub fn origin(point: Vec3) -> Vec3 {
    (point / INNER).as_ivec3().as_vec3() * INNER
}
pub fn tile_origin(key: glam::IVec2) -> glam::IVec3 {
    let side = crate::terrain::SIDE;
    let mid = key * side + glam::IVec2::splat(side / 2);
    glam::ivec3(mid.x / INNER as i32, 0, mid.y / INNER as i32) * INNER as i32
}
/// Water texture lattice coordinates repeat only after 8,192 cells.
/// Reduce the offsets in f64 before converting them to shader uniforms.
pub fn cycles(region: Vec3) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let x = f64::from(region.x);
    let z = f64::from(region.z);
    let wrap = |v: f64, period: f64| (v - period * (v / period).round()) as f32;
    let phase = |v| wrap(v, std::f64::consts::TAU);
    let cell = |v| wrap(v, 8192.);
    (
        [
            phase(x * 0.62 + z * 0.21),
            phase(z * 0.88),
            phase(x * 0.62 + z * 1.71),
            phase(z * 0.49 + x * 1.45),
        ],
        [cell(x * 0.87), cell(z * 0.87), cell(x * 2.9), cell(z * 2.9)],
        [cell(x * 12.), cell(z * 12.), phase(x), 0.],
    )
}

/// Keep animation time separate from wave timing. For very long charts
/// fold only the two wind terms, in f64, before they can quantize the
/// spatial gradient used by conservative backface rejection. Normal
/// voyages use the same path and same operation order as before.
pub fn breeze(wind: &mut [f32; 4], age: f32) -> f32 {
    if age.abs() <= 32768. {
        return age;
    }
    for (p, speed) in wind[..2].iter_mut().zip([1.7_f64, 2.52_f64]) {
        let a = f64::from(age) * speed + f64::from(*p);
        *p = a.rem_euclid(std::f64::consts::TAU) as f32;
    }
    0.
}
#[test]
fn old_wind_stays_bounded_without_editing_water() {
    for pos in [Vec3::ZERO, Vec3::new(1999701., 30., -1999533.)] {
        let (p, _, _) = cycles(origin(pos));
        for age in [0., 315., 32768., 32768.008, 262144., 1e6] {
            let mut out = p;
            let tick = breeze(&mut out, age);
            if age <= 32768. {
                assert_eq!((out, tick), (p, age));
            } else {
                assert_eq!(tick, 0.);
                for (i, speed) in [1.7_f64, 2.52_f64].into_iter().enumerate() {
                    assert!(out[i].abs() <= std::f32::consts::TAU);
                    let exact = f64::from(age) * speed + f64::from(p[i]);
                    assert!((exact.sin() - f64::from(out[i]).sin()).abs() < 1e-6);
                }
                assert_eq!(out[2..], p[2..]);
            }
        }
    }
}

pub fn valid_tail(point: Vec3, tail: Vec3) -> bool {
    valid_position(point)
        && tail.is_finite()
        && (0..3).all(|i| {
            let p = point[i];
            let r = tail[i];
            let spacing = if r >= 0. {
                p.next_up() - p
            } else {
                p - p.next_down()
            };
            r == 0. || (p.abs() >= INNER && r.abs() <= spacing * 0.5)
        })
}
#[derive(Clone, Copy, Debug)]
pub struct Advance {
    pub point: f32,
    pub tail: f32,
    pub used: f32,
    pub edge: bool,
}
pub fn advance(from: f32, tail: f32, step: f32, margin: f32) -> Advance {
    if from.abs() < INNER && tail == 0. && step.abs() < INNER {
        let point = from + step;
        return Advance {
            point,
            tail: 0.,
            used: point - from,
            edge: false,
        };
    }
    let source = f64::from(from) + f64::from(tail);
    let lo = f64::from(1. - LIMIT as f32 + margin).min(source);
    let hi = f64::from(LIMIT as f32 - margin).max(source);
    let goal = source + f64::from(step);
    let dest = goal.clamp(lo, hi);
    let point = dest as f32;
    let rest = if point.abs() >= INNER {
        (dest - f64::from(point)) as f32
    } else {
        0.
    };
    let used = if dest == goal {
        step
    } else {
        (dest - source) as f32
    };
    Advance {
        point,
        tail: rest,
        used,
        edge: dest != goal,
    }
}

/// Keep solver probes, lift sensors and edited-cell targeting on the same
/// side of an integer grid plane. Preserve f32 rounding on each *near* axis.
pub fn cell(point: Vec3, tail: Vec3, offset: Vec3) -> glam::IVec3 {
    let mut at = (point + offset).floor().as_ivec3();
    for axis in [0, 1, 2] {
        if point[axis].abs() >= INNER || tail[axis] != 0. {
            at[axis] = (f64::from(point[axis]) + f64::from(tail[axis]) + f64::from(offset[axis]))
                .floor() as i32;
        }
    }
    at
}

pub fn shifted(point: Vec3, tail: Vec3, change: Vec3, margin: f32) -> (Vec3, Vec3) {
    let mut next = point;
    let mut rem = tail;
    for axis in [0, 1, 2] {
        let v = advance(point[axis], tail[axis], change[axis], margin);
        next[axis] = v.point;
        rem[axis] = v.tail;
    }
    (next, rem)
}

/// Regression shelf for travel beyond the first survey.
#[cfg(test)]
mod tests {
    use crate::{
        catalogue::Kind::*,
        pack::Stack,
        pilotage::LEVEL,
        sim::{Game, Pane, STEP},
        terrain::{Realm, SEED, WATER, key},
    };
    use glam::{Vec3, ivec3, vec3};
    use winit::keyboard::KeyCode::*;

    // Fixtures are at exactly representable positions on both sides of
    // chunk seams. No special movement function is used for any test.
    fn lane(q: i32, sea: bool) -> Game {
        let mut g = Game::new(SEED, false);
        g.world.radius = 2;
        g.world.cross(Realm::Sound, key(q, q));
        g.player.p = vec3(q as f32, if sea { LEVEL } else { 92.001 }, q as f32);
        g.player.yaw = 0.;
        g.player.pitch = 0.;
        g.fauna.clear();
        if sea {
            for x in q - 5..=q + 5 {
                for z in q - 16..=q + 6 {
                    for y in WATER..=WATER + 4 {
                        let p = ivec3(x, y, z);
                        let k = if y == WATER { Tide } else { Air };
                        if g.world.get(p) != k {
                            assert!(g.world.edit(p, k), "couldn't fill {p:?}");
                        }
                    }
                }
            }
            g.pack.add(Stack::new(Skiff, 1));
            g.launch();
            assert!(g.log.aboard);
        } else {
            for x in q - 10..=q + 10 {
                for z in q - 10..=q + 10 {
                    assert!(g.world.edit(ivec3(x, 91, z), Boards));
                }
            }
        }
        g
    }

    fn crossing(q: i32, sea: bool) -> Vec3 {
        let mut g = lane(q, sea);
        for _ in 0..8 {
            g.tick(1. / 30.);
        }
        let start = g.player.p;
        let key = if sea { KeyW } else { KeyS };
        g.press(key, true);
        for _ in 0..28 {
            g.tick(1. / 30.);
            assert!(!g.player.blocked(&g.world));
        }
        g.press(key, false);
        if sea {
            g.press(ShiftLeft, true);
        }
        for _ in 0..14 {
            g.tick(1. / 30.);
        }
        assert_eq!(g.pane, Pane::Play);
        assert!(g.player.p.is_finite() && g.player.vel.is_finite());
        assert_eq!(g.log.aboard, sea);
        (g.player.p - start) + g.player.carry
    }

    #[test]
    fn movement_must_not_depend_on_where_the_chart_begins() {
        let mut worst: f32 = 0.;
        for sea in [false, true] {
            let at_home = crossing(0, sea);
            assert!(at_home.length() > 3.);
            for q in [
                16, 320, 4096, 32768, 65536, 262144, 524288, 1_048_576, -1_999_936, 1_999_936,
            ] {
                let d = crossing(q, sea);
                eprintln!(
                    "TRACE sea={sea} origin={q} distance={:.6} reference={:.6}",
                    d.z, at_home.z
                );
                worst = worst.max(d.distance(at_home));
            }
        }
        assert!(worst < 0.0005, "max endpoint error {worst} blocks");
    }

    #[test]
    fn far_field_has_no_holes_in_diagonal_motion_or_strafing() {
        for q in [-1_999_936, 1_999_936, -262144, 262144] {
            for (key, modkey) in [
                (KeyD, None),
                (KeyS, Some(ShiftLeft)),
                (KeyW, Some(ControlLeft)),
            ] {
                let mut g = lane(q, false);
                g.player.yaw = 0.34;
                g.press(key, true);
                if let Some(k) = modkey {
                    g.press(k, true);
                }
                let start = g.player.p;
                for _ in 0..120 {
                    g.tick(STEP);
                }
                let d = g.player.p - start;
                assert!(
                    d.x.abs() > 0.25 && d.z.abs() > 0.25,
                    "diagonal {q} {key:?} {d:?}"
                );
                assert!(d.length() <= 6.3 && !g.player.blocked(&g.world));
            }
        }
    }

    #[test]
    fn ordinary_wall_is_impassable_and_releasing_the_key_never_leaves_a_drift() {
        for q in [0, -65_536, 262_144, -1_999_936, 1_999_936] {
            for sign in [-1, 1] {
                let mut g = lane(q, false);
                let wall = if sign > 0 { q + 4 } else { q - 5 };
                for x in q - 1..=q {
                    for y in 92..=93 {
                        assert!(g.world.edit(ivec3(x, y, wall), Boards));
                    }
                }
                let k = if sign > 0 { KeyS } else { KeyW };
                g.press(k, true);
                for _ in 0..240 {
                    g.tick(STEP);
                    assert!(!g.player.blocked(&g.world));
                    assert!(super::valid_tail(g.player.p, g.player.carry));
                }
                let stop = g.player.p;
                let travel = (stop.z - q as f32 + g.player.carry.z) * sign as f32;
                assert!((travel - (4. - 0.294)).abs() < 0.0002, "stop {q} {travel}");
                g.press(k, false);
                for _ in 0..60 {
                    g.tick(STEP);
                }
                assert_eq!(g.player.p.z, stop.z);
                g.press(if sign < 0 { KeyS } else { KeyW }, true);
                for _ in 0..52 {
                    g.tick(STEP);
                }
                assert!((g.player.p.z - stop.z).abs() > 1.);
            }
        }
    }

    #[test]
    fn every_velocity_can_leave_and_reenter_the_central_precision_region() {
        for q in [
            255., 256., 1_024., 65_536., 524_288., 1_048_576., 1_999_944.,
        ] {
            for sign in [-1., 1.] {
                for speed in [1.63_f32, 4.38, 6.16, 9., 12.2, 22.] {
                    let start = q * sign;
                    let mut point = start;
                    let mut tail = 0.;
                    let mut worst: f64 = 0.;
                    let mut target = start as f64;
                    for i in 0..720 {
                        let amount =
                            speed * STEP * sign * if !(180..540).contains(&i) { 1. } else { -1. };
                        target += f64::from(amount);
                        let m = super::advance(point, tail, amount, super::BOOTS);
                        point = m.point;
                        tail = m.tail;
                        assert!(
                            !m.edge && super::valid_tail(Vec3::splat(point), Vec3::splat(tail))
                        );
                        worst = worst.max((target - f64::from(point) - f64::from(tail)).abs());
                    }
                    assert!(
                        worst < if q < 300. { 0.004 } else { 0.00001 },
                        "origin={q}, speed={speed}, drift={worst}"
                    );
                }
            }
        }
    }

    #[test]
    fn moving_and_dropping_at_the_chart_limit_can_always_be_saved() -> anyhow::Result<()> {
        use crate::save;
        use std::{fs, path::PathBuf};
        for sign in [-1, 1] {
            for sea in [false, true] {
                let dir = PathBuf::from("target").join(format!(
                    "cairncurrent-rim-{sign}-{sea}-{}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_nanos()
                ));
                let q = sign * 1_999_996;
                let mut g = lane(sign * 1_999_936, sea);
                g.world.cross(Realm::Sound, key(q, q));
                g.player.p = vec3(q as f32, if sea { LEVEL + 0.02 } else { 92.001 }, q as f32);
                for x in q - 2..=q + 2 {
                    for z in q - 9..=q + 9 {
                        if !super::on_chart(x, z) {
                            continue;
                        }
                        if sea {
                            for y in WATER..=WATER + 4 {
                                let p = ivec3(x, y, z);
                                let k = if y == WATER { Tide } else { Air };
                                if g.world.get(p) != k {
                                    assert!(g.world.edit(p, k));
                                }
                            }
                        } else {
                            assert!(g.world.edit(ivec3(x, 91, z), Boards));
                        }
                    }
                }
                g.player.yaw = if sign == 1 { std::f32::consts::PI } else { 0. };
                g.log.heading = g.player.yaw;
                g.press(KeyW, true);
                for _ in 0..200 {
                    g.tick(STEP);
                }
                g.press(KeyW, false);
                let end = g.player.p;
                let margin = if sea { super::HULL } else { super::BOOTS };
                let stop = if sign < 0 {
                    1. - super::LIMIT as f32 + margin
                } else {
                    super::LIMIT as f32 - margin
                };
                assert_eq!(end.z, stop, "sea={sea} sign={sign}");
                assert!(super::valid_tail(end, g.player.carry));
                if !sea {
                    g.pack.add(Stack::new(Pearl, 1));
                    g.press(KeyQ, true);
                    g.press(KeyQ, false);
                    assert_eq!(g.drops.len(), 1);
                    for _ in 0..35 {
                        g.tick(STEP);
                    }
                    assert_eq!(g.drops.len(), 1);
                    assert!(super::valid_tail(g.drops[0].pos, g.drops[0].carry));
                }
                save::write(&dir, &mut g)?;
                save::start(&dir, &mut g, false)?;
                assert_eq!(g.pane, Pane::Play);
                assert_eq!(g.log.aboard, sea);
                assert_eq!(g.player.p, end);
                g.press(KeyS, true);
                for _ in 0..120 {
                    g.tick(STEP);
                }
                assert!((g.player.p.z - end.z).abs() > 1.);
                save::write(&dir, &mut g)?;
                save::start(&dir, &mut g, false)?;
                assert_eq!(g.pane, Pane::Play);
                fs::remove_dir_all(dir)?;
            }
        }
        Ok(())
    }

    #[test]
    fn opening_one_real_iris_can_be_aimed_through_both_faces_at_the_rim() {
        for q in [-1_999_872, 1_999_872] {
            let mut g = lane(q, false);
            for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let gate = ivec3(q, 92, q);
                let dir = ivec3(dx, 0, dz);
                let lateral = ivec3(dz.abs(), 0, dx.abs()).as_vec3();
                let after = gate + dir * 2;
                assert!(g.world.edit(gate, IrisOpen));
                assert!(g.world.edit(after, Store));
                let eye = gate.as_vec3() + Vec3::splat(0.5) - 0.375 * lateral - dir.as_vec3() * 2.;
                let ray = |offset| {
                    g.world
                        .ray_split(eye, lateral * offset, dir.as_vec3(), 6.)
                        .unwrap()
                };
                // Both eyes round to the same *absolute* point. Only the
                // residual distinguishes the 114 mm stile from open air.
                let a = ray(-0.035);
                let b = ray(0.035);
                assert_eq!((a.p, a.k), (gate, IrisOpen));
                assert_eq!((b.p, b.k, b.normal), (after, Store, -dir));
                assert!((b.dist - 3.5).abs() < 0.0001);
                assert!(g.world.edit(after, Air));
                assert!(g.world.edit(gate, Air));
            }
        }
    }

    #[test]
    fn residuals_are_part_of_collision_lift_contact_and_hull_clearance() {
        use crate::pilotage::{clear_channel, planar};
        for q in [-1_999_872, 1_999_872] {
            let mut g = lane(q, false);
            let mut s = lane(q, true);
            for axis in [0, 2] {
                for sign in [-1, 1] {
                    let mut normal = glam::IVec3::ZERO;
                    normal[axis] = sign;
                    let origin = ivec3(q, 92, q);
                    let wall = origin + normal;
                    let rock = ivec3(q, WATER + 1, q) + normal * 2;
                    assert!(g.world.edit(wall, Iris));
                    assert!(s.world.edit(rock, Boards));
                    g.player.p = origin.as_vec3() + vec3(0.5, 0.001, 0.5) + normal.as_vec3() * 0.25;
                    s.player.p =
                        vec3(q as f32 + 0.5, LEVEL, q as f32 + 0.5) + normal.as_vec3() * 0.375;
                    for (shift, touches) in
                        [(-0.06, false), (-0.04, true), (0., true), (0.06, true)]
                    {
                        g.player.carry = normal.as_vec3() * shift;
                        s.player.carry = g.player.carry;
                        assert!(super::valid_tail(g.player.p, g.player.carry));
                        assert_eq!(g.player.touches(wall), touches);
                        assert_eq!(g.player.blocked(&g.world), touches);
                        assert_eq!(
                            clear_channel(&s.world, planar(s.player.p), planar(s.player.carry)),
                            !touches
                        );
                    }
                    assert!(g.world.edit(wall, Air));
                    assert!(s.world.edit(rock, Air));
                }
            }
        }
    }

    #[test]
    fn fixed_point_projection_does_not_jump_when_crossing_view_patches() {
        use crate::render::View;
        let mut worst = 0f32;
        for q in [
            -1_999_872.,
            -1_048_576.,
            -256.,
            256.,
            1_048_576.,
            1_999_872.,
        ] {
            for axis in [0, 2] {
                let target = vec3(1., 0.35, -3.09);
                let base = vec3(q, 0., q);
                let mut v = View {
                    eye: base,
                    forward: vec3(0.2, 0.12, -1.).normalize(),
                    ..View::default()
                };
                let (mut point, mut tail) = (q, 0.);
                for n in 1..=240 {
                    let step = if n <= 120 { -0.015 } else { 0.015 };
                    let r = super::advance(point, tail, step, super::BOOTS);
                    point = r.point;
                    tail = r.tail;
                    v.eye[axis] = point;
                    v.carry[axis] = tail;
                    v.origin = super::origin(v.eye);
                    let there = (base - v.origin) + target;
                    let actual = v.projection(16. / 9.).project_point3(there);
                    let small = View {
                        eye: (v.eye - base) + v.carry,
                        origin: Vec3::ZERO,
                        carry: Vec3::ZERO,
                        ..v
                    };
                    let desired = small.projection(16. / 9.).project_point3(target);
                    worst = worst.max(actual.distance(desired));
                    let mut slide = v;
                    slide.slide(vec3(-0.33, 1.3, -1.23));
                    assert!(
                        ((slide.local_eye() - (base - v.origin))
                            - small.eye
                            - vec3(-0.33, 1.3, -1.23))
                        .length()
                            < 0.0001
                    );
                }
            }
        }
        // <0.1 px even at 4K. Unrebased fixed-point projection misses
        // close targets entirely at the two-million-block test location.
        assert!(worst < 0.00005, "worst NDC error {worst}");
    }

    #[test]
    fn wildlife_still_roams_when_the_frame_step_is_smaller_than_one_float() {
        for q in [-1_999_872, 1_999_872] {
            let mut g = lane(q, false);
            let base = g.player.p;
            g.fauna.push(crate::sim::Wildlife {
                pos: base,
                carry: Vec3::ZERO,
                goal: base + Vec3::X * 4.,
                heading: 0.,
                phase: 0.,
                timid: 0.,
                mood: 3.,
                style: 2,
                resting: false,
            });
            for _ in 0..120 {
                g.tick(STEP);
            }
            let a = &g.fauna[0];
            assert!((a.pos.x - base.x + a.carry.x - 1.1).abs() < 0.0001);
        }
    }

    #[test]
    fn raising_a_bridge_beyond_the_last_legal_cell_is_rejected() {
        for side in [-1, 1] {
            let mut g = lane(side * 1_999_968, false);
            g.world.radius = 5;
            g.world.fill(5);
            let edge = ivec3(side * 1_999_999, 90, side * 1_999_968);
            assert!(g.world.edit(edge, Boards));
            let size = g.world.changes[0].len();
            assert!(!g.world.edit(edge + ivec3(side, 0, 0), Boards));
            assert_eq!(g.world.changes[0].len(), size);
        }
    }
}
