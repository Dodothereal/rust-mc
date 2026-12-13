//! Repeat the two shoreline incidents from a freshly earned Reel save.
//! Only game inputs after Start; no grants, state edits or position writes.
use crate::{
    catalogue::Kind::{self, *},
    client::Client,
    leaf::Order,
    proof, route, save,
    sim::{Game, Pane, STEP},
    terrain::SEED,
};
use anyhow::{Context, Result, ensure};
use glam::{IVec3, Vec3, ivec3, vec3};
use std::{fs, path::Path};
use winit::{
    event::MouseButton::{Left, Right},
    keyboard::KeyCode::{self, *},
};

const BEACH: IVec3 = ivec3(4, 4, 34);
fn ticks(c: &mut Client, n: usize) {
    for _ in 0..n {
        c.update(STEP);
    }
}
fn tap(c: &mut Client, key: KeyCode) {
    c.physical_key(key, true);
    c.physical_key(key, false);
}
fn whistle(c: &mut Client) {
    c.physical_key(ShiftLeft, true);
    tap(c, KeyP);
    c.physical_key(ShiftLeft, false);
}
fn point(c: &mut Client, at: Vec3) {
    let a = &c.g.player;
    let v = (at - a.eye() - a.carry).normalize();
    let turn = v.x.atan2(-v.z) - a.yaw;
    let scale = c.g.prefs.sensitivity as f32 * 0.000023;
    c.g.look(
        turn.sin().atan2(turn.cos()) / scale,
        (a.pitch - v.y.asin()) / scale,
    );
}
fn cross(c: &mut Client, x: f32, jump: bool) -> Result<()> {
    let target = vec3(x, c.g.player.eye().y, 34.5);
    point(c, target);
    c.physical_key(KeyW, true);
    if jump {
        tap(c, Space);
    }
    let mut least = f32::MAX;
    for _ in 0..130 {
        let p = c.g.player.p;
        let d = p.distance(target.with_y(p.y));
        least = least.min(d);
        if d < 0.24 || d > least + 0.05 {
            break;
        }
        ticks(c, 1);
    }
    c.physical_key(KeyW, false);
    ticks(c, 85);
    let at = c.g.player.p;
    ensure!(
        at.distance(target.with_y(at.y)) < 0.49,
        "Missed approach: {at:?}"
    );
    Ok(())
}
fn bank(c: &mut Client, at: IVec3) -> Result<()> {
    tap(c, Digit4);
    let before = c.g.pack.count(Boards);
    ensure!(c.g.pack.active().kind == Boards && c.g.world.get(at) == Tide);
    point(c, at.as_vec3() + vec3(0.5, 0.001, 0.5));
    let hit = c.g.focus.context("Missed submerged floor")?;
    ensure!(hit.p + hit.normal == at);
    c.button(Right, true);
    c.button(Right, false);
    ticks(c, 33);
    ensure!(c.g.world.get(at) == Boards && c.g.pack.count(Boards) + 1 == before);
    Ok(())
}
fn cut(c: &mut Client, p: IVec3, k: Kind, offset: Vec3) -> Result<()> {
    point(c, p.as_vec3() + offset);
    ensure!(
        c.g.focus.is_some_and(|h| h.p == p) && c.g.world.get(p) == k,
        "Missed cut at {p:?}"
    );
    c.button(Left, true);
    for _ in 0..480 {
        ticks(c, 1);
        if c.g.world.get(p) != k {
            break;
        }
    }
    c.button(Left, false);
    ensure!(c.g.world.get(p) != k, "Block remained after held input");
    Ok(())
}
fn hold(c: &mut Client, step: IVec3) -> Result<()> {
    whistle(c);
    for _ in 0..1600 {
        ticks(c, 1);
        let s = c.g.post.context("Lost courier")?;
        if s.feet == step.to_array() && !s.moving() {
            break;
        }
    }
    whistle(c);
    ticks(c, 70);
    let p = c.g.post.context("Lost courier")?;
    ensure!(
        p.feet == step.to_array() && p.order == Order::Stay,
        "Courier did not walk to {step:?}"
    );
    Ok(())
}
fn verify(folder: &Path, c: &Client) -> Result<Vec<u8>> {
    let mut restored = Game::new(SEED, false);
    save::start(folder, &mut restored, false)?;
    ensure!(restored.pane == Pane::Play && !restored.creative && restored.world.seed == 3606);
    ensure!(restored.post == c.g.post && restored.world.swash == c.g.world.swash);
    ensure!(restored.world.changes == c.g.world.changes && restored.pack.slots == c.g.pack.slots);
    ensure!(restored.played == c.g.played, "Stale checkpoint");
    let file = save::file(folder, false);
    let dir = file.parent().context("Missing save folder")?;
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        ensure!(
            !name.to_string_lossy().starts_with("recovered-"),
            "Normal save used fallback"
        );
    }
    Ok(fs::read(file)?)
}
fn run(folder: &Path, earned: &[u8], wet: bool) -> Result<()> {
    fs::create_dir(folder)?;
    let shelf = folder.join("case-saves");
    let file = save::file(&shelf, false);
    fs::create_dir_all(file.parent().context("No shelf")?)?;
    fs::write(file, earned)?;
    let c = &mut proof::memory_at(1024, 640, Some(shelf.clone()))?;
    c.still(&folder.join("01-shelf.png"))?;
    tap(c, Enter);
    ticks(c, 4);
    ensure!(
        c.g.pane == Pane::Play
            && !c.g.creative
            && c.g.world.seed == 3606
            && c.g.pack.count(Boards) == 10
    );
    c.advance_hits();
    cross(c, 4.5, true)?;
    let dam = BEACH + IVec3::X;
    let center = Vec3::splat(0.5);
    bank(c, dam)?;
    if wet {
        bank(c, BEACH + IVec3::Z)?;
        tap(c, Digit9);
        cut(c, BEACH, Sand, center)?;
        ticks(c, 60);
        ensure!(c.g.world.get(BEACH) == Air);
    }
    cross(c, 5.5, wet)?;
    tap(c, Digit9);
    hold(c, if wet { BEACH } else { BEACH + IVec3::Y })?;
    if !wet {
        cut(c, dam, Boards, center)?;
        ticks(c, 120);
        cut(c, dam - IVec3::Y, Sand, center)?;
        ticks(c, 160);
    }
    let (p, k, offset) = if wet {
        (dam, Boards, center)
    } else {
        (BEACH - IVec3::Y, Sand, vec3(0.999, 0.87, 0.5))
    };
    ensure!(c.g.post_reserves(BEACH) && !c.g.post_reserves(p));
    point(c, p.as_vec3() + offset);
    tap(c, F5);
    ticks(c, 1);
    let before = verify(&shelf, c)?;
    fs::write(folder.join("before.json"), &before)?;
    proof::prewarm(c);
    c.still(&folder.join("02-before.png"))?;
    cut(c, p, k, offset)?;
    ticks(c, 50);
    ensure!(c.g.world.get(p) != k);
    if wet {
        ensure!(
            c.g.world.get(dam) == Tide && c.g.world.depth(dam) == 1 && c.g.world.get(BEACH) == Air
        );
    } else {
        ensure!(c.g.world.get(BEACH) == Sand && !c.g.world.reserve_sand(p));
    }
    tap(c, F5);
    ticks(c, 1);
    let after = verify(&shelf, c)?;
    ensure!(after != before);
    fs::write(folder.join("after.json"), &after)?;
    let head = c.g.post.context("Missing courier")?.at(Vec3::ZERO) + Vec3::Y * 0.31;
    point(c, head);
    c.r.synchronize(&mut c.g.world, true);
    c.still(&folder.join("03-after.png"))?;
    whistle(c);
    ticks(c, 180);
    tap(c, Escape);
    ticks(c, 3);
    ensure!(c.g.pane == Pane::Pause);
    c.still(&folder.join("04-pause.png"))?;
    ensure!(c.finish(), "Close failed: {}", c.g.toast);
    let closed = verify(&shelf, c)?;
    ensure!(closed != after && c.g.world.get(p) != k);
    fs::write(folder.join("closed.json"), closed)?;
    fs::write(
        folder.join("check.txt"),
        format!(
            "Seed 3606 · {k:?} mined at {p:?} · reopened {:?}/{} · Purl {:?}\nTwo F5 writes and quit: three distinct snapshots checked, no recovery fallback.\n",
            c.g.world.get(p),
            c.g.world.depth(p),
            c.g.post.context("Missing courier")?.feet
        ),
    )?;
    Ok(())
}
pub fn check(folder: &Path) -> Result<()> {
    fs::create_dir(folder).context("Use a fresh shoreline proof directory")?;
    let runup = folder.join("journey");
    route::review(&runup, "--reel-check")?;
    let source = runup.join("empty-channel.json");
    let bytes = fs::read(&source)?;
    run(&folder.join("water"), &bytes, true).context("Water entering a waiting pad")?;
    run(&folder.join("sand"), &bytes, false).context("Undermined supporting sand")?;
    ensure!(fs::read(source)? == bytes);
    eprintln!("Shoreline: two earned cuts, six save/reopen checks and the source retained.");
    Ok(())
}
