//! A raised proving ground on fresh synthetic shelves. The feed, sand stack,
//! two pieces of amber and railings are built once; after that only normal
//! button actions, camera motion, game ticks and save/reopen can change them.
//! This is deliberately separate from the no-grant Expedition film.
use super::*;
use crate::{
    audio::Track,
    client::Client,
    pack::Stack,
    proof::{memory, prewarm},
    render, save,
    sim::{Pane, STEP},
    terrain::SEED,
};
use anyhow::{Context, Result, ensure};
use glam::{ivec3, vec3};
use std::{
    io::{self, IsTerminal, Write},
    path::Path as Folder,
};
use winit::{event::MouseButton, keyboard::KeyCode::Digit3};

pub(super) fn quarry(x: i32, water: bool) -> (Game, IVec3) {
    let mut g = Game::new(SEED, false);
    g.intro = 0.;
    let floor = ivec3(x, 38, 7);
    for dx in -4..=5 {
        for dz in -4..=6 {
            g.world.edit(floor + ivec3(dx, 0, dz), Limestone);
        }
    }
    g.player.p = floor.as_vec3() + vec3(0.5, 1.001, 3.8);
    let beam = floor + 4 * UP;
    g.world.edit(beam, Boards);
    if water {
        g.world.edit(floor + ivec3(0, 1, 3), Masonry);
        g.player.p.y += 1.;
        for d in SIDES {
            for n in 1..=3 {
                g.world.edit(floor + d + n * UP, Bellglass);
            }
        }
        for n in 1..=3 {
            g.world.edit(floor + n * UP, Tide);
        }
    }
    for n in 1..=3 {
        assert!(g.world.edit(beam + n * UP, Sand));
    }
    g.player.face(beam.as_vec3() + Vec3::splat(0.5));
    g.aim();
    assert_eq!(g.focus.unwrap().p, beam);
    (g, beam)
}

pub(super) fn flume(x: i32, down: bool) -> (Game, IVec3) {
    let mut g = Game::new(SEED, false);
    g.intro = 0.;
    let p = ivec3(x, 39, 7);
    // Closed feed, glass cutaway side and ten metres of receiving bed.
    for j in -2..=11 {
        let floor = if down && j >= 3 { 4 } else { 0 };
        for z in -2..=5 {
            g.world.edit(p + ivec3(j, -1 - floor, z), Masonry);
        }
        for y in -floor..=0 {
            g.world.edit(p + ivec3(j, y, -1), Path);
            g.world.edit(p + ivec3(j, y, 1), Bellglass);
        }
    }
    if down {
        for d in 2..=4 {
            g.world.edit(p + 2 * IVec3::X - d * UP, Limestone);
        }
    }
    g.world.edit(p - IVec3::X, Amber);
    g.world.edit(p + IVec3::X, Boards);
    g.world.edit(p, Tide);
    g.player.p = p.as_vec3() + vec3(1.5, 1.001, 1.5);
    g.pack.slots[2] = Stack::new(Amber, 2);
    g.aim();
    for _ in 0..4 * BEAT {
        g.tick(STEP);
    }
    assert!(g.world.bank().flow.is_empty());
    (g, p)
}

pub(super) fn account(g: &Game, p: IVec3) -> usize {
    let column = (-3..=4)
        .filter(|n| g.world.get(p + UP * *n) == Sand)
        .count();
    let stock = g.pack.count(Sand) as usize;
    let loose: usize = g
        .drops
        .iter()
        .filter(|d| d.stack.kind == Sand)
        .map(|d| d.stack.n as usize)
        .sum();
    stock + loose + column + g.world.bank().sand.len()
}

// Place the eye on a real ledge so the course of the falling column and
// the far side of the outwash can be seen with one continuous camera.
fn terrace(sand: bool, other: bool, epoch: u32) -> (Game, IVec3) {
    let (mut g, origin) = if sand {
        quarry(if other { -2 } else { 4 }, other)
    } else {
        flume(if other { -1 } else { 15 }, other)
    };
    g.world.epoch = epoch;
    g.prefs.radius = 6;
    g.prefs.fov = if sand { 84 } else { 90 };
    g.world.set_radius(6);
    g.intro = 0.;
    g.arrivals = 0.;
    g.map_off = true;
    if sand {
        let floor = origin - 4 * UP;
        for x in 2..=4 {
            for z in 3..=4 {
                for h in 1..=2 {
                    g.world.edit(floor + ivec3(x, h, z), Masonry);
                }
            }
        }
        for x in [-3, 3] {
            for h in 1..=6 {
                g.world.edit(
                    floor + ivec3(x, h, -2),
                    match h {
                        6 => Lamp,
                        5 | 1 => BrassPlate,
                        _ => BlackBrick,
                    },
                );
            }
            for z in -1..=2 {
                g.world.edit(floor + ivec3(x, 0, z), FiredScale);
            }
        }
        for x in -2..=2 {
            g.world.edit(floor + ivec3(x, 0, -2), FiredScale);
            g.world.edit(floor + ivec3(x, 0, 2), FiredScale);
        }
        g.player.p = floor.as_vec3() + vec3(3.45, 3.001, 4.05);
    } else {
        for x in 2..=6 {
            for z in 3..=4 {
                for h in -1..=1 {
                    g.world.edit(origin + ivec3(x, h, z), Masonry);
                }
            }
        }
        for x in 0..=10 {
            let y = if other && x >= 3 { -4 } else { 0 };
            g.world.edit(
                origin + ivec3(x, y, -1),
                if x % 3 == 1 { BrassPlate } else { BlackBrick },
            );
            if x % 3 == 1 {
                g.world.edit(origin + ivec3(x, y - 1, 0), Celadon);
            }
        }
        for x in [-1, 11] {
            let y = if other && x > 0 { -4 } else { 0 };
            g.world.edit(origin + ivec3(x, y, -1), BrassPlate);
            g.world.edit(origin + ivec3(x, y + 1, -1), Lamp);
        }
        g.player.p = origin.as_vec3() + vec3(4., 2.001, 3.45);
    }
    let gate = if sand { origin } else { origin + IVec3::X };
    g.player.face(gate.as_vec3() + Vec3::splat(0.5));
    g.aim();
    (g, origin)
}

fn reread(c: &mut Client, folder: &Folder) -> Result<()> {
    let before = c.g.world.swash.clone();
    save::write(folder, &mut c.g)?;
    save::start(folder, &mut c.g, false)?;
    ensure!(
        c.g.pane == Pane::Play && c.g.world.swash == before,
        "Different motion after reload"
    );
    prewarm(c);
    Ok(())
}
fn blend(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    let s = t.clamp(0., 1.);
    from.lerp(to, s * s * (3. - 2. * s))
}
fn pan(g: &mut Game, at: Vec3) {
    let d = (at - g.player.eye() - g.player.carry).normalize_or_zero();
    let yaw = d.x.atan2(-d.z) - g.player.yaw;
    let dx = yaw.sin().atan2(yaw.cos());
    let dy = g.player.pitch - d.y.asin();
    let r = 0.000023 * g.prefs.sensitivity as f32;
    g.look(dx / r, dy / r);
}

pub fn proof(folder: &Folder, film: bool) -> Result<()> {
    use MouseButton::{Left, Right};
    ensure!(
        !film || !io::stdout().is_terminal(),
        "Pipe raw frames to the film encoder"
    );
    std::fs::create_dir(folder)?;
    let mut c = memory(1280, 720)?;
    let mut pipe = io::stdout().lock();
    let mut track = Track::default();
    let texture = c.r.picture();
    let view = texture.create_view(&Default::default());
    let mut frames = 0;
    let mut report = String::from(
        "Synthetic ledges. Board, sand stack, water source and two amber blocks staged. Normal mouse input, real travel and fixed 120 Hz simulation; rendered 30 Hz offscreen, not timed. No live shelves.\n",
    );
    for (n, (name, sand, other)) in [
        ("dry", true, false),
        ("wet", true, true),
        ("level", false, false),
        ("spill", false, true),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = folder.join(name);
        std::fs::create_dir(&dir)?;
        let (g, p) = terrace(sand, other, 3000 + n as u32 * 100);
        c.g = g;
        let gate = if sand { p } else { p + IVec3::X };
        let aim = gate.as_vec3() + Vec3::splat(0.5);
        // Aim at the exposed backing, not the top of the glass lip.
        let base = gate.as_vec3() + vec3(0.5, 0.5, 0.004);
        let end = if sand {
            aim - 1.6 * Vec3::Y
        } else if other {
            p.as_vec3() + vec3(5., -1.7, 0.5)
        } else {
            p.as_vec3() + vec3(4., 0.4, 0.5)
        };
        c.g.world.stream(c.g.player.p);
        prewarm(&mut c);
        let mut broken = None;
        let mut first = None;
        let mut max_flow = 0;
        let mut placed = false;
        let mut read_drain = false;
        let mut reads = 0;
        let mut last = 0;
        let duration = if sand { 145 } else { 256 };
        for frame in 0..duration {
            let mut plate = frame == 15 || frame == duration - 1;
            if frame == 24 {
                ensure!(
                    c.g.focus.is_some_and(|h| h.p == gate),
                    "{name} cannot see board: {:?}",
                    c.g.focus.map(|h| h.p)
                );
                c.button(Left, true);
            }
            if let Some(b) = broken {
                let t = frame - b;
                let point = if sand {
                    plate |= matches!(t, 1 | 4 | 8 | 11 | 14 | 21 | 34);
                    blend(aim, end, (t as f32 - 2.) / 23.)
                } else {
                    if t == 84 {
                        c.physical_key(Digit3, true);
                        c.physical_key(Digit3, false);
                    }
                    plate |= matches!(
                        t,
                        1 | 5 | 11 | 17 | 22 | 30 | 36 | 45 | 56 | 79 | 108 | 111 | 121 | 135 | 150
                    );
                    match t {
                        0..=83 => blend(aim, end, t as f32 / 17.),
                        84..=110 => blend(end, base, (t - 84) as f32 / 21.),
                        _ => blend(base, end, (t - 111) as f32 / 20.),
                    }
                };
                pan(&mut c.g, point);
                if !sand && t == 110 {
                    let hit = c.g.focus.context("Missed the back wall")?;
                    ensure!(
                        hit.p + hit.normal == gate,
                        "Plug hits {:?} not {gate:?}",
                        hit.p + hit.normal
                    );
                    ensure!(
                        c.g.world.depth(gate) == 1
                            && c.g.world.get(p) == Tide
                            && c.g.world.depth(p) == 0
                    );
                    c.button(Right, true);
                    c.button(Right, false);
                    ensure!(c.g.world.get(gate) == Amber && c.g.pack.count(Amber) == 1);
                    placed = true;
                }
            }
            for _ in 0..4 {
                c.update(STEP);
                if broken.is_none() && c.g.world.get(gate) != Boards {
                    broken = Some(frame);
                    c.button(Left, false);
                    plate = true;
                }
                if sand {
                    ensure!(account(&c.g, p) == 3, "Sand conservation at {frame}");
                }
            }
            let flow = c.g.world.bank().flow.len();
            max_flow = max_flow.max(flow);
            let low = c.g.world.moving_sand().next();
            if first.is_none()
                && if sand {
                    low.is_some_and(|(_, h)| h > 0.1 && h < 0.9)
                } else {
                    flow == 3
                }
            {
                ensure!(if sand {
                    c.g.world.moving_sand().count() == 3
                } else {
                    c.g.world.depth(gate) == 1
                });
                first = Some(frame);
                reread(&mut c, &dir)?;
                reads += 1;
                plate = true;
            }
            if placed && !read_drain && flow > 0 && flow < max_flow {
                reread(&mut c, &dir)?;
                reads += 1;
                read_drain = true;
                plate = true;
            }
            // Let each edited terrain cut finish before comparing its
            // silhouette with the independently animated moving meshes.
            if c.g.world.stamp != last {
                c.r.synchronize(&mut c.g.world, true);
                last = c.g.world.stamp;
            }
            track.frame(&c.g, 30);
            c.draw(&view);
            if film || plate {
                let rgba = c.r.pixels(&texture)?;
                if film {
                    pipe.write_all(&rgba)?;
                }
                if plate {
                    render::png(
                        &folder.join(format!("{frames:04}-{name}-{frame:03}.png")),
                        1280,
                        720,
                        &rgba,
                    )?;
                }
            }
            frames += 1;
        }
        let b = broken.context("Board did not break")?;
        let f = first.context("No intermediate state")?;
        reread(&mut c, &dir)?;
        reads += 1;
        if sand {
            ensure!(account(&c.g, p) == 3 && c.g.world.moving_sand().next().is_none());
            for n in -3..=3 {
                ensure!(c.g.world.get(p + n * UP) == if n < 0 { Sand } else { Air });
            }
        } else {
            ensure!(max_flow == if other { 14 } else { 7 }, "Peak {max_flow}");
            ensure!(
                read_drain && placed && c.g.world.get(gate) == Amber && c.g.pack.count(Amber) == 1
            );
            ensure!(
                c.g.world.bank().flow.is_empty()
                    && c.g.world.get(p) == Tide
                    && c.g.world.depth(p) == 0
            );
        }
        let msg = format!(
            "{name} gate {gate:?}, broke frame {b}; in-motion reopen frame {f}; {reads} disk reopens; peak current {max_flow}; {}. {duration} frames.\n",
            if sand {
                "three settled, none loose"
            } else {
                "one source, paid plug, clear downstream"
            }
        );
        eprint!("{msg}");
        report.push_str(&msg);
    }
    pipe.flush()?;
    c.r.wait()?;
    track.write(&folder.join("score.wav"))?;
    report.push_str(&format!("{frames} frames, 30 Hz.\n"));
    std::fs::write(folder.join("flume.txt"), report)?;
    Ok(())
}
