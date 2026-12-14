//! Continuous scripted play-through. This only feeds the normal client key,
//! motion, hit-test and mouse-button paths: no camera override, item grant,
//! teleport, time or region command. Optional stdout is a raw RGBA stream.
use crate::{
    catalogue::Kind::{self, *},
    client::Client,
    proof::{memory, prewarm},
    render::png,
    sim::{Action, Pane},
    terrain::{Realm, SEED},
};
use anyhow::{Context, Result, bail, ensure};
use glam::{IVec3, Vec3, vec2, vec3};
use std::{
    f32::consts::{PI, TAU},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};
use winit::{
    event::MouseButton::{self, *},
    keyboard::KeyCode::{self, *},
};

#[path = "field_meter.rs"]
mod field_meter;
#[path = "kit_route.rs"]
mod kit_route;
#[path = "landfall.rs"]
mod landfall;
#[path = "post_route.rs"]
mod post_route;
#[path = "rain_route.rs"]
mod rain_route;
#[path = "reel_route.rs"]
mod reel_route;
#[path = "sight_route.rs"]
mod sight_route;
#[path = "watch_route.rs"]
mod watch_route;
const FPS: usize = 30;
const DT: f32 = 1. / FPS as f32;
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// The isolated strike proof uses a monotonic clock, measured frame deltas,
/// one primed and drained scene, then records all real sample times.
/// Report offscreen pacing honestly; it is not display or camera footage.
struct Pacing {
    start: std::time::Instant,
    last: std::time::Instant,
    times: Vec<f32>,
    complete: Vec<f32>,
    queued: Vec<f32>,
}
impl Pacing {
    fn new() -> Self {
        let now = std::time::Instant::now();
        Self {
            start: now,
            last: now,
            times: vec![],
            complete: vec![],
            queued: vec![],
        }
    }
    fn step(&mut self) -> f32 {
        let at = self.start
            + std::time::Duration::from_secs_f64((self.times.len() + 1) as f64 / FPS as f64);
        // A single platform sleep can be coalesced with much later timers.
        // Re-check the monotonic target in decreasing intervals. Only yield
        // inside the last fraction of a millisecond; this runs solely in proof.
        while let Some(left) = at.checked_duration_since(std::time::Instant::now()) {
            if left <= std::time::Duration::from_micros(300) {
                std::thread::yield_now();
            } else {
                std::thread::sleep(left * 3 / 5);
            }
        }
        let now = std::time::Instant::now();
        let delta = now.duration_since(self.last).as_secs_f32();
        self.times
            .push(now.duration_since(self.start).as_secs_f32());
        self.last = now;
        delta
    }
}
struct Voyage {
    c: Client,
    target: wgpu::Texture,
    view: wgpu::TextureView,
    out: Option<std::sync::mpsc::SyncSender<Vec<u8>>>,
    folder: PathBuf,
    frame: usize,
    events: String,
    garden_log: Option<String>,
    sound: crate::audio::Track,
    strike: bool,
    helm: bool,
    dry: bool,
    testing_recovery: bool,
    pace: Option<Pacing>,
    meter: Option<field_meter::Stream>,
}
impl Voyage {
    fn note(&mut self, what: &str) {
        let g = &self.c.g;
        let p = g.player.p;
        let line = format!(
            "{:05} {:6.2}s  {:?} / {:?}  ({:.2}, {:.2}, {:.2})  {what}\n",
            self.frame,
            self.frame as f32 * DT,
            g.world.realm,
            g.pane,
            p.x,
            p.y,
            p.z
        );
        eprint!("{line}");
        self.events += &line;
    }
    fn still(&mut self, what: &str) -> Result<()> {
        self.note(what);
        if self.meter.is_some() || self.dry || self.strike && self.pace.is_none() {
            return Ok(());
        }
        let rgba = self.c.r.pixels(&self.target)?;
        png(
            &self.folder.join(format!("{:05}-{what}.png", self.frame)),
            WIDTH,
            HEIGHT,
            &rgba,
        )
    }
    fn tick(&mut self) -> Result<()> {
        let event = std::time::Instant::now();
        let dt = self.pace.as_mut().map_or(DT, Pacing::step);
        let initial = (self.c.g.world.epoch, self.c.g.world.center);
        if self.c.g.pane == Pane::Desk
            && self
                .c
                .g
                .desk
                .as_ref()
                .is_some_and(|d| d.seed().is_some() && !d.ready())
        {
            self.c.settle_chart()?;
        }
        self.c.update(dt);
        let updated = std::time::Instant::now();
        if let Some(log) = &mut self.garden_log {
            rain_route::log_garden(self.frame, &self.c.g, log)?;
        }
        if self.c.g.log.aboard {
            for a in &self.c.g.fauna {
                ensure!(
                    a.style != 0 || a.resting || a.grounded(&self.c.g.world),
                    "Ground wildlife without habitat at {:?}, frame {}",
                    a.pos,
                    self.frame
                );
            }
        }
        if self.dry || self.strike && self.pace.is_none() {
            // No renderer drains the mesh queue on the CPU-only path. Fill
            // the optical halo on centre changes as the filmed path does.
            if self.c.g.world.edition.observatory().is_some() && self.c.g.world.center != initial.1
            {
                self.c.g.world.fill(5);
            }
            self.c.advance_hits();
            self.frame += 1;
            ensure!(
                !self.c.g.creative && (self.testing_recovery || self.c.g.pane != Pane::Lost),
                "Expedition interrupted"
            );
            return Ok(());
        }
        if self.meter.is_none()
            && !self.strike
            && (initial != (self.c.g.world.epoch, self.c.g.world.center)
                || self.c.g.world.dirty.len() > 30)
        {
            prewarm(&mut self.c);
        }
        let filming = !self.strike || self.pace.is_some();
        let action = self
            .c
            .g
            .cues
            .iter()
            .find(|c| matches!(c, crate::sim::Cue::Break | crate::sim::Cue::Chisel))
            .copied();
        if filming {
            self.sound.frame(&self.c.g, FPS as u32);
        }
        self.c.draw(&self.view);
        if let Some(meter) = &mut self.meter {
            let sent = std::time::Instant::now();
            self.c.r.wait()?;
            meter.measure(
                self.frame + 1,
                event,
                updated,
                sent,
                std::time::Instant::now(),
                &self.c,
            );
        }
        if filming {
            if let Some(out) = &mut self.out {
                let data = self.c.r.pixels(&self.target)?;
                if let Some(p) = &mut self.pace {
                    p.complete.push(p.start.elapsed().as_secs_f32());
                }
                // The encoder drains off-thread. Never drop or duplicate a frame.
                out.send(data)
                    .map_err(|_| anyhow::anyhow!("Film encoder closed the stream"))?;
                if let Some(p) = &mut self.pace {
                    p.queued.push(p.start.elapsed().as_secs_f32());
                }
            }
            if self.strike
                && let Some(cue) = action
            {
                self.note(&format!("sound + pose  {cue:?}"));
            }
        }
        self.frame += 1;
        ensure!(
            !self.c.g.creative && (self.testing_recovery || self.c.g.pane != Pane::Lost),
            "Expedition interrupted"
        );
        Ok(())
    }
    fn rest(&mut self, frames: usize) -> Result<()> {
        for _ in 0..frames {
            self.tick()?;
        }
        Ok(())
    }
    fn tap(&mut self, key: KeyCode) -> Result<()> {
        self.c.physical_key(key, true);
        self.tick()?;
        self.c.physical_key(key, false);
        self.note(&format!("tap {key:?}"));
        Ok(())
    }
    fn choose(&mut self, a: Action, button: MouseButton) -> Result<()> {
        let r = self
            .c
            .journal
            .hits
            .iter()
            .find(|h| h.1 == a)
            .with_context(|| format!("Missing {a:?}"))?
            .0;
        let p = r.center() * self.c.journal.scale;
        let from = self.c.journal.pointer;
        for i in 1..=7 {
            let t = crate::terrain::smooth(i as f32 / 7.);
            self.c
                .pointer(from[0] + t * (p.x - from[0]), from[1] + t * (p.y - from[1]));
            self.tick()?;
        }
        ensure!(self.c.g.hover == a, "Pointer miss");
        self.c.button(button, true);
        self.tick()?;
        self.c.button(button, false);
        self.rest(7)?;
        self.note(&format!("click {a:?}"));
        Ok(())
    }
    fn turn(&mut self, point: Vec3, n: usize) -> Result<()> {
        let mut p = self.c.g.player.clone();
        let yaw = p.yaw;
        let pitch = p.pitch;
        p.face(point);
        let dyaw = (p.yaw - yaw + PI).rem_euclid(TAU) - PI;
        let dpitch = p.pitch - pitch;
        let scale = self.c.g.prefs.sensitivity as f32 * 0.000023;
        let mut prev = 0.;
        for i in 1..=n {
            let next = crate::terrain::smooth(i as f32 / n as f32);
            let d = (next - prev) / scale;
            self.c.g.look(dyaw * d, -dpitch * d);
            self.tick()?;
            prev = next;
        }
        Ok(())
    }
    fn walk(&mut self, x: f32, z: f32) -> Result<()> {
        let to = vec2(x, z);
        let pos = |c: &Client| vec2(c.g.player.p.x, c.g.player.p.z);
        self.turn(
            vec3(
                x,
                self.c.g.player.eye().y - to.distance(pos(&self.c)) * 0.14,
                z,
            ),
            21,
        )?;
        self.c.physical_key(KeyW, true);
        for _ in 0..240 {
            let delta = to - pos(&self.c);
            if delta.length() < 0.31 {
                break;
            }
            let dir = delta.normalize();
            let step = self.c.g.player.p + vec3(dir.x, 0., dir.y) * 0.95;
            let climb = self.c.g.world.realm == Realm::Orchard
                && self.c.g.player.floor
                && crate::sim::blocked(&self.c.g.world, step);
            if climb {
                self.c.physical_key(Space, true);
            }
            self.tick()?;
            if climb {
                self.c.physical_key(Space, false);
                self.note("jump terrace");
            }
        }
        self.c.physical_key(KeyW, false);
        self.rest(9)?;
        self.note(&format!("walk towards {x} / {z}"));
        ensure!(
            to.distance(pos(&self.c)) < 0.53,
            "Walk obstructed by {:?} before {to:?}",
            self.c.g.focus
        );
        Ok(())
    }
    fn harvest(&mut self, p: IVec3, k: Kind) -> Result<()> {
        self.turn(p.as_vec3() + Vec3::splat(0.52), 19)?;
        self.rest(4)?;
        for _ in 0..5 {
            let Some(hit) = self.c.g.focus else { break };
            if hit.p == p || !hit.k.sprig() {
                break;
            }
            self.c.button(Left, true);
            for _ in 0..30 {
                self.tick()?;
                if self.c.g.world.get(hit.p) == Air {
                    break;
                }
            }
            self.c.button(Left, false);
            self.rest(14)?;
            self.note(&format!("clear nearby {:?}", hit.k));
        }
        let hit = self.c.g.focus.context("Target outside reach")?;
        ensure!(
            hit.p == p && hit.k == k,
            "Expected {k:?} at {p:?}, got {hit:?}"
        );
        let (loot, qty) = k.loot();
        let old = self.c.g.pack.count(loot);
        self.c.button(Left, true);
        for _ in 0..90 {
            self.tick()?;
            if self.c.g.world.get(p) == Air {
                break;
            }
        }
        self.c.button(Left, false);
        self.rest(21)?;
        for _ in 0..28 {
            if self.c.g.pack.count(loot) >= old + qty {
                break;
            }
            self.tick()?;
        }
        self.note(&format!("harvest {k:?} from {p:?}"));
        ensure!(
            self.c.g.pack.count(loot) == old + qty,
            "Pickup not accounted for: {:?}",
            self.c.g.drops
        );
        Ok(())
    }
    fn place(&mut self, cell: IVec3, k: Kind) -> Result<()> {
        self.turn(cell.as_vec3() + vec3(0.5, -0.01, 0.5), 12)?;
        self.rest(4)?;
        let hit = self.c.g.focus.context("Cannot place without support")?;
        let sneak = self.c.g.context_target();
        if sneak {
            self.c.physical_key(ShiftLeft, true);
        }
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        if sneak {
            self.c.physical_key(ShiftLeft, false);
        }
        ensure!(
            self.c.g.world.get(cell) == k,
            "Place {k:?} failed at {cell:?}; hit {hit:?}"
        );
        self.note(&format!("place {k:?} at {cell:?}"));
        self.rest(9)
    }
    fn equip(&mut self, kind: Kind) -> Result<()> {
        let mut slot = self
            .c
            .g
            .pack
            .slots
            .iter()
            .position(|v| v.kind == kind)
            .with_context(|| format!("No {kind:?} in pack"))?;
        let digits = [
            Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
        ];
        if slot >= digits.len() {
            self.tap(KeyE)?;
            self.rest(7)?;
            let target = Action::Slot(slot);
            let center = self
                .c
                .journal
                .hits
                .iter()
                .find(|h| h.1 == target)
                .context("No inventory hit")?
                .0
                .center()
                * self.c.journal.scale;
            self.c.pointer(center.x, center.y);
            self.rest(8)?;
            ensure!(self.c.g.hover == target, "Belt shortcut hover mismatch");
            self.tap(Digit8)?;
            self.rest(12)?;
            slot = 7;
            self.tap(KeyE)?;
        }
        self.tap(digits[slot])?;
        ensure!(
            self.c.g.pack.active().kind == kind,
            "Could not equip {kind:?}"
        );
        self.rest(7)
    }
    fn craft(&mut self, work: &[(usize, u16)]) -> Result<()> {
        self.tap(KeyE)?;
        self.rest(9)?;
        ensure!(self.c.g.pane == Pane::Pack, "No field kit");
        self.tap(KeyT)?;
        for &(index, batches) in work {
            let recipe = &crate::catalogue::RECIPES[index];
            let k = recipe.product;
            let old = self.c.g.pack.count(k);
            for _ in 0..crate::catalogue::RECIPES.len().div_ceil(6) {
                if self.c.g.page == index / 6 {
                    break;
                }
                let step = if self.c.g.page < index / 6 { 1 } else { -1 };
                self.choose(Action::Turn(step), Left)?;
            }
            if k == Bellglass {
                self.rest(21)?;
                self.still("six-clear-panes")?;
            }
            if k == Bunk {
                self.rest(23)?;
                self.still("lantern-berth-recipe")?;
            }
            if k == Reel {
                self.rest(20)?;
                self.still("winding-stock-recipe")?;
            }
            if k == Reed {
                self.still("tuning-fork-recipe")?;
            }
            if k == Skiff {
                self.still("cut-a-new-sail")?;
            }
            if k == Flute {
                self.still("three-shore-song")?;
            }
            for _ in 0..batches {
                self.choose(Action::Craft(index), Left)?;
            }
            if recipe.near == Hearth {
                self.still("batch-in-progress")?;
                ensure!(
                    self.c.g.pattern_label(index) == (false, "FIRING")
                        && crate::catalogue::RECIPES
                            .iter()
                            .enumerate()
                            .filter(|(i, r)| *i != index && r.near == Hearth)
                            .all(|(i, _)| self.c.g.pattern_label(i).1 == "BUSY"),
                    "Batch badges do not identify the active product"
                );
                ensure!(self.c.g.local_firing().is_some(), "Kiln was not lit");
                ensure!(
                    self.c.g.pack.count(k) == old,
                    "Kiln output was granted before firing"
                );
                continue;
            }
            ensure!(
                self.c.g.pack.count(k) == old + recipe.count * batches,
                "Failed {k:?}; contents: {:?}",
                self.c
                    .g
                    .pack
                    .slots
                    .iter()
                    .filter(|v| !v.empty())
                    .collect::<Vec<_>>()
            );
        }
        self.rest(11)?;
        self.tap(KeyE)?;
        Ok(())
    }
    fn cross(&mut self, next: Realm) -> Result<()> {
        self.turn(self.c.g.world.gate().as_vec3() + vec3(0.5, 1.52, 0.5), 14)?;
        self.rest(9)?;
        self.tap(KeyF)?;
        self.rest(54)?;
        ensure!(self.c.g.world.realm == next, "Failed travel to {next:?}");
        self.still(next.name())?;
        self.rest(14)
    }
    fn castaway(&mut self) -> Result<()> {
        use glam::ivec3;
        self.walk(-1.35, 2.1)?;
        self.turn(vec3(-6.5, 18.3, 3.5), 21)?;
        self.still("storm-wreck")?;
        for z in [2, 3, 4] {
            self.harvest(ivec3(-3, 16, z), Rush)?;
        }
        self.harvest(ivec3(-4, 16, 2), Cedar)?;
        self.walk(-2.6, 2.5)?;
        self.harvest(ivec3(-5, 16, 2), Cedar)?;
        self.walk(-4.2, 2.5)?;
        self.harvest(ivec3(-6, 16, 2), Cedar)?;
        self.harvest(ivec3(-7, 16, 2), Cedar)?;
        self.harvest(ivec3(-5, 16, 3), Boards)?;
        self.harvest(ivec3(-4, 16, 3), Boards)?;
        self.harvest(ivec3(-5, 16, 4), Cedar)?;
        self.harvest(ivec3(-4, 17, 4), Green)?;
        self.harvest(ivec3(-4, 16, 4), Cedar)?;
        self.harvest(ivec3(-6, 19, 3), Sail)?;
        self.harvest(ivec3(-6, 20, 3), Sail)?;
        ensure!(self.c.g.pack.active().empty(), "Quarry with an empty hand");
        self.walk(-4.5, -1.7)?;
        self.still("chalk-face")?;
        for x in [-4, -5, -6] {
            self.harvest(ivec3(x, 17, -4), Limestone)?;
        }
        self.craft(&[(0, 6), (3, 3), (7, 1)])?;
        self.equip(Pick)?;
        self.walk(-6.2, -1.95)?;
        for x in [-7, -8] {
            self.harvest(ivec3(x, 17, -4), Limestone)?;
        }
        for x in [-7, -6, -5] {
            self.harvest(ivec3(x, 16, -4), Limestone)?;
        }
        self.walk(-2.0, -0.5)?;
        self.walk(3.95, 0.6)?;
        Ok(())
    }
    fn coffer(&mut self, retrieve: bool) -> Result<()> {
        self.turn(vec3(3.5, 16.56, -1.5), 20)?;
        self.tap(KeyF)?;
        self.rest(14)?;
        ensure!(
            self.c.g.pane == Pane::Storage,
            "Coffer not open: {:?}",
            self.c.g.focus
        );
        let key = self.c.g.locker.context("No coffer active")?;
        let initial = if retrieve { 0 } else { 2 };
        ensure!(
            self.c.g.pack.count(Lamp) == initial && self.c.g.lockers[&key][0].n == 2 - initial,
            "Supplies changed between crossings"
        );
        let slot = if retrieve {
            crate::pack::CAPACITY
        } else {
            self.c
                .g
                .pack
                .slots
                .iter()
                .position(|v| v.kind == Lamp)
                .context("No spare lamps")?
        };
        self.c.physical_key(ShiftLeft, true);
        self.choose(Action::Slot(slot), Left)?;
        self.c.physical_key(ShiftLeft, false);
        ensure!(
            self.c.g.pack.count(Lamp) == 2 - initial && self.c.g.lockers[&key][0].n == initial,
            "Supplies did not transfer"
        );
        if !retrieve {
            self.still("stores-before-the-crossing")?;
        }
        self.rest(23)?;
        self.tap(KeyE)?;
        ensure!(self.c.g.pane == Pane::Play, "Coffer didn't close");
        Ok(())
    }
    fn build_yard(&mut self) -> Result<()> {
        use glam::ivec3;
        self.harvest(ivec3(6, 16, 0), Amber)?;
        self.walk(4.0, -1.72)?;
        self.harvest(ivec3(6, 16, -2), Amber)?;
        self.harvest(ivec3(6, 16, -3), Amber)?;
        self.craft(&[(4, 1), (5, 1), (9, 1), (10, 1), (11, 1)])?;
        self.walk(2.4, 0.55)?;
        for (x, y, z, k) in [
            (2, 16, -3, Loom),
            (3, 16, -3, Hearth),
            (3, 16, -2, Store),
            (1, 16, -2, Boards),
            (1, 17, -2, Lamp),
        ] {
            self.equip(k)?;
            self.place(ivec3(x, y, z), k)?;
        }
        self.walk(2.1, 2.5)?;
        self.turn(vec3(2.42, 16.75, -1.9), 23)?;
        self.rest(12)?;
        self.still("the-workyard")?;
        self.equip(Reed)?;
        self.walk(4.5, 0.35)?;
        self.coffer(false)?;
        self.walk(4.5, -4.2)?;
        self.cross(Realm::Hollow)
    }
    fn choir(&mut self) -> Result<()> {
        use glam::ivec3;
        self.turn(vec3(-14., 19., -29.), 32)?;
        self.rest(17)?;
        self.still("beneath-the-ribs")?;
        self.walk(0.5, -8.5)?;
        self.walk(-13.5, -8.5)?;
        self.turn(vec3(-15., 12., -34.), 29)?;
        self.still("sunken-choir")?;
        self.walk(-13.5, -28.5)?;
        self.walk(-21.8, -28.5)?;
        self.equip(Pick)?;
        self.harvest(ivec3(-21, 11, -31), Vein)?;
        self.walk(-23.3, -28.55)?;
        self.harvest(ivec3(-26, 11, -29), Glint)?;
        self.turn(vec3(-22.5, 13.4, -32.5), 24)?;
        self.still("organ-pipes")?;
        self.walk(-22.5, -29.65)?;
        self.cross(Realm::Orchard)
    }
    fn garden(&mut self) -> Result<()> {
        use glam::ivec3;
        self.turn(vec3(22.5, 26., -23.), 36)?;
        self.rest(17)?;
        self.still("garden-across-the-sky")?;
        self.walk(0.5, -3.5)?;
        self.walk(14.5, -3.5)?;
        self.walk(14.5, -16.5)?;
        self.walk(17.42, -16.5)?;
        self.equip(Boards)?;
        self.turn(vec3(19.2, 21.0, -16.5), 18)?;
        self.still("broken-sail-bridge")?;
        self.turn(vec3(8., 21.2, self.c.g.player.p.z), 20)?;
        self.c.physical_key(ShiftLeft, true);
        for x in 18..=23i32 {
            self.c.physical_key(KeyS, true);
            self.rest(24)?;
            self.c.physical_key(KeyS, false);
            self.rest(6)?;
            let p = self.c.g.player.p;
            ensure!(
                p.x > x as f32 && p.x < x as f32 + 0.31 && p.y >= 21.995,
                "Incorrect edge {x}: {p:?}"
            );
            self.turn(vec3(x as f32 - 0.01, 21.42, p.z), 8)?;
            self.c.button(Right, true);
            self.tick()?;
            self.c.button(Right, false);
            ensure!(
                self.c.g.world.get(ivec3(x, 21, -17)) == Boards,
                "Missed panel {x}: {:?}",
                self.c.g.focus
            );
            self.note(&format!("Build bridge panel {x}"));
            self.rest(5)?;
        }
        self.c.physical_key(ShiftLeft, false);
        self.turn(vec3(17., 21.4, -16.5), 14)?;
        self.still("repaired-bridge")?;
        self.walk(26.5, -16.5)?;
        self.turn(vec3(26.5, 30.7, -37.5), 24)?;
        self.still("old-star-clock")?;
        self.walk(26.5, -29.5)?;
        self.equip(Pick)?;
        self.harvest(ivec3(28, 23, -30), Pearl)?;
        self.cross(Realm::Sound)
    }
    fn set_course(&mut self, to: glam::Vec2, stop: f32, shot: Option<&str>) -> Result<()> {
        use crate::pilotage::planar;
        let p = &self.c.g.player;
        self.turn(
            vec3(to.x, p.eye().y - to.distance(planar(p.p)) * 0.153, to.y),
            21,
        )?;
        let scale = self.c.g.prefs.sensitivity as f32 * 0.000023;
        self.c.physical_key(KeyW, true);
        let mut photo = shot;
        let start = planar(self.c.g.player.p);
        for _ in 0..330 {
            let p = &self.c.g.player;
            let delta = to - planar(p.p);
            if delta.length() < stop {
                break;
            }
            let dyaw = (delta.x.atan2(-delta.y) - p.yaw + PI).rem_euclid(TAU) - PI;
            self.c.g.look(dyaw.clamp(-0.051, 0.051) / scale, 0.);
            self.tick()?;
            if let Some(name) = photo
                && planar(self.c.g.player.p).distance(start) > 0.49 * start.distance(to)
            {
                self.still(name)?;
                // Switch while W remains down. Do not spend a simulation
                // step on the event: the reference course stays aligned.
                if self.helm {
                    let enabled = self.c.g.log.marks == 0;
                    ensure!(self.c.g.prefs.hints != enabled && self.c.g.log.aboard);
                    self.c.physical_key(F2, true);
                    self.c.physical_key(F2, false);
                    ensure!(self.c.g.prefs.hints == enabled && self.c.g.keys.has(KeyW));
                    self.note(if enabled {
                        "F2 on before next frame"
                    } else {
                        "F2 off before next frame"
                    });
                }
                photo = None;
            }
        }
        self.c.physical_key(KeyW, false);
        self.c.physical_key(ShiftLeft, true);
        self.rest(13)?;
        self.c.physical_key(ShiftLeft, false);
        self.note(&format!(
            "Under sail   {:0.1} / {:0.1}   {:0.1} m sailed",
            to.x, to.y, self.c.g.log.sailed
        ));
        ensure!(
            self.c.g.log.aboard && planar(self.c.g.player.p).distance(to) < stop + 0.6,
            "Grounded before {to:?} at {:?}: {:?}",
            self.c.g.player.p,
            self.c.g.player.vel
        );
        Ok(())
    }
    fn answer(&mut self, i: usize) -> Result<()> {
        use crate::pilotage::{BUOYS, CALLSIGNS, LEVEL};
        ensure!(self.c.g.near_marker() == Some(i), "Missing voice {i}");
        self.turn(vec3(BUOYS[i].x, LEVEL + 1.24, BUOYS[i].y), 14)?;
        self.tap(KeyF)?;
        self.rest(15)?;
        ensure!(self.c.g.log.lit(i), "No answer from {}", CALLSIGNS[i]);
        ensure!(self.c.g.log.pin.is_none(), "Uncleared course");
        self.still(["east-spit", "the-narrows", "west-shoal", "pilot-house"][i])?;
        self.rest(19)
    }
    fn pilot(&mut self) -> Result<()> {
        use crate::pilotage::BUOYS;
        self.tap(KeyM)?;
        self.rest(13)?;
        self.choose(Action::Pin([11, -36]), Left)?;
        ensure!(
            self.c.g.log.pin == Some([11, -36]),
            "Pilot chart click not accepted"
        );
        self.still("the-pilot-chart")?;
        self.rest(37)?;
        self.tap(KeyM)?;
        self.walk(4.5, 2.5)?;
        self.walk(4.77, -1.36)?;
        self.craft(&[(32, 1), (41, 1)])?;
        self.equip(Skiff)?;
        self.walk(4.5, 2.5)?;
        self.walk(0.5, 2.5)?;
        self.turn(vec3(0.5, 8., -23.), 32)?;
        self.still("folded-skiff")?;
        self.c.physical_key(KeyW, true);
        for _ in 0..292 {
            if self.c.g.player.p.z < -23.2 {
                break;
            }
            if self.c.g.player.p.y < 5. {
                self.c.physical_key(Space, true);
            }
            self.tick()?;
        }
        self.c.physical_key(KeyW, false);
        self.c.physical_key(Space, false);
        self.note("Down to the channel");
        if self.helm {
            ensure!(!self.c.g.prefs.hints && self.c.g.pack.active().kind == Skiff);
            self.dry = false;
            prewarm(&mut self.c);
            self.c.g.cues.clear();
            self.note("Helm excerpt begins next frame. The preceding expedition steps ran without image output.");
        }
        self.turn(vec3(11.5, 5.88, -35.5), 12)?;
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        ensure!(
            self.c.g.log.aboard,
            "Launch missed at {:?}: {:?}",
            self.c.g.player.p,
            self.c.g.toast
        );
        self.rest(33)?;
        self.still("first-launch")?;
        self.set_course(BUOYS[0], 3.2, Some("the-red-sheet"))?;
        self.answer(0)?;
        self.tap(KeyM)?;
        self.tap(Tab)?;
        self.tap(Enter)?;
        self.rest(19)?;
        ensure!(
            self.c.g.log.pin == Some([-12, -64]),
            "Pilot chart keyboard routing failed"
        );
        self.still("a-new-bearing")?;
        self.tap(KeyM)?;
        self.set_course(BUOYS[1], 3.42, Some("over-the-shoulder"))?;
        self.tap(KeyV)?;
        self.rest(14)?;
        self.answer(1)?;
        if self.helm {
            ensure!(
                self.c.g.log.aboard
                    && self.c.g.log.marks == 3
                    && !self.c.g.prefs.hints
                    && self.c.g.log.sailed > 45.
            );
            self.note(
                "Helm excerpt complete: two lights, both camera views, controls on then off.",
            );
            return Ok(());
        }
        self.set_course(vec2(-29., -57.), 2.3, Some("from-the-deck"))?;
        self.tap(KeyV)?;
        self.set_course(BUOYS[2], 3.7, Some("west-channel"))?;
        self.answer(2)?;
        self.set_course(vec2(-31., -57.), 2.4, None)?;
        self.set_course(vec2(-8., -61.), 2.56, Some("return-channel"))?;
        self.set_course(vec2(2., -44.), 2.4, None)?;
        self.set_course(vec2(-1., -30.), 2.32, Some("behind-the-tower"))?;
        self.tap(Space)?;
        self.set_course(BUOYS[3], 3.38, Some("reefed-approach"))?;
        self.answer(3)?;
        let g = &self.c.g;
        ensure!(
            g.log.raised && g.log.marks == 7 && g.log.sailed > 110. && g.log.reefed,
            "Incomplete pilot book"
        );
        self.tap(KeyV)?;
        self.rest(16)?;
        self.turn(vec3(-15.5, 22., -42.5), 36)?;
        self.still("lights-in-the-gallery")?;
        self.rest(74)?;
        self.tap(KeyM)?;
        self.rest(28)?;
        self.still("all-four-lights")?;
        self.rest(24)?;
        self.tap(KeyM)?;
        self.tap(Space)?;
        self.tap(KeyV)?;
        self.set_course(vec2(7., -34.), 2.7, Some("following-wind"))?;
        self.turn(vec3(-15.5, 26., -42.5), 45)?;
        self.tap(KeyV)?;
        self.rest(26)?;
        self.still("home-signal")?;
        self.tap(KeyV)?;
        self.rest(54)?;
        self.still("crossing-home")?;
        self.note(&format!("Chapter two: all four lights, both camera views, two rigs, {:0.1} m sailed, all chart marks earned.",self.c.g.log.sailed));
        Ok(())
    }
    fn sail_home(&mut self) -> Result<()> {
        self.set_course(vec2(0.5, -24.25), 1.25, Some("last-tack"))?;
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        ensure!(!self.c.g.log.aboard, "Did not fold the skiff");
        self.equip(Grips)?;
        self.turn(vec3(0.5, 15., -7.), 17)?;
        // Swim the final few metres. Then climb the beach by approach,
        // grip and landing rather than using Recall or a teleport.
        self.c.physical_key(KeyW, true);
        self.c.physical_key(Space, true);
        let mut summit = false;
        for i in 0..390 {
            let at = self.c.g.player.p;
            if at.z > -9.7 {
                summit = true;
                break;
            }
            let dx = 0.5 - at.x;
            let yaw = (dx.atan2(-1.9) - self.c.g.player.yaw + PI).rem_euclid(TAU) - PI;
            let scale = self.c.g.prefs.sensitivity as f32 * 0.000023;
            self.c.g.look(yaw.clamp(-0.055, 0.055) / scale, 0.);
            self.tick()?;
            if i == 37 {
                self.still("home-shore")?;
            }
            if i == 91 {
                self.still("tidal-grips")?;
            }
            if i % 45 == 0 {
                self.note("Swim and climb");
            }
        }
        self.c.physical_key(KeyW, false);
        self.c.physical_key(Space, false);
        self.rest(23)?;
        ensure!(summit, "No foothold at {:?}", self.c.g.player.p);
        self.turn(vec3(1.5, 16.75, -1.5), 25)?;
        self.still("homeward-yard")?;
        self.walk(0.5, 2.4)?;
        self.walk(4.5, 2.5)?;
        self.walk(4.77, -1.36)?;
        Ok(())
    }
    fn tune(&mut self, p: IVec3, pitch: usize, delay: usize) -> Result<()> {
        self.turn(p.as_vec3() + vec3(0.5, 0.978, 0.5), 16)?;
        ensure!(
            self.c.g.focus.is_some_and(|h| h.p == p && h.k == Pipe),
            "Pipe obscured {p}: {:?}",
            self.c.g.focus
        );
        for _ in 0..pitch {
            self.tap(KeyF)?;
            self.rest(7)?;
        }
        self.c.physical_key(ShiftLeft, true);
        for _ in 0..delay {
            self.tap(KeyF)?;
            self.rest(7)?;
        }
        self.c.physical_key(ShiftLeft, false);
        self.rest(13)?;
        let unit = self.c.g.choir.unit(self.c.g.site(p));
        ensure!(
            unit.dial as usize == pitch && unit.delay as usize == delay,
            "Wrong pitch / offset"
        );
        self.note(&format!(
            "Tuned {p:?} to pitch {pitch}, delay {} ms",
            delay * 125
        ));
        Ok(())
    }
    fn provisioner(&mut self) -> Result<()> {
        use crate::recipes::Command;
        use glam::ivec3;
        self.note("Chapter four. No grants: rebuild the shore kiln as a bakery.");
        // Search, walk a dependency, and return using an actual painted hit.
        self.tap(KeyL)?;
        self.rest(13)?;
        self.tap(KeyF)?;
        for ch in ["c", "h", "u", "t", "e"] {
            self.c.g.type_query(ch);
            self.rest(4)?;
        }
        self.tap(Enter)?;
        ensure!(
            self.c.g.pane == Pane::Atlas && self.c.g.atlas_rows() == [43],
            "Chute search failed"
        );
        self.choose(Action::Atlas(Command::Pin(43)), Left)?;
        self.rest(16)?;
        self.still("need-a-chute")?;
        self.choose(Action::Atlas(Command::Follow(Boards)), Left)?;
        self.rest(18)?;
        self.still("trace-timber")?;
        self.choose(Action::Atlas(Command::Uses), Left)?;
        self.rest(27)?;
        ensure!(
            self.c.g.atlas.linked() == Some(Boards) && self.c.g.atlas_rows().contains(&43),
            "Uses filter lost the chute"
        );
        self.still("ways-to-use-timber")?;
        self.tap(Backspace)?;
        self.tap(Backspace)?;
        self.tap(KeyL)?;
        ensure!(
            self.c.g.pane == Pane::Play && self.c.g.atlas.pin == Some(43),
            "Pin didn't reach the HUD"
        );
        self.walk(-4.5, 3.54)?;
        self.turn(vec3(-6.40, 16.3, 4.4), 13)?;
        self.still("shopping-list")?;
        for x in [-6, -7] {
            self.harvest(ivec3(x, 16, 4), Cedar)?;
        }
        self.harvest(ivec3(-6, 16, 1), Poppy)?;
        self.walk(-0.49, 3.52)?;
        self.walk(1.86, 2.52)?;
        self.harvest(ivec3(4, 16, 1), Tap)?;
        let bin = ivec3(3, 16, -2);
        let source = self.c.g.site(bin);
        self.walk(2.5, 2.53)?;
        self.turn(vec3(3.5, 16.985, -1.5), 23)?;
        self.tap(KeyF)?;
        ensure!(
            self.c.g.pane == Pane::Storage,
            "Could not load sun cups: {:?}",
            self.c.g.focus
        );
        let flower = self
            .c
            .g
            .pack
            .slots
            .iter()
            .position(|s| s.kind == Poppy)
            .context("No sun cups on the shelf")?;
        self.c.physical_key(ShiftLeft, true);
        self.choose(Action::Slot(flower), Left)?;
        self.c.physical_key(ShiftLeft, false);
        self.rest(18)?;
        self.still("ingredients-in")?;
        self.tap(KeyE)?;
        self.walk(0.52, 2.42)?;
        self.walk(0.52, -2.53)?;
        self.craft(&[(0, 2), (3, 1), (9, 1), (34, 1)])?;
        self.tap(KeyL)?;
        self.rest(15)?;
        self.still("stock-in-hand")?;
        self.choose(Action::Atlas(Command::Make(43)), Left)?;
        ensure!(
            self.c.g.pack.count(Chute) == 4 && self.c.g.pack.count(Coil) == 0,
            "Chutes not built from the remaining coil"
        );
        self.tap(KeyP)?;
        self.tap(KeyL)?;
        self.equip(Pick)?;
        self.walk(0.52, -4.53)?;
        self.walk(2.29, -4.53)?;
        let inlet = ivec3(3, 16, -3);
        let kiln = inlet - IVec3::Z;
        let outlet = kiln - IVec3::Z;
        let elbow = outlet - IVec3::Z;
        let destination = elbow + IVec3::X;
        let inlet_switch = inlet + IVec3::X;
        let outlet_switch = outlet + IVec3::X;
        let sink = self.c.g.site(destination);
        let hearth = self.c.g.site(kiln);
        self.harvest(inlet, Hearth)?;
        self.equip(Store)?;
        self.place(destination, Store)?;
        self.equip(Tap)?;
        self.place(inlet_switch, Tap)?;
        self.place(outlet_switch, Tap)?;
        self.equip(Chute)?;
        for p in [inlet, elbow, outlet] {
            self.place(p, Chute)?;
            if p == elbow {
                continue;
            }
            self.turn(p.as_vec3() + vec3(0.5, 0.925, 0.5), 9)?;
            ensure!(
                self.c.g.focus.is_some_and(|h| h.p == p),
                "Wrong tile selected for configuration at {p}"
            );
            for _ in 0..3 {
                self.tap(KeyF)?;
                self.rest(7)?;
            }
        }
        self.equip(Hearth)?;
        self.place(kiln, Hearth)?;
        // A grass block from digging the doorway becomes a proper viewing
        // step. Jump and place it underfoot before inspecting the line.
        self.equip(Sward)?;
        let step = self.c.g.player.p.floor().as_ivec3().with_y(16);
        let at = self.c.g.player.p;
        self.turn(vec3(at.x + 0.07, 15.95, at.z), 19)?;
        self.tap(Space)?;
        for _ in 0..15 {
            if self.c.g.player.p.y > 17.02 {
                break;
            }
            self.tick()?;
        }
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.rest(16)?;
        ensure!(
            self.c.g.player.p.y > 16.99 && self.c.g.world.get(step) == Sward,
            "Missed step {step:?}, at {:?}: {:?}",
            self.c.g.player.p,
            self.c.g.focus
        );
        self.note("Jump placed a lookout from turf dug at the gateway.");
        self.c.physical_key(ShiftLeft, true);
        self.rest(11)?;
        self.turn(inlet.as_vec3() + vec3(0.5, 0.98, 0.5), 19)?;
        for _ in 0..3 {
            ensure!(
                self.c.g.focus.is_some_and(|h| h.p == inlet),
                "Not looking at intake {:?}",
                self.c.g.focus
            );
            self.tap(KeyF)?;
            self.rest(8)?;
        }
        self.c.physical_key(ShiftLeft, false);
        self.rest(11)?;
        self.turn(inlet.as_vec3() + vec3(0.5, 0.94, 0.5), 12)?;
        let g = &self.c.g;
        ensure!(
            crate::supply::goods(g.choir.unit(g.site(inlet))) == Meal
                && g.trace_chute(inlet).ok().is_some_and(|r| r.sink() == kiln)
                && g.trace_chute(outlet)
                    .ok()
                    .is_some_and(|r| r.sink() == destination),
            "Broken line: {} / {}",
            g.chute_label(inlet),
            g.chute_label(outlet)
        );
        self.rest(24)?;
        self.still("north-to-the-kiln")?;
        self.tap(KeyJ)?;
        self.rest(24)?;
        ensure!(
            self.c.g.choir.selected == Some(inlet.to_array()),
            "Chute not selected by survey"
        );
        self.still("intake-survey")?;
        self.choose(Action::Inspect(outlet.to_array()), Left)?;
        self.rest(22)?;
        self.still("outlet-survey")?;
        self.choose(Action::Inspect(elbow.to_array()), Left)?;
        self.rest(17)?;
        self.still("relay-survey")?;
        self.tap(KeyJ)?;
        let lift = |p: IVec3| p.as_vec3() + vec3(0.5, 0.966, 0.5);
        self.turn(lift(inlet_switch), 14)?;
        ensure!(
            self.c.g.focus.is_some_and(|h| h.p == inlet_switch),
            "Input switch occluded: {:?}",
            self.c.g.focus
        );
        self.tap(KeyF)?;
        self.turn(lift(inlet), 7)?;
        self.still("into-the-oven")?;
        let g = &self.c.g;
        let reserve = |g: &crate::sim::Game, k: Kind| {
            g.lockers[&source]
                .iter()
                .filter(|s| s.kind == k)
                .map(|s| s.n as u32)
                .sum::<u32>()
        };
        ensure!(
            g.choir.shipped == 1
                && g.fires.get(&hearth).is_some_and(|f| f.automated
                    && f.stock.kind == Meal
                    && f.stock.n == 3
                    && f.left > 0.)
                && reserve(g, Berry) + 5 == g.choir.picked
                && reserve(g, Poppy) == 0,
            "Material defect at intake: {} picked, {} stored, jobs {:?}",
            g.choir.picked,
            reserve(g, Berry),
            g.fires
        );
        self.turn(lift(kiln), 20)?;
        self.rest(62)?;
        ensure!(
            self.c.g.ready_basket(kiln) && self.c.g.pack.count(Meal) == 0,
            "Output not held for transfer"
        );
        self.still("three-sun-cakes")?;
        self.turn(lift(outlet_switch), 17)?;
        ensure!(
            self.c.g.focus.is_some_and(|h| h.p == outlet_switch),
            "Output switch occluded: {:?}",
            self.c.g.focus
        );
        self.tap(KeyF)?;
        self.turn(lift(elbow), 14)?;
        self.still("parcel-turns-east")?;
        self.rest(19)?;
        let g = &self.c.g;
        ensure!(
            g.choir.shipped == 2
                && g.fires.is_empty()
                && reserve(g, Berry) + 5 == g.choir.picked
                && g.lockers
                    .get(&sink)
                    .is_some_and(|v| v[0] == crate::pack::Stack::new(Meal, 3)),
            "Output not conserved"
        );
        self.turn(lift(destination), 13)?;
        self.tap(KeyF)?;
        ensure!(
            self.c.g.pane == Pane::Storage && self.c.g.locker == Some(sink),
            "Missing dispatch coffer"
        );
        self.rest(25)?;
        self.still("delivery-receipt")?;
        self.c.physical_key(ShiftLeft, true);
        self.choose(Action::Slot(crate::pack::CAPACITY), Left)?;
        self.c.physical_key(ShiftLeft, false);
        self.tap(KeyE)?;
        let g = &self.c.g;
        ensure!(
            g.pack.count(Meal) == 3 && g.lockers[&sink].iter().all(|s| s.empty()),
            "Unbalanced collection"
        );
        self.equip(Meal)?;
        self.turn(vec3(3.55, 16.76, -1.98), 33)?;
        self.rest(37)?;
        self.still("the-working-bakery")?;
        self.note(&format!("Fourth chapter complete. Made four chutes, used three, including an elbow. {} berries picked. Five berries and one sun cup fired. Three cakes delivered to coffer then taken by hand. {} berries remain. No auto-grants.",self.c.g.choir.picked,reserve(&self.c.g,Berry)));
        Ok(())
    }

    fn workshop_song(&mut self) -> Result<()> {
        use glam::ivec3;
        self.sail_home()?;
        self.tap(KeyJ)?;
        self.rest(41)?;
        ensure!(self.c.g.page == 2, "No plans");
        self.still("clockmaker-plans")?;
        self.rest(20)?;
        self.tap(KeyJ)?;
        self.craft(&[(33, 1), (34, 1), (36, 1), (37, 2), (38, 1), (40, 1)])?;
        self.harvest(ivec3(5, 16, -1), Rush)?;
        self.walk(4.5, 2.39)?;
        let a = ivec3(4, 16, -2);
        let b = ivec3(5, 16, 0);
        let lens = ivec3(5, 16, -2);
        let picker = ivec3(3, 16, -1);
        let tap = ivec3(4, 16, 1);
        let clock = ivec3(6, 16, -1);
        for (p, k) in [
            (a, Pipe),
            (lens, Lens),
            (picker, Picker),
            (ivec3(4, 16, -1), Coil),
            (ivec3(5, 16, -1), Coil),
            (b, Pipe),
            (ivec3(4, 16, 0), Coil),
        ] {
            self.equip(k)?;
            self.place(p, k)?;
        }
        self.tune(a, 2, 0)?;
        self.tune(b, 5, 3)?;
        self.walk(4.55, 3.8)?;
        self.harvest(ivec3(4, 16, 2), Fern)?;
        self.equip(Tap)?;
        self.place(tap, Tap)?;
        self.turn(tap.as_vec3() + vec3(0.5, 0.76, 0.5), 12)?;
        for p in [ivec3(2, 16, 0), ivec3(1, 16, 1)] {
            self.note(&format!(
                "Rose bed {p} {:?} on {:?}",
                self.c.g.world.get(p),
                self.c.g.world.get(p - IVec3::Y)
            ));
        }
        self.tap(KeyF)?;
        self.turn(vec3(3.47, 17.1, -0.41), 9)?;
        self.still("first-contact")?;
        self.rest(16)?;
        let bin = self.c.g.site(ivec3(3, 16, -2));
        let stored = |g: &crate::sim::Game| {
            g.lockers[&bin]
                .iter()
                .filter(|s| s.kind == Berry)
                .map(|s| s.n)
                .sum::<u16>()
        };
        ensure!(
            self.c.g.world.get(lens) == LensOn
                && self.c.g.choir.heard == 2
                && self.c.g.choir.picked == 2
                && stored(&self.c.g) == 2,
            "Power did not reach every branch: {:?} heard {}, picked {}, stored {}, focus {:?}",
            self.c.g.choir.live,
            self.c.g.choir.heard,
            self.c.g.choir.picked,
            stored(&self.c.g),
            self.c.g.focus
        );
        self.still("copper-choir")?;
        self.rest(18)?;
        self.tap(KeyJ)?;
        self.choose(Action::Inspect(b.to_array()), Left)?;
        self.rest(31)?;
        self.still("wiring-survey")?;
        self.tap(ArrowRight)?;
        self.tap(Tab)?;
        self.rest(12)?;
        self.tap(Tab)?;
        self.tap(KeyJ)?;
        self.turn(tap.as_vec3() + vec3(0.5, 0.76, 0.5), 12)?;
        self.tap(KeyF)?;
        self.rest(8)?;
        ensure!(
            self.c.g.world.get(lens) == Lens,
            "Switch failed to isolate the circuit"
        );
        self.walk(6.56, 2.7)?;
        self.equip(Pick)?;
        self.harvest(ivec3(6, 16, 1), Ochre)?;
        self.equip(Rotor)?;
        self.place(clock, Rotor)?;
        self.turn(vec3(4.65, 17.02, -0.41), 21)?;
        self.rest(81)?;
        ensure!(
            self.c.g.choir.heard >= 4 && self.c.g.choir.picked == 4 && stored(&self.c.g) == 4,
            "Automatic harvest: notes {}, picked {}, stored {}",
            self.c.g.choir.heard,
            self.c.g.choir.picked,
            stored(&self.c.g)
        );
        for at in [ivec3(2, 16, 0), ivec3(1, 16, 1)] {
            ensure!(
                self.c.g.world.get(at) == Seedling
                    && self.c.g.garden.contains_key(&self.c.g.site(at)),
                "Picker did not replant {at}"
            );
        }
        self.still("tide-clock")?;
        self.walk(2.5, 2.6)?;
        self.turn(vec3(3.5, 16.985, -1.5), 24)?;
        self.tap(KeyF)?;
        ensure!(
            self.c.g.pane == Pane::Storage,
            "Coffer not open: {:?}",
            self.c.g.focus
        );
        self.rest(31)?;
        self.still("auto-harvest")?;
        self.rest(24)?;
        self.tap(KeyE)?;
        self.turn(vec3(4.6, 17., -0.8), 32)?;
        self.rest(93)?;
        self.still("chorus")?;
        self.note(&format!("Chapter three: shore reached under own power, two scored pipes and lens on a switched circuit; repeating clock, {} notes; {} berries to storage and both bushes replanted.",self.c.g.choir.heard,self.c.g.choir.picked));
        self.doors()
    }

    /// Cut a flush trench rather than resting a pedal one block above the
    /// path. The buried coil makes the doorway work in either direction.
    fn doors(&mut self) -> Result<()> {
        use glam::ivec3;
        self.walk(-4.3, 2.52)?;
        self.harvest(ivec3(-7, 17, 3), Cedar)?;
        self.equip(Pick)?;
        self.harvest(ivec3(-6, 17, 4), Green)?;
        self.walk(-0.49, 1.51)?;
        self.walk(0.52, -1.47)?;
        self.craft(&[(0, 1), (42, 1), (35, 2), (39, 1)])?;
        self.walk(-0.48, 1.50)?;
        let sill = ivec3(-2, 15, 1);
        let gate = sill + IVec3::Y;
        let leaves = [gate, gate + IVec3::Y];
        let north = sill - IVec3::Z;
        let south = sill + IVec3::Z;
        self.equip(Pick)?;
        for p in [north, sill, south] {
            let ground = self.c.g.world.get(p);
            self.harvest(p, ground)?;
        }
        self.equip(Coil)?;
        self.place(sill, Coil)?;
        self.equip(Tread)?;
        self.place(north, Tread)?;
        self.place(south, Tread)?;
        self.still("two-way-sill")?;
        self.equip(Iris)?;
        for p in leaves {
            self.place(p, Iris)?;
        }
        self.walk(-0.54, 4.23)?;
        self.walk(-1.5, 4.22)?;
        self.turn(vec3(-1.5, 16.79, 1.51), 24)?;
        self.rest(12)?;
        self.still("lattice-shut")?;
        for (z, direction, label) in [(2.50, -1., "northbound"), (0.50, 1., "southbound")] {
            self.walk(-1.5, z)?;
            self.turn(vec3(-1.50, 17.13, 1.50 + direction * 2.), 15)?;
            self.rest(11)?;
            ensure!(
                leaves.iter().all(|&p| self.c.g.world.get(p) == IrisOpen),
                "Door failed to rise at {:?}: {:?}",
                self.c.g.player.p,
                self.c.g.choir.live
            );
            self.still(label)?;
            // Stop in the opening. Neither pedal is now powered. A timer
            // that closes blindly would suffocate the player right here.
            self.walk(-1.5, 1.5)?;
            self.rest(22)?;
            ensure!(
                leaves.iter().all(|&p| self.c.g.world.get(p) == IrisOpen)
                    && [north, sill, south].iter().all(|p| !self
                        .c
                        .g
                        .choir
                        .live
                        .contains_key(&p.to_array()))
                    && !crate::sim::blocked(&self.c.g.world, self.c.g.player.p),
                "Unsafe doorway at {:?}",
                self.c.g.player.p
            );
            self.note("Both pedals idle. Two gate leaves held open for a traveller.");
            self.walk(-1.50, 1.50 + direction * 2.8)?;
            self.turn(vec3(-1.50, 16.86, 1.5), 23)?;
            self.rest(16)?;
            ensure!(
                leaves.iter().all(|&p| self.c.g.world.get(p) == Iris),
                "Door stayed open on {label}"
            );
        }
        self.still("lattice-return")?;
        self.note("Two-way crossing complete. Both pedals powered the lift. Both leaves shut after passage.");
        self.turn(vec3(3.75, 16.83, -0.5), 29)?;
        self.rest(45)?;
        self.still("the-working-yard")?;
        Ok(())
    }

    /// Fixed framebuffer coordinates, not action lookup. Each press and
    /// release goes through Client, with a draw separating the two events.
    fn plot(
        &mut self,
        x: f32,
        y: f32,
        button: MouseButton,
        want: Option<[i32; 2]>,
        label: &str,
    ) -> Result<()> {
        let from = self.c.journal.pointer;
        for i in 1..=13 {
            let t = crate::terrain::smooth(i as f32 / 13.);
            self.c
                .pointer(from[0] + t * (x - from[0]), from[1] + t * (y - from[1]));
            self.tick()?;
        }
        let hit = self.c.g.hover;
        self.c.button(button, true);
        self.tick()?;
        self.c.button(button, false);
        self.rest(21)?;
        self.note(&format!(
            "{button:?} down/up at ({x},{y}) → {hit:?}; pin {:?}",
            self.c.g.log.pin
        ));
        ensure!(
            self.c.g.pane == Pane::Chart
                && self.c.g.log.pin == want
                && self.c.g.wake.cursor.is_none(),
            "Chart expected {want:?}"
        );
        self.still(label)?;
        self.rest(8)
    }
    fn chart_proof(&mut self) -> Result<()> {
        self.note(
            "Real chart hit regions at 1280 × 720, motion, mouse buttons and keyboard. Offscreen.",
        );
        self.rest(20)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(17)?;
        self.tap(KeyM)?;
        self.rest(16)?;
        ensure!(
            self.c
                .journal
                .hits
                .iter()
                .filter(|h| h.1 == Action::ChartSurface)
                .count()
                == 1
                && self.c.g.log.pin.is_none()
        );
        self.plot(872., 234., Left, Some([11, -36]), "east-spit-row")?;
        self.plot(404., 263., Left, Some([-12, -64]), "narrows-on-map")?;
        self.plot(404., 263., Right, None, "clear-narrows")?;
        self.plot(488., 331., Left, Some([9, -47]), "free-square")?;
        self.tap(ArrowRight)?;
        self.rest(12)?;
        self.tap(Enter)?;
        self.rest(20)?;
        ensure!(self.c.g.log.pin == Some([10, -47]));
        self.still("nudge-and-pin")?;
        self.plot(488., 331., Right, None, "clear-square-after-keys")?;
        self.plot(409., 263., Left, Some([-12, -64]), "medallion-precedence")?;
        self.tap(Tab)?;
        self.rest(12)?;
        self.tap(Enter)?;
        self.rest(20)?;
        ensure!(self.c.g.log.pin == Some([-34, -42]));
        self.still("west-shoal-by-keyboard")?;
        self.plot(994., 431., Left, None, "clear-button")?;
        self.tap(KeyM)?;
        self.rest(22)?;
        ensure!(self.c.g.pane == Pane::Play);
        self.note("Chart control course complete.");
        Ok(())
    }
    fn run(&mut self) -> Result<()> {
        use glam::ivec3;
        self.note(&format!(
            "Expedition seed {SEED}; {}×{} at {FPS}Hz",
            WIDTH, HEIGHT
        ));
        self.rest(24)?;
        self.still("title")?;
        self.choose(Action::Start(false), Left)?;
        self.rest(26)?;
        ensure!(
            self.c.g.pack.slots.iter().all(|s| s.empty()),
            "Expedition must start empty-handed"
        );
        self.still("arrival")?;
        self.walk(0.5, 2.05)?;
        self.turn(vec3(2.5, 16.44, 0.5), 21)?;
        self.tap(KeyF)?;
        ensure!(self.c.g.pack.count(Berry) == 3, "Roseberry harvest failed");
        self.rest(9)?;
        self.equip(Berry)?;
        self.turn(vec3(1.5, 15.99, 1.5), 18)?;
        self.c.physical_key(ShiftLeft, true);
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.c.physical_key(ShiftLeft, false);
        ensure!(
            self.c.g.world.get(ivec3(1, 16, 1)) == Seedling,
            "New bed not planted; aim {:?}",
            self.c.g.focus
        );
        self.rest(14)?;
        self.still("planting-a-berry")?;
        self.tap(Digit8)?;
        ensure!(self.c.g.pack.active().empty(), "Harvest with an empty hand");
        self.castaway()?;
        if self.strike {
            // Finish loading exactly one scene and force four complete readbacks
            // before starting the timer. No queue of 1,800 previous draws.
            prewarm(&mut self.c);
            for _ in 0..4 {
                self.c.draw(&self.view);
                let _ = self.c.r.pixels(&self.target)?;
            }
            self.c.r.wait()?;
            self.note("30 Hz wall-clock strike. One scene primed, four static readbacks, GPU drained before timing. Offscreen.");
            self.pace = Some(Pacing::new());
        }
        self.harvest(ivec3(6, 16, -1), Amber)?;
        if self.strike {
            self.rest(16)?;
            let times = &self.pace.as_ref().unwrap().times;
            let intended = times.len() as f32 / FPS as f32;
            let wall = *times.last().context("No paced frames")?;
            let max_error = times
                .iter()
                .enumerate()
                .map(|(i, &t)| (t - (i + 1) as f32 / FPS as f32).abs())
                .fold(0., f32::max);
            let mut list = String::from(
                "index,wall_seconds,media_seconds,gpu_readback_seconds,queued_seconds\n",
            );
            let p = self.pace.as_ref().unwrap();
            let complete = &p.complete;
            ensure!(
                times.len() == p.queued.len(),
                "Frame delivery trace incomplete"
            );
            ensure!(
                times.len() == complete.len(),
                "Readback timing trace incomplete"
            );
            for (i, &t) in times.iter().enumerate() {
                list += &format!(
                    "{i},{t:.6},{:.6},{:.6},{:.6}\n",
                    (i + 1) as f32 / FPS as f32,
                    complete[i],
                    p.queued[i]
                );
            }
            std::fs::write(self.folder.join("pacing.csv"), list)?;
            self.note(&format!("Paced duration {wall:.4}s; media {intended:.4}s; largest sample offset {max_error:.4}s."));
            return Ok(());
        }
        self.build_yard()?;
        self.choir()?;
        self.garden()?;
        self.turn(vec3(1.5, 17.5, -1.5), 25)?;
        ensure!(
            self.c.g.visits == 7
                && self.c.g.world.get(ivec3(1, 16, -2)) == Boards
                && self.c.g.world.get(ivec3(1, 17, -2)) == Lamp,
            "Round trip failed"
        );
        self.rest(16)?;
        self.still("home-again")?;
        self.walk(4.5, 2.5)?;
        self.walk(4.5, 0.35)?;
        self.coffer(true)?;
        self.walk(4.77, -1.36)?;
        ensure!(
            self.c.g.world.get(ivec3(1, 16, 1)) == Bush,
            "Berry crop didn't mature"
        );
        self.turn(vec3(3.5, 16.98, -2.5), 18)?;
        self.craft(&[(15, 1)])?;
        self.rest(55)?;
        self.still("kiln-at-work")?;
        self.rest(80)?;
        ensure!(
            self.c.g.fires.is_empty() && self.c.g.pack.count(Bar) == 3,
            "Copper strip delivery failed"
        );
        self.craft(&[(22, 1), (23, 1)])?;
        self.equip(Flute)?;
        self.walk(4.5, 2.5)?;
        self.walk(1.7, 4.7)?;
        self.turn(vec3(-14., 25., -47.), 24)?;
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        ensure!(self.c.g.solved, "Flute didn't sound");
        self.rest(19)?;
        self.still("first-song")?;
        self.rest(101)?;
        self.still("the-flock")?;
        self.tap(KeyG)?;
        self.rest(54)?;
        self.still("notes")?;
        self.tap(KeyG)?;
        self.rest(14)?;
        self.note("Route complete: four journal steps from an empty belt; three shores, working kiln, spindle, coffer, berry bed, repaired bridge and flute.");
        self.pilot()
    }
}

pub fn review(folder: &Path, mode: &str) -> Result<()> {
    let strike = mode == "--strike";
    let excerpt = matches!(mode, "--choir-film" | "--choir-review");
    let supply = matches!(mode, "--supply-film" | "--supply-review");
    let sight = matches!(mode, "--sight-film" | "--sight-review");
    let landfall = matches!(
        mode,
        "--landfall-check" | "--landfall-review" | "--landfall-film"
    );
    let post = matches!(mode, "--post-check" | "--post-review" | "--post-film");
    let reel = matches!(mode, "--reel-check" | "--reel-review" | "--reel-film");
    let watch = matches!(mode, "--watch-check" | "--watch-review" | "--watch-film");
    let rain = matches!(mode, "--rain-check" | "--rain-review" | "--rain-film");
    let measure = mode == "--kit-stream";
    let kit = measure || matches!(mode, "--kit-check" | "--kit-review" | "--kit-film");
    let helm = matches!(mode, "--helm-film" | "--helm-review");
    let dry = helm
        || mode == "--kit-check"
        || mode == "--rain-check"
        || mode == "--watch-check"
        || mode == "--reel-check"
        || mode == "--post-check"
        || mode == "--path-check"
        || mode == "--landfall-check"
        || excerpt
        || supply
        || sight;
    let chart = mode == "--chart-film";
    let film = strike
        || mode == "--helm-film"
        || mode == "--kit-film"
        || mode == "--rain-film"
        || mode == "--watch-film"
        || mode == "--reel-film"
        || mode == "--post-film"
        || mode == "--landfall-film"
        || chart
        || matches!(
            mode,
            "--film" | "--choir-film" | "--supply-film" | "--sight-film"
        );
    if film && io::stdout().is_terminal() {
        bail!("Pipe --film to an encoder accepting 1280×720 RGBA at 30 fps.")
    }
    if helm {
        if let Some(parent) = folder.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir(folder).context("Use a new folder for the skiff recording.")?;
    } else {
        std::fs::create_dir_all(folder)?;
    }
    let boot = std::time::Instant::now();
    let mut c = if landfall || post || reel || watch || rain || kit {
        let path = folder.join("charted-shelves");
        std::fs::create_dir(&path).context(
            "Use a fresh Chart House proof directory; no existing shelves will be re-used.",
        )?;
        crate::proof::memory_at(WIDTH, HEIGHT, Some(path))?
    } else {
        memory(WIDTH, HEIGHT)?
    };
    if !strike && !dry && !measure {
        prewarm(&mut c);
    }
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    // Cap the buffer at ~28 MiB: fast enough for a short pipe stall, never
    // proportional to the length of the film. The output worker is joined
    // before return, including on route failure, so encoder errors propagate.
    let (out, writer) = if film {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(8);
        let writer = std::thread::Builder::new().name("film-pipe".into()).spawn(
            move || -> io::Result<()> {
                let mut stream = io::stdout().lock();
                for frame in rx {
                    stream.write_all(&frame)?;
                }
                stream.flush()
            },
        )?;
        (Some(tx), Some(writer))
    } else {
        (None, None)
    };
    let mut v = Voyage {
        meter: measure.then(|| field_meter::Stream::new(boot, &c)),
        c,
        target,
        view,
        out,
        folder: folder.into(),
        frame: 0,
        events: String::new(),
        garden_log: rain.then(String::new),
        sound: Default::default(),
        strike,
        helm,
        dry,
        testing_recovery: false,
        pace: None,
    };
    let result = if kit {
        v.field_kit_route()
    } else if rain {
        v.rain_route()
    } else if watch {
        v.watch_route()
    } else if reel {
        v.reel_route()
    } else if post {
        v.post_route()
    } else if landfall {
        v.landfall()
    } else if chart {
        v.chart_proof()
    } else {
        v.run().and_then(|_| {
            if strike || helm {
                return Ok(());
            }
            if excerpt {
                v.dry = false;
                prewarm(&mut v.c);
                v.note("Begin Copper Choir excerpt. All prior inputs were simulated, not filmed.");
            }
            v.workshop_song()?;
            if excerpt {
                return Ok(());
            }
            if supply {
                v.dry = false;
                prewarm(&mut v.c);
                v.note("Begin Provisioner excerpt. All prior inputs were simulated, not filmed.");
            }
            v.provisioner()?;
            if supply {
                return Ok(());
            }
            if sight {
                v.dry = false;
                prewarm(&mut v.c);
                v.note("Begin Far Meridian excerpt. All prior inputs were simulated, not filmed.");
            }
            v.soundings()
        })
    };
    if let Err(ref e) = result {
        v.note(&format!("Failed: {e:#}"));
        let _ = v.still("failure");
    }
    v.out.take();
    if let Some(worker) = writer {
        worker
            .join()
            .map_err(|_| anyhow::anyhow!("Film writer panicked"))??;
    }
    std::fs::write(folder.join("route.txt"), v.events)?;
    if let Some(meter) = &v.meter {
        meter.write(folder)?;
    }
    if let Some(log) = v.garden_log {
        std::fs::write(folder.join("garden.csv"), log)?;
    }
    if result.is_ok() && !v.dry {
        v.sound.write(&folder.join("score.wav"))?;
    }
    v.c.r.wait()?;
    result
}
