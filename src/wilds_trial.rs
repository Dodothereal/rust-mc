//! A staged field reel, not a continuation of the no-grant story run. Each
//! cut places the traveller beside a naturally rolled territory on a fresh
//! shore; no voxel edits, invented drops or scripted combat outcomes.
use super::*;
use crate::{
    audio::Track,
    proof::{memory, prewarm},
    render, save,
    terrain::{SEED, key_at},
};
use anyhow::{Context, Result, bail, ensure};
use glam::ivec3;
use std::{
    io::{self, IsTerminal, Write},
    path::Path,
};
use winit::{
    event::MouseButton,
    keyboard::KeyCode::{KeyS, ShiftLeft},
};

const CUTS: [(Realm, Species, usize); 8] = [
    (Realm::Sound, Spoonbill, 192),
    (Realm::Sound, Hermit, 192),
    (Realm::Orchard, Flagbuck, 192),
    (Realm::Hollow, Axolotl, 192),
    (Realm::Orchard, Thistle, 192),
    (Realm::Sound, Sawtooth, 252),
    (Realm::Hollow, DeepIris, 312),
    (Realm::Orchard, Sunwheel, 324),
];
fn field(shore: Realm, animal: Species, epoch: u32) -> Result<(Game, Patch)> {
    let mut g = Game::new(SEED, false);
    g.intro = 0.;
    g.arrivals = 0.;
    g.played = 180.;
    g.last_save = g.played;
    g.visits = 1 | (1 << shore as u8);
    g.prefs.radius = 6;
    g.prefs.fov = if animal == Sunwheel { 54 } else { 48 };
    g.map_off = !animal.hostile();
    for (x, z) in [
        (120, -24),
        (-174, -24),
        (260, -24),
        (-283, -24),
        (140, 170),
        (86, 160),
        (-260, 143),
        (0, 0),
    ] {
        let home = ivec3(x, 16, z);
        g.world = World::new(
            SEED,
            shore,
            key_at(home),
            g.prefs.radius,
            Default::default(),
        );
        g.world.epoch = epoch;
        g.wilds = Wilds::default();
        g.player.p = home.as_vec3() + ORIGIN;
        g.wilds.arrival();
        g.wilds.discover(&g.world, &g.player);
        let group = &g.wilds.shores[shore as usize];
        let mut pick = None;
        let mut best = f32::MIN;
        for (i, r) in group.iter().enumerate() {
            if r.animal != animal || g.world.get(r.tile()) != Air || r.tile().y < 4 {
                continue;
            }
            for offset in [
                ivec3(0, 0, 1),
                ivec3(1, 0, 0),
                ivec3(0, 0, -1),
                ivec3(-1, 0, 0),
                ivec3(1, 0, 1),
                ivec3(1, 0, -1),
                ivec3(-1, 0, 1),
                ivec3(-1, 0, -1),
            ] {
                let d = if offset.length_squared() == 1 { 2 } else { 1 };
                let cam = r.tile() + offset * d;
                if !footing(&g.world, cam) || g.world.get(cam) != Air {
                    continue;
                }
                if animal == DeepIris
                    && (d != 2 || !(2..=4).all(|n| footing(&g.world, cam + offset * (n - 1))))
                {
                    continue;
                }
                let mut visitor = Player::default();
                visitor.p = cam.as_vec3() + ORIGIN + Vec3::Y * 0.001;
                if !animal.hostile() {
                    visitor.crouch = 1.;
                }
                if !sight(&g.world, &visitor, r) || visitor.blocked(&g.world) {
                    continue;
                }
                let nearby = group.iter().enumerate().any(|(j, a)| {
                    i != j && a.animal.hostile() && a.at(visitor.p).length_squared() < 7. * 7.
                });
                if nearby {
                    continue;
                }
                let dir = offset.as_vec3().normalize();
                let mut score = if matches!(animal, Axolotl | Thistle | Hermit) && d == 1 {
                    3.
                } else if d == 2 {
                    1.8
                } else {
                    0.
                };
                score += dir.dot(vec3(0.33, 0., 0.7));
                for z in -2..=2 {
                    for x in -2..=2 {
                        let p = r.tile() + ivec3(x, 0, z);
                        if g.world.get(p) == Air {
                            score += 0.1;
                        }
                        if g.world.get(p + IVec3::Y) == Air {
                            score += 0.12;
                        }
                    }
                }
                if score > best {
                    best = score;
                    pick = Some((i, visitor, dir));
                }
            }
        }
        let Some((i, visitor, dir)) = pick else {
            continue;
        };
        let r = &mut g.wilds.shores[shore as usize][i];
        let area = r.area();
        // Begin at a quarter turn so the joints, silhouette and plumage can
        // be inspected. All movement after the cut comes from simulation.
        r.yaw = angle(dir.x.atan2(-dir.z) + if animal.hostile() { 0.41 } else { 0.67 });
        r.pause = if animal.hostile() { 0 } else { 114 };
        let focus = r.at(Vec3::ZERO) + Vec3::Y * r.animal.core();
        g.player = visitor;
        g.populate();
        g.wilds.grace = 0;
        g.wilds.scan = 59;
        if !animal.hostile() {
            g.press(ShiftLeft, true);
        }
        g.player.face(focus);
        g.aim();
        ensure!(g.world.changes.iter().all(|v| v.is_empty()));
        return Ok((g, area));
    }
    bail!("No unobstructed field cut for {animal:?}")
}
fn resident(g: &Game, area: Patch) -> Result<&Resident> {
    g.wilds
        .locals(g.world.realm)
        .iter()
        .find(|r| r.area() == area)
        .context("Lost the subject")
}
pub fn proof(folder: &Path, film: bool) -> Result<()> {
    ensure!(
        !film || !io::stdout().is_terminal(),
        "Pipe raw frames to the film encoder"
    );
    std::fs::create_dir_all(folder)?;
    let disk = folder.join("truce");
    std::fs::create_dir(&disk)?;
    let mut c = memory(1280, 720)?;
    let mut pipe = io::stdout().lock();
    let mut soundtrack = Track::default();
    let mut report = String::from(
        "Field test: eight staged starting views on natural terrain. No grants, no voxel edits. Shift for the first five portraits, no input through Sawtooth impact, S to evade Deep Iris, right click to quiet Sunwheel, then disk reload.\n",
    );
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    let mut frames = 0;
    for (n, (shore, animal, ticks)) in CUTS.into_iter().enumerate() {
        let (g, area) = field(shore, animal, 100 + n as u32)?;
        c.g = g;
        // The framing search can move beyond its original centre. Prime
        // the actual camera, not an earlier candidate's neighbourhood.
        c.g.world.stream(c.g.player.p);
        prewarm(&mut c);
        let start = resident(&c.g, area)?.at(Vec3::ZERO);
        let mut previous = start;
        let mut warning = 0;
        let mut span = 0.;
        let mut max_shift = 0f32;
        for tick in 1..=ticks {
            if animal == DeepIris && matches!(tick, 105 | 152) {
                if tick == 105 {
                    ensure!(resident(&c.g, area)?.charge > 0);
                }
                c.physical_key(KeyS, tick == 105);
            }
            if animal == Sunwheel && tick == 137 {
                ensure!(resident(&c.g, area)?.charge > 0);
                ensure!(
                    c.g.wild_target()
                        .is_some_and(|slot| c.g.wilds.locals(shore)[slot].area() == area)
                        && !c.g.show_target()
                );
                c.button(MouseButton::Right, true);
                ensure!(
                    !c.g.keys.right
                        && c.g.wilds.quiet[shore as usize]
                            .iter()
                            .any(|m| m.area == area)
                );
                c.button(MouseButton::Right, false);
            }
            c.update(STEP);
            let subj = resident(&c.g, area)?;
            let pos = subj.at(Vec3::ZERO);
            let shift = pos.distance(previous);
            max_shift = max_shift.max(shift);
            ensure!(shift < 0.064, "Skipped a crossing");
            previous = pos;
            span += shift;
            if warning == 0 && subj.charge > 0 {
                warning = tick;
            }
            ensure!(c.g.pane == Pane::Play && !c.g.player.blocked(&c.g.world));
            if !animal.hostile() || animal == Sunwheel && tick >= 137 {
                let dip = if animal == Sunwheel {
                    0.54 * c.g.wilds.asleep(shore, subj)
                } else {
                    0.
                };
                let look = pos + Vec3::Y * (animal.core() - dip);
                c.g.player.face(look);
                c.g.aim();
            }
            if tick % 4 != 0 {
                continue;
            }
            frames += 1;
            let still =
                matches!(tick, 40 | 112 | 160) || tick == ticks || animal.hostile() && tick == 208;
            soundtrack.frame(&c.g, 30);
            // Keep the frame cadence and shadow map identical for both
            // captures. Only the readback and encoder are optional.
            c.draw(&view);
            if film || still {
                let rgba = c.r.pixels(&target)?;
                if film {
                    pipe.write_all(&rgba)?;
                }
                if still {
                    render::png(
                        &folder.join(format!("{n:02}-{animal:?}-{tick:03}.png")),
                        1280,
                        720,
                        &rgba,
                    )?;
                }
            }
        }
        ensure!(c.g.world.changes.iter().all(|v| v.is_empty()));
        ensure!(warning > 0 || !animal.hostile());
        ensure!(
            c.g.player.health == if animal == Sawtooth { 18. } else { 20. },
            "{animal:?} health {}",
            c.g.player.health
        );
        if animal == Sunwheel {
            let truce = c.g.wilds.quiet.clone();
            save::write(&disk, &mut c.g)?;
            save::start(&disk, &mut c.g, false)?;
            ensure!(c.g.wilds.quiet == truce && !truce[shore as usize].is_empty());
            ensure!(resident(&c.g, area)?.charge == 0);
        }
        let msg = format!(
            "{animal:?}: {shore:?} territory {area:?} at {start:?}, first warning tick {warning}, health {}, path {span:.2} m, max motion {max_shift:.4} m/tick; {ticks} steps, {} frames\n",
            c.g.player.health,
            ticks / 4
        );
        eprint!("{msg}");
        report.push_str(&msg);
    }
    pipe.flush()?;
    c.r.wait()?;
    report.push_str(&format!(
        "{frames} frames at 30 Hz; Sunwheel truce persisted on disk.\n"
    ));
    std::fs::write(folder.join("wilds.txt"), report)?;
    soundtrack.write(&folder.join("score.wav"))?;
    Ok(())
}
#[cfg(test)]
#[test]
fn all_cuts_use_natural_terrain_without_grants() {
    for (i, (shore, animal, _)) in CUTS.into_iter().enumerate() {
        let (g, area) = field(shore, animal, i as u32).unwrap();
        assert_eq!(resident(&g, area).unwrap().animal, animal);
        assert!(g.wilds.valid(g.world.seed, g.visits));
        assert!(g.world.changes.iter().all(|e| e.is_empty()));
    }
}
