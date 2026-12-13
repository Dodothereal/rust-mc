//! Paired render probes. All edits, clocks, camera positions and walls here
//! are deliberately staged. See rain_route for an unmodified expedition.
use crate::{
    audio::Track,
    catalogue::Kind::{self, *},
    client::Client,
    mesh::Geometry,
    proof::memory,
    render::{View, png},
    sim::{Game, Pane},
    terrain::SEED,
};
use anyhow::{Result, ensure};
use glam::{IVec3, Vec3, ivec3, vec3};
use std::{fmt::Write as _, fs, path::Path, time::Instant};

const W: u32 = 1280;
const H: u32 = 720;
const DECK: i32 = 42;
const EAVE: i32 = 47;

fn set(c: &mut Client, p: IVec3, k: Kind) -> Result<()> {
    let w = &mut c.g.world;
    ensure!(
        w.get(p) == k || w.edit(p, k),
        "invalid lab placement {p:?} {k:?}"
    );
    Ok(())
}
fn room(c: &mut Client, window: Kind, skylight: Kind, enclosed: bool) -> Result<()> {
    for z in -4i32..=4 {
        for x in -4i32..=4 {
            let at = |y| ivec3(x, y, z);
            let edge = x.abs() == 4 || z.abs() == 4;
            let pillar = x.abs() == 4 && z.abs() == 4;
            let trim = if pillar { Cedar } else { Ivory };
            let floor = if edge {
                Masonry
            } else if z == -2 && x.abs() == 2 {
                Turf
            } else {
                Boards
            };
            set(c, at(DECK), floor)?;
            for y in DECK + 1..EAVE {
                let surface = if !enclosed {
                    Air
                } else if z == -4 && x.abs() < 3 && y < EAVE - 1 {
                    window
                } else if edge {
                    if y == DECK + 1 || y == EAVE - 1 {
                        Boards
                    } else {
                        trim
                    }
                } else if y == DECK + 1 && z == -2 && x.abs() == 2 {
                    Bush
                } else if y == EAVE - 1 && z == -3 && x.abs() == 3 {
                    Lamp
                } else {
                    Air
                };
                set(c, at(y), surface)?;
            }
            set(
                c,
                at(EAVE),
                if !enclosed {
                    Air
                } else if x.abs() <= 2 && z.abs() <= 2 {
                    skylight
                } else {
                    Boards
                },
            )?;
        }
    }
    c.r.synchronize(&mut c.g.world, true);
    Ok(())
}
fn draw(c: &mut Client, frame: &wgpu::TextureView, v: View) {
    let empty = Geometry::default();
    let ui = egui::FullOutput {
        pixels_per_point: 1.,
        ..Default::default()
    };
    c.r.draw(frame, &mut c.g.world, v, &empty, &empty, ui);
}
fn pair(
    c: &mut Client,
    dir: &Path,
    name: &str,
    v: View,
    visible: bool,
    out: &mut String,
) -> Result<()> {
    let t = c.r.picture();
    let frame = t.create_view(&Default::default());
    c.r.withhold_drops = false;
    draw(c, &frame, v);
    let shown = c.r.pixels(&t)?;
    c.r.withhold_drops = true;
    draw(c, &frame, v);
    let base = c.r.pixels(&t)?;
    c.r.withhold_drops = false;
    let mut changed = 0usize;
    let mut max = 0;
    for (a, b) in shown.as_chunks::<4>().0.iter().zip(base.as_chunks::<4>().0) {
        let delta = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap();
        max = max.max(delta);
        changed += usize::from(delta > 1);
    }
    png(&dir.join(format!("{name}.png")), W, H, &shown)?;
    png(
        &dir.join("control").join(format!("{name}.png")),
        W,
        H,
        &base,
    )?;
    writeln!(out, "{name},{changed},{max},{visible}")?;
    eprintln!("{name}: {changed} pixels; peak {max}");
    ensure!(
        if visible {
            changed > 100 && max > 5
        } else {
            changed == 0 && max <= 1
        },
        "unexpected rain mask {name}: {changed} / {max}"
    );
    Ok(())
}
fn bench(c: &mut Client, v: View) -> Result<String> {
    let t = c.r.picture();
    let frame = t.create_view(&Default::default());
    let mut ms = [vec![], vec![]];
    let mut report = String::from(
        "1280x720, quality 2, staged deck, resident meshes, offscreen Metal fence after each draw, paired storm/no particles. Not live FPS.\n",
    );
    for i in 0..132 {
        for j in [i % 2, (i + 1) % 2] {
            let view = View {
                time: v.time + i as f32 / 60.,
                ..v
            };
            c.r.withhold_drops = j == 0;
            let start = Instant::now();
            draw(c, &frame, view);
            c.r.wait()?;
            if i >= 12 {
                ms[j].push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
    }
    c.r.withhold_drops = false;
    for (mut times, label) in ms.into_iter().zip(["control", "streaks"]) {
        times.sort_by(f64::total_cmp);
        writeln!(
            report,
            "{label}: n={} p50={:.3} ms p95={:.3} ms p99={:.3} ms",
            times.len(),
            times[59],
            times[113],
            times[118]
        )?;
    }
    Ok(report)
}
pub fn lab(dir: &Path) -> Result<()> {
    fs::create_dir(dir)?;
    fs::create_dir(dir.join("control"))?;
    let mut c = memory(W, H)?;
    c.g = Game::new(SEED, false);
    c.g.pane = Pane::Play;
    c.g.during_title = false;
    c.g.world.fill(5);
    c.g.prefs.weather = true;
    c.g.prefs.quality = 2;
    c.g.player.p = vec3(0.5, DECK as f32 + 1.001, 2.5);
    c.g.played = 215.;
    c.g.time = 218.73;
    c.g.clock = 0.402;
    c.g.refresh_weather();
    c.g.cues.clear();
    let mut report =
        String::from("name,changed_rgb_pixels_over_one,peak_channel_delta,expected_visible\n");
    let mut hud = c.journal.draw(&c.r.ctx, &mut c.g, [W, H]);
    c.r.sync_atlas(&mut hud.textures_delta);
    c.r.free_atlas(&mut hud.textures_delta);
    let v = c.g.view();
    ensure!(v.storm > 0.995 && v.quality == 2);
    let aim = |d: Vec3| View {
        forward: d.normalize(),
        ..v
    };
    let across = aim(vec3(0.067, -0.13, -1.));
    let up = aim(vec3(0.08, 0.87, -0.72));
    let down = aim(vec3(0., -0.81, -0.64));
    let mut track = Track::default();
    room(&mut c, Air, Air, false)?;
    pair(&mut c, dir, "01-open", across, true, &mut report)?;
    pair(&mut c, dir, "02-deck", down, true, &mut report)?;
    pair(
        &mut c,
        dir,
        "03-clear",
        View {
            storm: 0.,
            ..across
        },
        false,
        &mut report,
    )?;
    let timing = bench(&mut c, across)?;
    fs::write(dir.join("timing.txt"), timing)?;
    for _ in 0..90 {
        track.frame(&c.g, 30)
    }
    room(&mut c, Ivory, Boards, true)?;
    ensure!(!c.g.world.receives_rain(ivec3(0, 43, 1)));
    pair(&mut c, dir, "04-sealed", across, false, &mut report)?;
    pair(&mut c, dir, "05-dry-floor", down, false, &mut report)?;
    pair(&mut c, dir, "06-timber", up, false, &mut report)?;
    for _ in 0..90 {
        track.frame(&c.g, 30)
    }
    room(&mut c, Air, Boards, true)?;
    pair(&mut c, dir, "07-window", across, true, &mut report)?;
    room(&mut c, Bellglass, Bellglass, true)?;
    ensure!(!c.g.world.receives_rain(ivec3(0, 43, 1)));
    pair(&mut c, dir, "08-panes", across, true, &mut report)?;
    pair(&mut c, dir, "09-bellglass", up, true, &mut report)?;
    pair(&mut c, dir, "10-below-glass", down, false, &mut report)?;
    for _ in 0..90 {
        track.frame(&c.g, 30)
    }
    room(&mut c, Ivory, Air, true)?;
    ensure!(c.g.world.receives_rain(ivec3(0, 43, 1)));
    pair(&mut c, dir, "11-vent", up, true, &mut report)?;
    pair(&mut c, dir, "12-exposed", down, true, &mut report)?;
    for _ in 0..90 {
        track.frame(&c.g, 30)
    }
    track.write(&dir.join("exposure.wav"))?;
    fs::write(dir.join("measure.csv"), report)?;
    Ok(())
}
