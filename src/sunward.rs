//! Matched visual controls from actual generated seed geometry. The first
//! pair is ordinary Workshop input. Later staged cameras isolate light,
//! contact and distance without changing pixel exposure or world generation.
use super::*;
use crate::{
    catalogue::Kind::*,
    client::Client,
    proof,
    sim::{Pane, STEP},
};
use anyhow::ensure;
use glam::{IVec2, ivec3, vec3};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode::*;

fn still(c: &mut Client, t: &Texture, dir: &Path, name: &str) -> Result<Vec<u8>> {
    c.r.last_sun = Vec3::ZERO;
    c.r.still.invalidate();
    c.draw(&t.create_view(&Default::default()));
    let px = c.r.pixels(t)?;
    png(&dir.join(format!("{name}.png")), t.width(), t.height(), &px)?;
    Ok(px)
}
fn dir() -> Result<PathBuf> {
    let d =
        PathBuf::from(std::env::var_os("CAIRNCURRENT_LIGHT_DIR").context("missing output folder")?);
    std::fs::create_dir(&d)?;
    Ok(d)
}

#[test]
#[ignore = "Match the lagoon from four genuine measured radii"]
fn lagoon_wet_detail_edges() -> Result<()> {
    let out = dir()?;
    let c = &mut proof::memory(1024, 640)?;
    c.advance_hits();
    let r = &mut c.r;
    let frame = r.picture();
    let empty = Geometry::default();
    let seed = 199697;
    let k = IVec2::new(-9, 8);
    let at = vec3(
        (k.x * 16) as f32 + 14.422,
        58.875 + 11.103,
        (k.y * 16) as f32 + 2.55,
    );
    let mut v = View {
        eye: at,
        origin: crate::meridian::origin(at),
        forward: vec3(-0.88, -0.22, 0.478).normalize(),
        time: 16.5,
        clock: 0.535,
        fov: 60.,
        ..View::default()
    };
    v.slide(vec3(-0.049, 0.00128, 0.035));
    for radius in [6, 10, 14, 18] {
        let mut w = World::charted(
            seed,
            Realm::Sound,
            k,
            radius,
            Default::default(),
            crate::chart_house::generation(seed),
        );
        w.epoch = 0x5DD000 + (radius as u32);
        w.fill(radius);
        r.synchronize(&mut w, true);
        ensure!(r.detail_mesh_count() == crate::world::ring(k, radius).len());
        ensure!(w.dirty.is_empty() && r.pending_meshes() == 0);
        for (pose, eye) in [
            ("pool", v),
            (
                "gust",
                View {
                    storm: 0.7,
                    clock: 0.326,
                    ..v
                },
            ),
            (
                "tail",
                View {
                    clock: 0.722,
                    time: 33.5,
                    ..v
                },
            ),
        ] {
            r.draw(
                &frame.create_view(&Default::default()),
                &mut w,
                eye,
                &empty,
                &empty,
                egui::FullOutput {
                    pixels_per_point: 1.,
                    ..Default::default()
                },
            );
            let px = r.pixels(&frame)?;
            png(&out.join(format!("{pose}-{radius}.png")), 1024, 640, &px)?;
        }
        println!(
            "True ring r{radius} meshes={} eye={:?}",
            r.detail_mesh_count(),
            v.local_eye()
        );
    }
    Ok(())
}

#[test]
#[ignore = "Native gameplay and posed field studies, fixed lighting and atmospheric control"]
fn ledge_trunk_and_grotto() -> Result<()> {
    let dir = dir()?;
    let c = &mut proof::memory(1280, 720)?;
    let t = c.r.picture();
    let mut report = String::new();
    c.advance_hits();
    for key in [KeyB, Digit4] {
        c.physical_key(key, true);
        c.physical_key(key, false);
        c.update(STEP);
    }
    c.physical_key(KeyD, true);
    for _ in 0..55 {
        c.update(STEP);
    }
    c.physical_key(KeyD, false);
    for _ in 0..20 {
        c.update(STEP);
    }
    ensure!(c.g.pane == Pane::Play && c.g.pack.active().kind == Boards);
    proof::prewarm(c);
    still(c, &t, &dir, "landing")?;
    c.physical_key(Digit5, true);
    c.physical_key(Digit5, false);
    for _ in 0..38 {
        c.update(STEP);
    }
    still(c, &t, &dir, "lamp")?;
    ensure!(c.g.pack.active().kind == Lamp);
    writeln!(
        report,
        "gameplay {:?} {:?}",
        c.g.player.p,
        c.g.view().forward
    )?;
    // Find a genuinely walkable clearing from which the sun's central
    // direction intersects a standing cedar or birch. Prefer a canopy
    // with an open shoulder beside it, instead of hiding the entire sky.
    let mut best = None;
    let mut score = 0;
    for clock in [0.304, 0.32, 0.336, 0.64, 0.662, 0.68] {
        let sun = View {
            clock,
            ..View::default()
        }
        .sun();
        let right = sun.cross(Vec3::Y).normalize();
        for z in -19..=19 {
            for x in -19..=19 {
                let Some(y) = c.g.world.floor(x, z, 16.) else {
                    continue;
                };
                if y <= WATER || !(1..=4).all(|n| c.g.world.get(ivec3(x, y + n, z)) == Air) {
                    continue;
                }
                let feet = vec3(x as f32 + 0.5, y as f32 + 1.001, z as f32 + 0.5);
                let eye = feet + Vec3::Y * 1.64;
                let sample = |d: Vec3, i: i32| {
                    c.g.world
                        .get((eye + d * (i as f32 * 0.1)).floor().as_ivec3())
                };
                let Some(n) = (28..=98).find(|&i| matches!(sample(sun, i), Cedar | Birch)) else {
                    continue;
                };
                if (0..n).any(|i| sample(sun, i).opaque()) {
                    continue;
                }
                let (mut canopy, mut clear) = (0, 0);
                for i in -12..=12 {
                    let direction = (sun + right * (i as f32 * 0.039)).normalize();
                    let mut leaf = false;
                    let mut solid = false;
                    for l in 3..145 {
                        let k = sample(direction, l);
                        leaf |= k.canopy();
                        solid |= k.opaque();
                    }
                    canopy += i32::from(leaf && !solid);
                    clear += i32::from(!leaf && !solid);
                }
                let rank = canopy.min(10) * clear.min(6) + canopy;
                if rank > score {
                    best = Some((feet, sun, clock, n, canopy, clear));
                    score = rank;
                }
            }
        }
    }
    let (p, ray, clock, n, canopy, clear) = best.context("standing trunk")?;
    c.g.player.p = p;
    c.g.clock = clock;
    c.g.player.face(c.g.player.eye() + ray * 7.);
    c.g.aim();
    writeln!(
        report,
        "staged tree {:?} {:?} clock={clock} distance={n}dm canopy={canopy} open={clear}",
        p, ray
    )?;
    ensure!((c.g.view().forward - ray).length() < 0.003);
    for (name, shift) in [("trunk", 0.), ("leaves", 0.31)] {
        c.g.player
            .face(c.g.player.eye() + (ray + ray.cross(Vec3::Y) * shift - Vec3::Y * 0.12) * 7.);
        c.g.aim();
        let on = still(c, &t, &dir, name)?;
        c.r.mute_shafts = true;
        let off = still(c, &t, &dir, &format!("{name}-plain"))?;
        c.r.mute_shafts = false;
        let changes = on
            .as_chunks::<4>()
            .0
            .iter()
            .zip(off.as_chunks::<4>().0)
            .map(|(a, b)| {
                a[0].abs_diff(b[0])
                    .max(a[1].abs_diff(b[1]))
                    .max(a[2].abs_diff(b[2]))
            })
            .collect::<Vec<_>>();
        let count = changes.iter().filter(|&&d| d >= 2).count();
        ensure!(count > 200, "insufficient change {name} {count}");
        writeln!(
            report,
            "{name} changes {count} / {} peak {}",
            changes.len(),
            changes.iter().max().unwrap()
        )?;
    }
    for (name, at, target, clock) in [
        ("day", vec3(0.5, 16.001, 5.5), vec3(-3.2, 17.4, -5.), 0.491),
        ("dusk", vec3(0.5, 16.001, 5.5), vec3(-3.2, 17.4, -5.), 0.719),
        (
            "bank",
            vec3(-27.5, 9.001, -2.5),
            vec3(-32., 11.25, -11.),
            0.309,
        ),
    ] {
        c.g.player.p = at;
        c.g.player.face(target);
        c.g.clock = clock;
        c.g.aim();
        still(c, &t, &dir, name)?;
    }
    // A natural underground corridor. Only the comparison lantern is
    // inserted; the cave floor, side walls and ore are all real geology.
    let mut cave = None;
    'z: for z in -20..=20 {
        for x in -20..=20 {
            let Some(y) = c.g.world.floor(x, z, -16.) else {
                continue;
            };
            if y >= -3 {
                continue;
            }
            if (0..6).all(|a| (1..=3).all(|h| c.g.world.get(ivec3(x, y + h, z - a)) == Air))
                && c.g.world.get(ivec3(x, y, z - 4)).opaque()
            {
                cave = Some(ivec3(x, y, z));
                break 'z;
            }
        }
    }
    let at = cave.context("natural corridor")?;
    c.g.player.p = at.as_vec3() + vec3(0.5, 1.001, 0.5);
    c.g.player.face(at.as_vec3() + vec3(0.25, 2.1, -4.));
    c.g.clock = 0.459;
    c.g.aim();
    writeln!(report, "grotto {at:?}")?;
    let warm = c.g.view().carried;
    ensure!(warm[0] > warm[1] && warm[1] > warm[2] && warm[3] > 0.3);
    let lamp_on = still(c, &t, &dir, "cavern")?;
    c.r.mute_carried = true;
    let lamp_off = still(c, &t, &dir, "carried-disabled")?;
    c.r.mute_carried = false;
    let back = still(c, &t, &dir, "carried-restored")?;
    ensure!(back == lamp_on);
    let mut above = 0;
    let mut dimmer = 0;
    for (n, (a, b)) in lamp_on
        .as_chunks::<4>()
        .0
        .iter()
        .zip(lamp_off.as_chunks::<4>().0)
        .enumerate()
    {
        let x = n % 1280;
        let y = n / 1280;
        if x < 780 && y < 625 {
            above += usize::from(a[0] > b[0].saturating_add(5));
            dimmer += usize::from(b[0] > a[0].saturating_add(5));
        }
    }
    writeln!(
        report,
        "carried {warm:?}: outside wrist {above} warmer, {dimmer} darker"
    )?;
    ensure!(above > 5_000 && dimmer < above / 5, "lamp {above}/{dimmer}");
    ensure!(c.g.world.edit(at + ivec3(0, 1, -4), Lamp));
    c.r.synchronize(&mut c.g.world, true);
    still(c, &t, &dir, "cavern-lit")?;
    std::fs::write(dir.join("conditions.txt"), report)?;
    Ok(())
}

/// Ordinary Workshop key and look controls only. Find a natural trunk on the
/// sun line while walking a handful of parallel transects, then draw the
/// exact same state twice. No time, pose or inventory injection.
#[test]
#[ignore = "Paired shaft images while walking a generated grove"]
fn walk_into_a_beam() -> Result<()> {
    let out = dir()?;
    let c = &mut proof::memory(1280, 720)?;
    c.advance_hits();
    c.physical_key(KeyB, true);
    c.physical_key(KeyB, false);
    c.update(STEP);
    ensure!(c.g.pane == Pane::Play && !c.g.player.flying);
    let scale = c.g.prefs.sensitivity as f32 * 0.000023;
    c.g.look(-c.g.player.yaw / scale, c.g.player.pitch / scale);
    let target = c.r.picture();
    let mut samples = String::new();
    let mut elapsed = 0;
    for (leg, (key, ticks)) in [
        (KeyD, 190),
        (KeyW, 140),
        (KeyA, 390),
        (KeyW, 110),
        (KeyD, 410),
        (KeyW, 90),
        (KeyA, 385),
        (KeyS, 350),
        (KeyD, 490),
        (KeyS, 160),
        (KeyA, 420),
        (KeyW, 150),
        (KeyD, 490),
    ]
    .into_iter()
    .enumerate()
    {
        c.physical_key(key, true);
        for i in 0..ticks {
            elapsed += 1;
            c.update(STEP);
            if i % 2 != 0 || !c.g.player.floor || c.g.player.swim {
                continue;
            }
            let view = c.g.view();
            let sun = view.sun();
            let ray = |dir: Vec3, l: i32| c.g.world.get(view.cell(dir * (l as f32 * 0.095)));
            let Some(n) = (16..128).find(|&j| matches!(ray(sun, j), Cedar | Birch)) else {
                continue;
            };
            if (1..n).any(|l| ray(sun, l).opaque()) {
                continue;
            }
            let side = sun.cross(Vec3::Y).normalize();
            let mut canopies = 0;
            let mut clear = 0;
            for k in -10..=10 {
                let d = (sun + side * (k as f32 * 0.045)).normalize();
                let mut leaf = false;
                let mut blocked = false;
                for l in 3..137 {
                    let val = ray(d, l);
                    leaf |= val.canopy();
                    blocked |= val.opaque();
                }
                canopies += usize::from(leaf && !blocked);
                clear += usize::from(!leaf && !blocked);
            }
            if canopies < 2 || clear < 1 {
                continue;
            }
            writeln!(
                samples,
                "leg {leg} step {i} tick {elapsed} feet {:?} eye {:?} clock {} direct trunk {n} open {clear} leaves {canopies}",
                c.g.player.p, view.eye, c.g.clock
            )?;
            c.physical_key(key, false);
            let dir = (sun - Vec3::Y * 0.115).normalize();
            c.g.look(
                (dir.x.atan2(-dir.z) - c.g.player.yaw) / scale,
                (c.g.player.pitch - dir.y.asin()) / scale,
            );
            proof::prewarm(c);
            let on = still(c, &target, &out, "grove")?;
            c.r.mute_shafts = true;
            let off = still(c, &target, &out, "grove-no-air")?;
            c.r.mute_shafts = false;
            let restored = still(c, &target, &out, "grove-restored")?;
            ensure!(on == restored);
            let n = on
                .as_chunks::<4>()
                .0
                .iter()
                .zip(off.as_chunks::<4>().0)
                .filter(|(a, b)| {
                    a[0].abs_diff(b[0]) >= 2 || a[1].abs_diff(b[1]) >= 2 || a[2].abs_diff(b[2]) >= 2
                })
                .count();
            writeln!(samples, "changed {n} pixels by >=2/255, restored exactly")?;
            println!("{samples}");
            std::fs::write(out.join("grove.txt"), samples)?;
            ensure!(n > 200);
            return Ok(());
        }
        c.physical_key(key, false);
        c.physical_key(Space, true);
        c.update(STEP);
        c.physical_key(Space, false);
    }
    anyhow::bail!("No natural trunk on transect; ended at {:?}", c.g.player.p)
}
