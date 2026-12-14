//! Offscreen fixtures. No save folder, account, display or desktop input.
//! CAIRNCURRENT_VISTA_DIR=captures/review cargo test --release --offline --locked
//! render::vistas_tests -- --ignored --test-threads=1 --nocapture
use super::*;
use crate::{catalogue::Kind, client::Client, proof, sim::Pane};
use glam::{ivec3, vec3};
use std::{fs, path::PathBuf, time::Instant};
use winit::{event::MouseButton, keyboard::KeyCode::*};

fn directory() -> Result<PathBuf> {
    let d = std::env::var_os("CAIRNCURRENT_VISTA_DIR")
        .context("set CAIRNCURRENT_VISTA_DIR to an empty captures subdirectory")?;
    let dir = PathBuf::from(d);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn tap(c: &mut Client, code: winit::keyboard::KeyCode) {
    c.physical_key(code, true);
    c.physical_key(code, false);
    c.update(1. / 60.);
}

fn elapsed(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.
}

#[test]
#[ignore = "explicit Metal/Vulkan/DX12 timing run; no real desktop input"]
fn input_receipt() -> Result<()> {
    let dir = directory()?;
    let t0 = Instant::now();
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    let mut c = proof::memory(1920, 1080)?;
    let init = elapsed(t0);
    let frame = c.r.picture();
    let target = frame.create_view(&Default::default());
    c.draw(&target);
    c.r.wait()?;
    let title = elapsed(t0);
    let elapsed_wall = std::env::var("CAIRNCURRENT_START_NS")
        .ok()
        .and_then(|v| v.parse::<u128>().ok())
        .and_then(|start| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_nanos()
                .checked_sub(start)
        })
        .map(|ns| ns as f64 / 1e6);
    let key = Instant::now();
    tap(&mut c, KeyB);
    anyhow::ensure!(c.g.pane == Pane::Play && c.g.creative);
    let ready = elapsed(key);
    c.draw(&target);
    c.r.wait()?;
    let first = elapsed(key);
    let (batches, bytes) =
        c.r.vistas
            .receipt(&c.g.world)
            .context("incomplete scenery")?;
    let loaded = c.g.world.chunks.len();
    let visible = c.r.patches.len();
    let stamp = c.g.world.stamp;
    tap(&mut c, Digit4);
    c.g.look(47., 185.);
    let at = ivec3(0, 16, 2);
    anyhow::ensure!(c.g.world.get(at) == Kind::Air);
    c.button(MouseButton::Right, true);
    c.update(1. / 60.);
    c.button(MouseButton::Right, false);
    anyhow::ensure!(
        c.g.world.stamp > stamp && c.g.world.get(at) == Kind::Boards,
        "placement missed {:?} {:?} {:?}",
        c.g.focus,
        c.g.pack.active(),
        c.g.world.changes[0]
    );
    let click = elapsed(key);
    c.draw(&target);
    c.r.wait()?;
    let echoed = elapsed(key);
    let mut frames = 2;
    let budget = crate::world::ring(c.g.world.center, c.g.world.radius).len();
    while c.r.patches.len() != budget || !c.g.world.dirty.is_empty() || c.r.pending_meshes() != 0 {
        c.update(1. / 60.);
        c.draw(&target);
        c.r.wait()?;
        frames += 1;
        anyhow::ensure!(frames < 1200, "stream failed to settle");
    }
    let settle = elapsed(key);
    let launch = match elapsed_wall {
        Some(ms) => format!(
            "process start to title {ms:.3}, input {:.3}, world frame {:.3}, board placement {:.3}, GPU finished {:.3}, settled {:.3} ms",
            ms + ready,
            ms + first,
            ms + click,
            ms + echoed,
            ms + settle
        ),
        None => "not collected".into(),
    };
    let report = format!(
        "{} · 1920×1080 · quality {} · seed {} · {:?}\nFenced offscreen, no present or vsync; timings in ms, fresh process not a cold OS cache.\nWall clock plus measured action intervals: {launch}.\nFrom harness start: renderer + title world {init:.3}, title frame {title:.3}\nFrom KeyB: accepts input {ready:.3}, world frame incl. 100-chunk outer relief ({batches} batches, {bytes} B) {first:.3} ({visible} detailed meshes / {loaded} sim chunks), right-click placed board {click:.3}, updated GPU frame {echoed:.3}\nDetail radius {} · settled {budget} chunks after {frames} frames in {settle:.3} ms.\n",
        c.r.gpu_name, c.g.prefs.quality, c.g.world.seed, c.g.world.edition, c.g.world.radius
    );
    println!("{report}");
    fs::write(dir.join("startup.txt"), report)?;
    let pixels = c.r.pixels(&frame)?;
    png(&dir.join("right-click.png"), 1920, 1080, &pixels)?;
    Ok(())
}

fn bare(r: &mut Renderer, w: &mut World, v: View, frame: &Texture) -> Result<Vec<u8>> {
    let empty = Geometry::default();
    let hud = egui::FullOutput {
        pixels_per_point: 1.,
        ..Default::default()
    };
    r.draw(
        &frame.create_view(&Default::default()),
        w,
        v,
        &empty,
        &empty,
        hud,
    );
    r.pixels(frame)
}

fn camera(eye: Vec3, dir: Vec3, clock: f32) -> View {
    View {
        eye,
        origin: crate::meridian::origin(eye),
        forward: dir.normalize(),
        clock,
        time: 16.5,
        ..Default::default()
    }
}

#[test]
#[ignore = "same camera comparisons on a real graphics device"]
fn pictures() -> Result<()> {
    let dir = directory()?;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    let mut c = proof::memory(1280, 720)?;
    tap(&mut c, KeyB);
    proof::prewarm(&mut c);
    let frame = c.r.picture();
    c.draw(&frame.create_view(&Default::default()));
    let cameras = [
        (
            "breakthrough",
            camera(
                vec3(8.5, 17.64, -6.5),
                vec3(0.5575993, 0.53610283, 0.6337798),
                0.64,
            ),
        ),
        (
            "thicket",
            camera(
                vec3(8.5, 17.64, -4.5),
                vec3(0.5575993, 0.53610283, 0.6337798),
                0.64,
            ),
        ),
        (
            "fern",
            camera(
                vec3(-33.5, 12.64, -6.5),
                vec3(-0.3667217, 0.045168586, -0.92923355),
                0.304,
            ),
        ),
        (
            "reed",
            camera(
                vec3(-27.5, 10.64, -2.5),
                vec3(-0.3667217, 0.045168586, -0.92923355),
                0.304,
            ),
        ),
        (
            "rivulet",
            camera(
                vec3(16.5, 12.64, -4.5),
                vec3(-0.3667217, 0.045168586, -0.92923355),
                0.304,
            ),
        ),
        (
            "blossom",
            camera(
                vec3(-13.5, 14.64, -2.5),
                vec3(0.5575993, 0.53610283, 0.6337798),
                0.64,
            ),
        ),
        (
            "arrival",
            camera(vec3(0.5, 17.60, 5.5), vec3(-0.15, 0.05, -1.), 0.313),
        ),
        (
            "flower",
            camera(vec3(9.5, 17.6, 4.5), vec3(-0.35, 0.56, -1.), 0.366),
        ),
        (
            "orchard",
            camera(vec3(1., 17.6, 6.), vec3(-0.64, 0.59, -1.), 0.376),
        ),
        (
            "needles",
            camera(vec3(-5., 17.6, 1.), vec3(-0.49, 0.38, -1.), 0.335),
        ),
        (
            "shore",
            camera(vec3(7.7, 27.5, -5.8), vec3(-38.7, -6.2, -31.2), 0.3),
        ),
        (
            "wind",
            camera(vec3(0., 92., 0.), vec3(-0.17, -0.205, -1.), 0.34),
        ),
        (
            "basin",
            camera(vec3(0., 73., 0.), vec3(0.28, -0.27, 1.), 0.474),
        ),
        (
            "amber",
            camera(vec3(-37., 46., -30.), vec3(0.43, -0.12, 1.), 0.707),
        ),
        (
            "high",
            camera(vec3(0., 137., 0.), vec3(-0.22, -0.23, -1.), 0.4),
        ),
    ];
    for (name, v) in cameras {
        let pixels = bare(&mut c.r, &mut c.g.world, v, &frame)?;
        png(&dir.join(format!("{name}.png")), 1280, 720, &pixels)?;
        c.r.mute_shafts = true;
        let control = bare(&mut c.r, &mut c.g.world, v, &frame)?;
        c.r.mute_shafts = false;
        png(&dir.join(format!("{name}-no-air.png")), 1280, 720, &control)?;
        if name == "high" {
            let mut total = Vec::new();
            for radius in [10, 80, 99] {
                c.r.relief_cutoff = Some((radius * SIDE) as f32);
                let cropped = bare(&mut c.r, &mut c.g.world, v, &frame)?;
                c.r.relief_cutoff = None;
                png(&dir.join(format!("high-{radius}.png")), 1280, 720, &cropped)?;
                let changed = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(cropped.as_chunks::<4>().0)
                    .filter(|(a, b)| a != b)
                    .count();
                println!("range 100 vs {radius}: {changed} changed pixels");
                total.push(changed);
            }
            anyhow::ensure!(
                total[0] > total[1] && total[1] > total[2] && total[2] > 0,
                "unexpected LOD coverage: {total:?}"
            );
        }
        let n = pixels
            .iter()
            .zip(control.iter())
            .filter(|(a, b)| a.abs_diff(**b) > 12)
            .count();
        let max = pixels
            .iter()
            .zip(control.iter())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        if name == "breakthrough" {
            let (count, peak) = changed(&pixels, &control);
            anyhow::ensure!(
                count > 20_000 && peak > 55,
                "canopy volume too faint: {count} {peak}"
            );
        }
        println!("{name}: channels changed > 12 = {n}; peak delta {max}");
    }
    Ok(())
}

#[test]
#[ignore = "offscreen first-mesh comparison against complete scenery"]
fn approach_windows() -> Result<()> {
    let dir = directory()?;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    let mut c = proof::memory(1280, 720)?;
    let preview = c.g.view();
    tap(&mut c, Enter);
    proof::prewarm(&mut c);
    let frame = c.r.picture();
    let mut log =
        "case\tall_rgb_error_radial\tall_rgb_error_biased\tradial_pixels\tbiased_pixels\n"
            .to_string();
    c.draw(&frame.create_view(&Default::default()));
    let mut totals = [0_u64; 2];
    let mut exact = World::charted(
        c.g.world.seed,
        c.g.world.realm,
        c.g.world.center,
        c.g.world.radius,
        Default::default(),
        c.g.world.edition,
    );
    let pristine = exact.dirty.clone();
    for i in 0..10 {
        let mut v = c.g.view();
        if i >= 2 {
            let (x, z) = ((i - 2) as f32 * std::f32::consts::TAU / 8.).sin_cos();
            v.forward = vec3(x, -0.05, z).normalize();
        }
        let target = (if i == 0 { preview } else { v }).landing_bias(&exact);
        c.r.last_sun = Vec3::ZERO;
        let reference = bare(&mut c.r, &mut c.g.world, v, &frame)?;
        if i == 0 {
            png(&dir.join("landing-full.png"), 1280, 720, &reference)?;
        }
        let mut errors = [0_u64; 2];
        let mut major = [0_usize; 2];
        for (index, direction) in [glam::Vec2::ZERO, target].into_iter().enumerate() {
            exact.dirty = pristine.clone();
            let keys = exact.take_opening(direction);
            let mut parked = std::mem::take(&mut c.r.patches);
            for k in keys {
                let p = (k.x, k.y);
                c.r.patches
                    .insert(p, parked.remove(&p).context("opening patch absent")?);
            }
            c.r.last_sun = Vec3::ZERO;
            let reduced = bare(&mut c.r, &mut c.g.world, v, &frame)?;
            anyhow::ensure!(c.r.patches.len() == 37);
            c.r.patches.append(&mut parked);
            if i == 0 {
                png(
                    &dir.join(if index == 0 {
                        "landing-radial.png"
                    } else {
                        "landing-forward.png"
                    }),
                    1280,
                    720,
                    &reduced,
                )?;
            }
            for (p, q) in reference
                .as_chunks::<4>()
                .0
                .iter()
                .zip(reduced.as_chunks::<4>().0)
            {
                let e = [0, 1, 2].map(|j| p[j].abs_diff(q[j]));
                errors[index] += e.iter().map(|&x| x as u64).sum::<u64>();
                major[index] += usize::from(e.iter().any(|&diff| diff >= 18));
            }
            totals[index] += errors[index];
        }
        log += &format!(
            "{i}\t{}\t{}\t{}\t{}\n",
            errors[0], errors[1], major[0], major[1]
        );
    }
    println!("{log}Radial {}, proposed {}", totals[0], totals[1]);
    fs::write(dir.join("approach.tsv"), log)?;
    anyhow::ensure!(totals[1] < totals[0]);
    Ok(())
}

fn changed(a: &[u8], b: &[u8]) -> (usize, u8) {
    let changes = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .map(|(x, y)| x[0].abs_diff(y[0]));
    let n = changes.clone().filter(|v| *v >= 18).count();
    (n, changes.max().unwrap_or_default())
}
#[test]
#[ignore = "same enclosed room and camera; switch only the roof"]
fn roof_controls() -> Result<()> {
    let dir = directory()?;
    let mut c = proof::memory(768, 432)?;
    tap(&mut c, KeyB);
    let frame = c.r.picture();
    let w = &mut c.g.world;
    let centre = ivec3(8, 68, 8);
    let size = 6;
    for z in -size..=size {
        for y in -size..size {
            for x in -size..=size {
                let p = ivec3(x, y, z);
                if p.abs().max_element() == size {
                    assert!(w.edit(centre + p, Kind::Boards));
                }
            }
        }
    }
    proof::prewarm(&mut c);
    c.draw(&frame.create_view(&Default::default()));
    let eye = centre.as_vec3() + Vec3::splat(0.5);
    let view = camera(eye, vec3(-0.2, 0.27, -1.), 0.403);
    for (name, k) in [
        ("sealed", Kind::Boards),
        ("porous", Kind::Leaves),
        ("aperture", Kind::Air),
    ] {
        for z in -size..=size {
            for x in -size..=size {
                let at = centre + ivec3(x, size, z);
                if k == Kind::Air && (x.abs() > 1 || !(-5..=-3).contains(&z)) {
                    continue;
                }
                assert!(c.g.world.edit(at, k));
            }
        }
        c.r.synchronize(&mut c.g.world, true);
        let lit = bare(&mut c.r, &mut c.g.world, view, &frame)?;
        c.r.mute_shafts = true;
        let muted = bare(&mut c.r, &mut c.g.world, view, &frame)?;
        c.r.mute_shafts = false;
        png(&dir.join(format!("room-{name}.png")), 768, 432, &lit)?;
        png(
            &dir.join(format!("room-{name}-no-air.png")),
            768,
            432,
            &muted,
        )?;
        let (n, peak) = changed(&lit, &muted);
        println!("{name}: {n} pixels with red Δ≥18, peak {peak}");
        if k == Kind::Boards {
            anyhow::ensure!(n == 0, "light leaking through solid wall");
        } else {
            anyhow::ensure!(n > 32, "expected a visible path");
        }
    }
    for dark in [
        View {
            clock: 0.87,
            ..view
        },
        View { quality: 0, ..view },
        View { water: 1., ..view },
        View { storm: 1., ..view },
    ] {
        let a = bare(&mut c.r, &mut c.g.world, dark, &frame)?;
        c.r.mute_shafts = true;
        let b = bare(&mut c.r, &mut c.g.world, dark, &frame)?;
        c.r.mute_shafts = false;
        anyhow::ensure!(a == b, "disabled solar pass changed the frame");
    }
    Ok(())
}

/// Optional raw film sink. `mkfifo "$CAIRNCURRENT_VISTA_DIR/vista.rgba"`,
/// start a reader (tools/encode-film.swift; 1280x720 RGBA, 30 Hz), then
/// run only this ignored test with the same directory. Never open a save.
#[cfg(unix)]
#[test]
#[ignore = "optional camera study; start the raw RGBA reader first"]
fn moving_study() -> Result<()> {
    use std::{io::Write, os::unix::fs::FileTypeExt};
    let dir = directory()?;
    let sink = dir.join("vista.rgba");
    if !sink.try_exists()? {
        println!("No vista.rgba pipe. Skipping optional camera study.");
        return Ok(());
    }
    anyhow::ensure!(
        fs::symlink_metadata(&sink)?.file_type().is_fifo(),
        "expected a named pipe"
    );
    let mut pipe = fs::OpenOptions::new().write(true).open(sink)?;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    let mut c = proof::memory(1280, 720)?;
    tap(&mut c, KeyB);
    proof::prewarm(&mut c);
    let frame = c.r.picture();
    c.draw(&frame.create_view(&Default::default()));
    for index in 0..540 {
        let lerp = |a, b| {
            let t = (index - a) as f32 / (b - a) as f32;
            t * t * (3. - 2. * t)
        };
        let mut v = match index {
            0..150 => {
                let t = lerp(0, 149);
                camera(
                    vec3(8.55 - 0.31 * t, 17.55 + 0.12 * t, -6.95 + t * 2.35),
                    vec3(0.59 - 0.12 * t, 0.46 + 0.16 * t, 0.634),
                    0.638 + 0.004 * t,
                )
            }
            150..270 => {
                let t = lerp(150, 269);
                camera(
                    vec3(-33.8 + t * 0.52, 12.58 + 0.14 * t, -6.08 - 0.8 * t),
                    vec3(-0.385 + t * 0.09, 0.07 - 0.115 * t, -0.93),
                    0.301 + 0.005 * t,
                )
            }
            270..390 => {
                let t = lerp(270, 389);
                let eye = vec3(11.9 - t * 12., 27.5 + t * 8., -6. - t * 3.);
                camera(eye, vec3(-24.6, 20.8, -39.) - eye, 0.303 + t * 0.006)
            }
            _ => {
                let t = lerp(390, 539);
                camera(
                    vec3(-4. + t * 14., 75. + t * 62., 11. - t * 16.),
                    vec3(-0.29 + t * 0.72, -0.19 - t * 0.156, -1.),
                    0.334 + t * 0.024,
                )
            }
        };
        v.time = 12. + index as f32 / 30.;
        let image = bare(&mut c.r, &mut c.g.world, v, &frame)?;
        if matches!(
            index,
            0 | 75 | 149 | 150 | 210 | 269 | 270 | 330 | 389 | 390 | 465 | 539
        ) {
            png(
                &dir.join(format!("study-{index:03}.png")),
                1280,
                720,
                &image,
            )?;
        }
        pipe.write_all(&image)?;
    }
    pipe.flush()?;
    Ok(())
}

#[test]
#[ignore = "workshop held material study, 1280 x 720"]
fn held_materials() -> Result<()> {
    let dir = directory()?;
    let mut c = proof::memory(1280, 720)?;
    tap(&mut c, KeyB);
    proof::prewarm(&mut c);
    let frame = c.r.picture();
    let view = frame.create_view(&Default::default());
    for (name, k, clock) in [
        ("dawn", Kind::Boards, 0.313),
        ("day", Kind::Boards, 0.47),
        ("night", Kind::Boards, 0.917),
        ("glow", Kind::Lamp, 0.91),
        ("gem", Kind::Glint, 0.83),
        ("highlight", Kind::Glint, 0.456),
    ] {
        c.g.clock = clock;
        *c.g.pack.selected_mut() = crate::pack::Stack::new(k, 1);
        c.draw(&view);
        png(
            &dir.join(format!("held-{name}.png")),
            1280,
            720,
            &c.r.pixels(&frame)?,
        )?;
    }
    Ok(())
}

/// Two former colour seams and optional held-out views. Keep the motion trace,
/// including its turn, eyepoint, wind and solar angle. Freeze at each stop
/// and remove one ring at a time *only* for the synthetic matched-camera
/// control, leaving the full-detail and fully simulated game unchanged.
#[test]
#[ignore = "offscreen 18/14/10/6-chunk matched-colour diagnostics"]
fn crown_handoff() -> Result<()> {
    let dir = directory()?;
    let mut c = proof::memory(1920, 1080)?;
    let t = c.r.picture();
    // Real menu initialization feeds the font atlas before any bare
    // target is drawn, even though no HUD is included in these controls.
    c.advance_hits();
    let mut receipt = String::new();
    let mut at = None;
    let more = std::env::var_os("CAIRNCURRENT_EXTENDED_GLADES").is_some();
    for tick in 0..=1427 {
        proof::traverse_step(&mut c, tick)?;
        // This is an unpaced pose comparison, not a streaming benchmark.
        // On a busy CPU the async queue can fall behind an unrendered
        // flight. Fill the next walking disc before it can clip the route.
        let k = c.g.world.center;
        if at != Some(k) {
            c.g.world.fill(2);
            at = Some(k);
        }
        let expected = match tick {
            548 => Vec3::new(-6.855, 71.450, -62.334),
            1427 => Vec3::new(156.445, 71.450, -281.302),
            881 if more => Vec3::new(0.95125, 71.4501, -177.00574),
            1201 if more => Vec3::new(108.3741, 71.4501, -224.20073),
            _ => continue,
        };
        let v = c.g.view();
        anyhow::ensure!(
            v.eye.distance(expected) < 0.002,
            "drift from frozen flight: {tick} {:?}",
            v.eye
        );
        let mut w = World::charted(
            c.g.world.seed,
            c.g.world.realm,
            k,
            18,
            Default::default(),
            c.g.world.edition,
        );
        w.epoch = c.r.epoch.wrapping_add(1);
        w.fill(18);
        c.r.synchronize(&mut w, true);
        let mut previous: Option<Vec<u8>> = None;
        let mut restore = std::collections::BTreeMap::new();
        let mut first = Vec::new();
        for r in [18, 14, 10, 6] {
            let resident: std::collections::BTreeSet<_> = crate::world::ring(k, r)
                .into_iter()
                .map(|q| (q.x, q.y))
                .collect();
            let retired: Vec<_> =
                c.r.patches
                    .keys()
                    .filter(|key| !resident.contains(*key))
                    .copied()
                    .collect();
            for key in retired {
                restore.insert(key, c.r.patches.remove(&key).unwrap());
            }
            c.r.still.invalidate();
            assert_eq!(resident.len(), c.r.detail_mesh_count());
            let image = bare(&mut c.r, &mut w, v, &t)?;
            let again = bare(&mut c.r, &mut w, v, &t)?;
            anyhow::ensure!(image == again, "unsteady ring {tick} {r}");
            if let Some(ref old) = previous {
                let changed = old
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(image.as_chunks::<4>().0)
                    .filter(|(a, b)| a != b)
                    .count();
                anyhow::ensure!(
                    changed > 1920 * 1080 / 400,
                    "expected over a quarter percent frame handoff at {tick} {r}: {changed}"
                );
                receipt += &format!(
                    "{tick} {r} {} patches {changed} changed pixels at {:?}, forward {:?}\n",
                    c.r.detail_mesh_count(),
                    v.eye,
                    v.forward
                );
            } else {
                first = image.clone();
            }
            png(
                &dir.join(format!("flight-{tick:04}-d{r:02}.png")),
                1920,
                1080,
                &image,
            )?;
            previous = Some(image);
        }
        c.r.patches.extend(restore);
        c.r.still.invalidate();
        let full = bare(&mut c.r, &mut w, v, &t)?;
        anyhow::ensure!(first == full, "non-deterministic restored shoreline");
    }
    fs::write(dir.join("handoff.txt"), receipt)?;
    Ok(())
}

// Exercise the same frozen eyes independently with full, compact then
// restored indices. Re-render the shadow map each time as well, so a warm
// depth texture cannot hide a missing occluder. Include an active storm,
// rain, opposite horizons, far offsets, a portal pair and the long-time
// fallback. These are deliberately 3-D comparisons without a HUD.
#[test]
#[ignore = "read back both index paths on the local graphics adapter"]
fn bearing_equivalence() -> Result<()> {
    let dir = directory()?;
    let mut c = proof::memory(1280, 720)?;
    c.advance_hits();
    let t = c.r.picture();
    let mut report = String::new();
    let mut comparisons = 0;
    for (realm, x, z, y) in [
        (Realm::Sound, 0, 0, 17.64),
        (Realm::Hollow, -6, 3, 24.7),
        (Realm::Orchard, 4, -5, 32.7),
        (Realm::Sound, -174019, 155105, 25.7),
    ] {
        let k = glam::ivec2(x, z);
        let mut w = World::charted(
            SEED,
            realm,
            k,
            8,
            Default::default(),
            crate::chart_house::generation(SEED),
        );
        w.epoch = c.r.epoch.wrapping_add(1);
        w.fill(8);
        c.r.synchronize(&mut w, true);
        let center = vec3((SIDE * x) as f32, y, (SIDE * z) as f32);
        for lane in 0..16 {
            let d = lane as f32 / 16. * std::f32::consts::TAU;
            let eye = center
                + vec3(
                    5.5 + d.cos() * 7.,
                    [0., 34., -6., 15.][lane % 4],
                    5.5 + d.sin() * 7.,
                );
            let mut v = camera(
                eye,
                vec3(d.cos(), [0.2, -0.8, 0.65, -0.14][lane % 4], d.sin()),
                (lane as f32 + 0.07) / 16.,
            );
            v.quality = [0, 2, 1, 3][(lane + lane / 4) % 4];
            v.storm = [0., 0.35, 1., 1.][(lane + lane / 3) % 4];
            v.time = match lane {
                13 => 32768.,
                14 => 32769.,
                _ => 1.31 + lane as f32 * 0.194,
            };
            v.slide(vec3(-0.049, 0., 0.035));
            let mut ref_pixels = Vec::new();
            let mut sizes = [0; 3];
            for (step, whole) in [true, false, true].into_iter().enumerate() {
                c.r.last_sun = Vec3::ZERO;
                c.r.still.invalidate();
                c.r.whole_patches = whole;
                let image = bare(&mut c.r, &mut w, v, &t)?;
                sizes[step] = c.r.triangles;
                if step == 0 {
                    ref_pixels = image;
                } else {
                    let diffs = ref_pixels
                        .iter()
                        .zip(&image)
                        .filter(|(a, b)| a != b)
                        .count();
                    anyhow::ensure!(
                        diffs == 0 && ref_pixels.len() == image.len(),
                        "indices change pixels at {realm:?} {k} lane {lane} step {step}: {diffs} channels"
                    );
                    comparisons += 1;
                }
            }
            anyhow::ensure!(
                sizes[0] == sizes[2] && sizes[0] >= sizes[1],
                "index restoration: {sizes:?}"
            );
            if lane == 14 {
                assert_eq!(sizes[0], sizes[1]);
            }
            if lane == 1 && realm == Realm::Sound {
                assert!(sizes[0] > sizes[1]);
            }
            report += &format!(
                "{realm:?} {x} {z} {lane} {} {} {}\n",
                sizes[0], sizes[1], sizes[2]
            );
        }
    }
    assert_eq!(comparisons, 128);
    fs::write(dir.join("order.txt"), report)?;
    Ok(())
}
