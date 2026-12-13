//! Exact rendering, activity and cost oracles for the retained 3D surfaces.
//! This is an offscreen probe of the real client. No desktop events or saves.
use super::*;
use crate::{
    catalogue::Kind::*,
    client::Client,
    pack::{CAPACITY, Stack},
    proof,
    sim::{Action, Pane, STEP},
};
use anyhow::ensure;
use glam::{IVec2, Quat, ivec3, vec3};
use std::path::Path;
use winit::{
    event::MouseButton::{self, Left, Right},
    keyboard::KeyCode::{self, *},
};

fn cube(position: Vec3, colour: u32, flags: u8) -> Geometry {
    let mut m = Geometry::default();
    m.cuboid(
        position,
        Vec3::splat(0.17),
        Quat::IDENTITY,
        colour,
        Air,
        flags,
    );
    m
}
#[test]
fn surfaces_are_never_matched_by_a_lossy_key() {
    let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 6, Default::default());
    let mut f = Frame::zeroed();
    let mut cache = still::Still::default();
    let empty = Geometry::default();
    let mut dynamic = cube(Vec3::ZERO, 0x293d53, 0);
    let same = |c: &mut still::Still, f: &Frame, w: &World, v: [&Geometry; 3]| {
        c.matches_or_replace(f, w, [800, 480], v)
    };
    assert!(!same(&mut cache, &f, &w, [&dynamic, &empty, &empty]));
    assert!(same(&mut cache, &f, &w, [&dynamic, &empty, &empty]));
    // Identical concatenation, but a world cube cannot stand in for the glove.
    assert!(!same(&mut cache, &f, &w, [&empty, &dynamic, &empty]));
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    assert!(same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    dynamic.indices.swap(7, 8);
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    dynamic.vertices[2].pickup(0.13);
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    f.trail[11][3] = -0.;
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    f.eye[3] = f32::from_bits(1);
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    w.epoch += 1;
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    w.stamp += 1;
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    assert!(same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    assert!(!cache.matches_or_replace(&f, &w, [801, 480], [&empty, &empty, &dynamic]));
    cache.invalidate();
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
    let huge = Geometry {
        vertices: Vec::new(),
        indices: vec![0; 2_097_153],
    };
    assert!(!same(&mut cache, &f, &w, [&huge, &empty, &dynamic]));
    assert!(!same(&mut cache, &f, &w, [&huge, &empty, &dynamic]));
    assert!(!same(&mut cache, &f, &w, [&empty, &empty, &dynamic]));
}

fn tap(c: &mut Client, k: KeyCode) {
    c.physical_key(k, true);
    c.physical_key(k, false);
    c.update(STEP);
}
fn click(c: &mut Client, b: MouseButton) {
    c.button(b, true);
    c.button(b, false);
}
fn hover(c: &mut Client, a: Action) {
    let center = c
        .journal
        .hits
        .iter()
        .find(|x| x.1 == a)
        .expect("missing drawn well")
        .0
        .center();
    let q = c.journal.scale;
    c.pointer(center.x * q, center.y * q);
    assert_eq!(c.g.hover, a);
}
fn read(c: &mut Client, tag: &str, expected: bool) -> Result<Vec<u8>> {
    let image = c.r.picture();
    c.draw(&image.create_view(&Default::default()));
    let data = c.r.pixels(&image)?;
    ensure!(
        c.r.retained_world == expected,
        "{tag}: expected retained={expected}, got {}; dirty={} pending={}",
        c.r.retained_world,
        c.g.world.dirty.len(),
        c.r.pending_meshes()
    );
    Ok(data)
}
fn compare(a: &[u8], b: &[u8], tag: &str) -> Result<()> {
    ensure!(a.len() == b.len(), "{tag}: image size mismatch");
    if a != b {
        let n = a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0.iter())
            .filter(|(p, q)| p != q)
            .count();
        bail!("{tag}: {n} pixels differ from forced redraw")
    }
    Ok(())
}
fn forced(c: &mut Client, tag: &str, expected: bool, root: &Path) -> Result<Vec<u8>> {
    let frame = read(c, tag, expected)?;
    let hits = c.journal.hits.clone();
    c.r.still.invalidate();
    let full = read(c, tag, false)?;
    compare(&frame, &full, tag)?;
    assert_eq!(hits, c.journal.hits, "{tag}: hit regions changed");
    let again = read(c, tag, true)?;
    compare(&frame, &again, tag)?;
    assert_eq!(hits, c.journal.hits, "{tag}: second hit regions changed");
    let [w, h] = c.r.native;
    png(&root.join(format!("{tag}.png")), w, h, &frame)?;
    println!(
        "{tag} {w}x{h} original retained {expected}, forced fresh, second retained; {} exact pixels x2, {} hits",
        w * h,
        hits.len()
    );
    Ok(frame)
}
fn different(a: &[u8], b: &[u8], reason: &str) -> Result<()> {
    let n = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0.iter())
        .filter(|(p, q)| p != q)
        .count();
    ensure!(n > 20, "{reason}: expected visible change, got {n} pixels");
    println!("{reason}: {n} changed pixels");
    Ok(())
}

#[test]
#[ignore = "offscreen exact framebuffer and input check. Set CAIRNCURRENT_STILL_DIR to a fresh directory."]
fn client_overlays_keep_drawing_and_discard_changed_worlds() -> Result<()> {
    let path = std::env::var_os("CAIRNCURRENT_STILL_DIR").context("missing output folder")?;
    let out = Path::new(&path);
    std::fs::create_dir(out)?;
    let c = &mut proof::memory(1024, 640)?;
    read(c, "title", false)?;
    tap(c, Enter);
    ensure!(c.g.pane == Pane::Play);
    proof::prewarm(c);
    // Stock the interaction fixture once; all subsequent movement uses the
    // application's pointer and keyboard entry points.
    for (i, k, n) in [(0, Store, 1), (9, Cedar, 8), (10, Amber, 12)] {
        c.g.pack.slots[i] = Stack::new(k, n);
    }
    c.pointer(0., 0.);
    read(c, "play", false)?;
    read(c, "stationary play", false)?;
    tap(c, KeyE);
    let pack = forced(c, "01-pack", false, out)?;
    hover(c, Action::Slot(9));
    let hovered = forced(c, "02-hover", true, out)?;
    different(&pack, &hovered, "hover")?;
    click(c, Right);
    assert_eq!(c.g.pack.hand, Stack::new(Cedar, 4));
    let split = forced(c, "03-split", true, out)?;
    different(&hovered, &split, "split")?;
    hover(c, Action::Slot(11));
    click(c, Left);
    assert_eq!(c.g.pack.slots[11], Stack::new(Cedar, 4));
    assert_eq!(c.g.pack.count(Cedar), 8);
    forced(c, "04-drop", true, out)?;
    tap(c, Tab);
    assert_eq!(c.g.nav, Some(Action::Slot(9)));
    tap(c, ArrowRight);
    assert_eq!(c.g.nav, Some(Action::Slot(10)));
    let focus = forced(c, "05-focus", true, out)?;
    tap(c, Digit7);
    assert_eq!(c.g.pack.slots[6], Stack::new(Amber, 12));
    let swap = forced(c, "06-swap", true, out)?;
    different(&focus, &swap, "belt key")?;
    tap(c, Digit7);
    assert_eq!(c.g.pack.slots[10], Stack::new(Amber, 12));
    tap(c, KeyE);
    assert_eq!(c.g.pane, Pane::Play);
    read(c, "unpause", false)?;
    tap(c, Digit1);
    let p = ivec3(1, 16, 3);
    c.g.player.face(p.as_vec3() + vec3(0.5, -0.01, 0.5));
    c.g.aim();
    click(c, Right);
    assert_eq!(c.g.world.get(p), Store);
    c.g.player.face(p.as_vec3() + Vec3::splat(0.5));
    c.g.aim();
    click(c, Right);
    assert_eq!(c.g.pane, Pane::Storage);
    forced(c, "07-store", false, out)?;
    hover(c, Action::Slot(10));
    click(c, Left);
    hover(c, Action::Slot(CAPACITY + 26));
    click(c, Left);
    let stored = forced(c, "08-chest-transfer", true, out)?;
    assert_eq!(c.g.lockers[&c.g.locker.unwrap()][26], Stack::new(Amber, 12));
    assert!(c.g.pack.hand.empty());
    // A previous-frame hit must not survive the resize. The new one must.
    c.r.resize(640, 380, c.g.prefs.quality);
    click(c, Left);
    assert!(c.g.pack.hand.empty());
    let small = forced(c, "09-resize", false, out)?;
    assert_ne!(stored.len(), small.len());
    hover(c, Action::Slot(CAPACITY + 26));
    click(c, Right);
    assert_eq!(c.g.pack.hand, Stack::new(Amber, 6));
    forced(c, "10-half-back", true, out)?;
    hover(c, Action::Slot(10));
    click(c, Left);
    tap(c, Escape);
    assert_eq!(c.g.pane, Pane::Play);
    read(c, "back to world", false)?;
    c.pointer(0., 0.);
    tap(c, Escape);
    assert_eq!(c.g.pane, Pane::Pause);
    let a = forced(c, "11-pause", false, out)?;
    c.g.player.yaw += 0.71;
    let b = forced(c, "12-pan", false, out)?;
    different(&a, &b, "camera")?;
    c.g.time += 0.33;
    let cc = forced(c, "13-wind", false, out)?;
    different(&b, &cc, "animation")?;
    c.g.storm = 0.87;
    let d = forced(c, "14-rain", false, out)?;
    different(&cc, &d, "weather")?;
    c.r.withhold_drops = true;
    let e = forced(c, "15-no-rain-draw", false, out)?;
    different(&d, &e, "rain stream only")?;
    c.r.withhold_drops = false;
    c.g.clock = 0.96;
    let f = forced(c, "16-dusk", false, out)?;
    different(&d, &f, "time of day")?;
    c.g.clock = 0.43;
    c.g.storm = 0.;
    c.g.player.face(p.as_vec3() + Vec3::splat(0.5));
    let g = forced(c, "17-clear", false, out)?;
    c.r.last_sun = Vec3::ZERO;
    forced(c, "18-shadow-refresh", false, out)?;
    // Visible edit with precisely the same camera. Paid store remains intact.
    let stamp = c.g.world.stamp;
    assert!(c.g.world.edit(p + glam::IVec3::Y, Lamp));
    assert_ne!(c.g.world.stamp, stamp);
    let h = forced(c, "19-emitter", false, out)?;
    different(&g, &h, "terrain edit")?;
    // Replace an outlying resident in place, without changing its key,
    // the number of loaded meshes, the scene stamp or the shadow flag.
    let count = c.r.detail_mesh_count();
    let k = c.g.world.center + IVec2::new(6, 0);
    let land = mesh::Neighbourhood::capture(&c.g.world, k).draw();
    assert!(!c.r.install(land, c.g.world.center));
    assert_eq!(c.r.detail_mesh_count(), count);
    forced(c, "20-replaced", false, out)?;
    c.g.prefs.quality = 0;
    let low = forced(c, "21-low", false, out)?;
    different(&h, &low, "preset")?;
    c.g.prefs.quality = 2;
    forced(c, "22-day", false, out)?;
    // Conservative queue guard: a late completion must win even when no
    // simulation tick, input or animation occurred between these draws.
    c.g.world.dirty.insert(k);
    read(c, "pending", false)?;
    assert!(c.r.pending_meshes() > 0);
    for _ in 0..200 {
        read(c, "job draining", false)?;
        if c.r.pending_meshes() == 0 {
            break;
        }
    }
    ensure!(c.r.pending_meshes() == 0, "undrained tile");
    forced(c, "23-job-complete", true, out)?;
    tap(c, Escape);
    read(c, "resume", false)?;
    let start = c.g.player.p;
    c.physical_key(KeyW, true);
    for _ in 0..12 {
        c.update(STEP);
    }
    c.physical_key(KeyW, false);
    let walking = read(c, "walking", false)?;
    assert_ne!(start, c.g.player.p);
    c.g.look(100., 6.);
    let turned = read(c, "look restored", false)?;
    different(&walking, &turned, "mouse look")?;
    dynamic(c)?;
    Ok(())
}

fn bare(c: &mut Client, v: View, a: &Geometry, h: &Geometry, hit: bool) -> Result<Vec<u8>> {
    let image = c.r.picture();
    let hud = egui::FullOutput {
        pixels_per_point: 1.,
        ..Default::default()
    };
    c.r.compose(
        &image.create_view(&Default::default()),
        &mut c.g.world,
        v,
        (a, h),
        hud,
        true,
    );
    ensure!(
        c.r.retained_world == hit,
        "staged foreground or actor expected retained={hit}"
    );
    c.r.pixels(&image)
}
fn dynamic(c: &mut Client) -> Result<()> {
    // Change only vertex colours, not counts, camera, terrain or lighting.
    let v = c.g.view();
    let at = v.local_eye() + v.forward * 1.6;
    let grip = vec3(0.22, -0.16, -0.80);
    let a = cube(at, 0xcc262f, 0);
    let b = cube(at, 0x33ffee, 0);
    let left = cube(grip, 0xdd88cc, 128);
    let right = cube(grip, 0x22ff43, 128);
    let first = bare(c, v, &a, &left, false)?;
    compare(&first, &bare(c, v, &a, &left, true)?, "initial")?;
    let moving = bare(c, v, &b, &left, false)?;
    different(&first, &moving, "actor only")?;
    compare(&moving, &bare(c, v, &b, &left, true)?, "moving")?;
    let holding = bare(c, v, &b, &right, false)?;
    different(&moving, &holding, "held only")?;
    compare(&holding, &bare(c, v, &b, &right, true)?, "holding")?;
    c.r.still.invalidate();
    compare(&holding, &bare(c, v, &b, &right, false)?, "forced")
}
