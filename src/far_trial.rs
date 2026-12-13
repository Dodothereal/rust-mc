//! Matched distance trials: identical test decks and basins at the centre
//! and across a distant camera-origin seam. Fixtures, NOT survival footage.
use crate::{
    audio::Track,
    catalogue::Kind::*,
    pack::Stack,
    pilotage::LEVEL,
    proof::{memory, prewarm},
    render,
    sim::{Game, Pane, STEP},
    terrain::{Realm, SEED, WATER, key},
};
use anyhow::{Result, ensure};
use glam::{Vec3, ivec3, vec3};
use std::fmt::Write as _;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use winit::keyboard::KeyCode::{KeyW, ShiftLeft};

fn trial(g: &mut Game, q: i32, sea: bool) {
    let previous = g.world.epoch;
    *g = Game::new(SEED, false);
    g.world.epoch = previous;
    g.prefs.radius = 6;
    g.world.radius = 6;
    g.world.cross(Realm::Sound, key(q, q));
    g.player.yaw = 0.;
    g.player.pitch = if sea { -0.05 } else { -0.13 };
    g.player.p = vec3(
        q as f32 + 0.5,
        if sea { LEVEL } else { 92.001 },
        q as f32 + 2.5,
    );
    g.fauna.clear();
    g.intro = 0.;
    g.arrivals = 0.;
    g.clock = 0.405;
    if sea {
        for x in -9i32..=9 {
            for z in -30..=14 {
                for y in WATER - 1..=WATER + 10 {
                    let k = if x.abs() >= 7 && y <= WATER + 1 {
                        Boards
                    } else if y == WATER - 1 {
                        Sand
                    } else if y == WATER {
                        Tide
                    } else if x.abs() == 7 && z % 4 == 0 && y == WATER + 2 {
                        Ivory
                    } else if x.abs() == 7 && z % 4 == 0 && y == WATER + 3 {
                        Amber
                    } else {
                        Air
                    };
                    g.world.edit(ivec3(q + x, y, q + z), k);
                }
            }
        }
        g.pack.add(Stack::new(Skiff, 1));
        g.launch();
        g.log.reefed = true;
        g.wake.camera = 1.;
    } else {
        for x in -6i32..=6 {
            for z in -18..=7 {
                g.world.edit(
                    ivec3(q + x, 91, q + z),
                    if x.abs() == 1 {
                        Tile
                    } else if x == 0 {
                        Path
                    } else {
                        Boards
                    },
                );
                if x.abs() == 2 {
                    let tall = z % 3 == 0;
                    for y in 92..=if tall { 94 } else { 92 } {
                        g.world.edit(
                            ivec3(q + x, y, q + z),
                            if y == 94 {
                                Amber
                            } else if y == 93 {
                                Ivory
                            } else {
                                Green
                            },
                        );
                    }
                    if !tall {
                        g.world.edit(
                            ivec3(q + x, 93, q + z),
                            if z % 2 == 0 { Poppy } else { Rush },
                        );
                    }
                }
            }
        }
        for x in -2..=2 {
            for y in 92..=95 {
                g.world
                    .edit(ivec3(q + x, y, q - 15), if x == 0 { Green } else { Ivory });
            }
        }
    }
    let place = if q == 0 { "Centre" } else { "Outer meridian" };
    let kind = if sea { "Reefed skiff" } else { "Survey walk" };
    g.tip(format!("Calibration   /   {place}   /   {kind}"));
}

pub fn proof(folder: &Path, film: bool) -> Result<()> {
    ensure!(
        !film || !io::stdout().is_terminal(),
        "Pipe raw frames to the film encoder"
    );
    std::fs::create_dir_all(folder)?;
    let mut c = memory(1280, 720)?;
    let mut receipt = String::new();
    let mut soundtrack = Track::default();
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    let mut out = io::stdout().lock();
    let mut reference = Vec::new();
    let mut count = 0;
    for sea in [false, true] {
        reference.clear();
        // Compare projected warm surfaces, not the unrelated scenery and
        // lighting beyond them. Fixed crops cover the deck and the vessel.
        let mut masks = Vec::new();
        let kind = if sea { "skiff" } else { "walk" };
        for q in [0, 1_999_872] {
            trial(&mut c.g, q, sea);
            ensure!(!sea || c.g.log.aboard, "Trial vessel could not launch");
            prewarm(&mut c);
            let start = c.g.player.p;
            let mut max_error = 0f32;
            let mut worst_overlap = 1.0f32;
            let mut seen = 0usize;
            for step in 0..360 {
                if step == 20 {
                    c.physical_key(KeyW, true);
                }
                if step == 298 {
                    c.physical_key(KeyW, false);
                    if sea {
                        c.physical_key(ShiftLeft, true);
                    }
                }
                c.update(STEP);
                let p = &c.g.player;
                let displacement = p.p - start + p.carry;
                ensure!(c.g.pane == Pane::Play && !p.blocked(&c.g.world) && p.health == 20.);
                if q == 0 {
                    reference.push(displacement);
                } else {
                    let deviation = (displacement - reference[step]).abs();
                    max_error = max_error.max(deviation.max_element());
                }
                if step % 4 == 3 {
                    let frame = step / 4;
                    let here = p.p - Vec3::new(q as f32, 0., q as f32) + p.carry;
                    writeln!(
                        &mut receipt,
                        "{kind} q={q:7} {frame:03} {:+.6} {:+.6} {:+.6} speed {:.5}",
                        here.x,
                        here.y,
                        here.z,
                        p.vel.length()
                    )?;
                    soundtrack.frame(&c.g, 30);
                    c.draw(&view);
                    let still =
                        matches!(frame, 0 | 20 | 21 | 22 | 23 | 24 | 25 | 33 | 35 | 65 | 89);
                    if film || still {
                        let rgba = c.r.pixels(&target)?;
                        if film {
                            out.write_all(&rgba)?;
                        }
                        if still {
                            let mut crop = Vec::with_capacity(141 * 255);
                            for y in 295..550 {
                                for x in 569..710 {
                                    let i = (y * 1280 + x) * 4;
                                    crop.push(
                                        rgba[i] > 30
                                            && 10 * u16::from(rgba[i])
                                                > 13 * u16::from(rgba[i + 2]),
                                    );
                                }
                            }
                            ensure!(
                                crop.iter().filter(|v| **v).count() > 5000,
                                "Missing {kind} silhouette at {q}: {frame}"
                            );
                            if q == 0 {
                                masks.push(crop);
                            } else {
                                let (mut common, mut union) = (0u32, 0u32);
                                for (&a, &b) in crop.iter().zip(&masks[seen]) {
                                    common += u32::from(a && b);
                                    union += u32::from(a || b);
                                }
                                let overlap = common as f32 / union as f32;
                                worst_overlap = worst_overlap.min(overlap);
                                ensure!(
                                    overlap > 0.90,
                                    "Deformed {kind} silhouette: {overlap} at {frame}"
                                );
                            }
                            seen += 1;
                            render::png(
                                &folder.join(format!("{count:03}-{kind}-{q}.png")),
                                1280,
                                720,
                                &rgba,
                            )?;
                        }
                    }
                    count += 1;
                }
            }
            ensure!(seen == 11 && start.z - c.g.player.p.z > 7.);
            if q != 0 {
                writeln!(
                    &mut receipt,
                    "{kind} worst projected mask IoU {worst_overlap:.6}  /  {seen} samples"
                )?;
            }
            writeln!(
                &mut receipt,
                "{kind} origin={q} max error {max_error:.7} blocks"
            )?;
            ensure!(max_error < 0.0005, "{kind} diverged at {q}: {max_error}");
        }
    }
    out.flush()?;
    c.r.wait()?;
    std::fs::write(folder.join("controls.txt"), receipt)?;
    soundtrack.write(&folder.join("score.wav"))?;
    Ok(())
}
