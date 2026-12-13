//! First Light. The save records a block and the specific tile on which
//! the traveller stood. A bunk grants neither ownership of the surrounding
//! blocks nor permission to replace a damaged house on return.
use super::*;
#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
use crate::meridian::on_chart;
use serde::{Deserialize, Serialize};
const UP: IVec3 = IVec3::Y;
const SIDES: [IVec3; 4] = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X];
const TURN: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Berth {
    pub shore: Realm,
    pub chest: [i32; 3],
    pub door: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    Moor,
    Clear,
    Dawn,
    Dusk,
    Back,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Watch {
    pub site: IVec3,
    pub turn: Option<Cmd>,
    pub progress: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Survey {
    pub bunk: bool,
    pub footing: bool,
    pub clear: bool,
    pub lamp: bool,
    pub roof: bool,
    pub exit: Option<IVec3>,
}
impl Survey {
    pub fn good(self) -> bool {
        self.bunk && self.footing && self.clear && self.lamp && self.roof && self.exit.is_some()
    }
    pub fn reason(self) -> &'static str {
        if !self.bunk {
            "Set the berth on a firm floor."
        } else if !self.footing {
            "Stand beside it on level dry ground."
        } else if !self.clear {
            "Leave one air space above the berth and two on your tile."
        } else if !self.lamp {
            "Place a lantern beside the berth."
        } else if !self.roof {
            "Roof the berth and your tile at the same height."
        } else if self.exit.is_none() {
            "Leave a level way out from your tile."
        } else {
            "Ready. Recall still takes you to the landing."
        }
    }
}
pub(super) fn steady(k: Kind) -> bool {
    k.solid() && !k.canopy() && !k.device() && !matches!(k, Beacon | Bunk | Bed)
}
fn canopy(k: Kind) -> bool {
    k.worked()
        || matches!(
            k,
            Boards
                | Ivory
                | Cedar
                | Birch
                | Masonry
                | Tile
                | Green
                | Brick
                | Indigo
                | Saffron
                | Sail
                | SeaGlass
                | MilkGlass
                | Bellglass
        )
}
fn step(k: Kind) -> bool {
    k == Air || k.sprig()
}
fn legal(p: IVec3) -> bool {
    on_chart(p.x, p.z) && (BASE + 2..TOP - 2).contains(&p.y)
}
impl Berth {
    fn position(self) -> IVec3 {
        IVec3::from_array(self.chest)
    }
    pub fn feet(self) -> IVec3 {
        self.position() + SIDES[self.door as usize]
    }
    fn sensible(self) -> bool {
        self.door < 4 && legal(self.position()) && legal(self.feet())
    }
    pub fn valid(self, visited: u8, edits: &[([i32; 3], Kind)]) -> bool {
        if !self.sensible() || (visited & (1 << self.shore as u8)) == 0 {
            return false;
        }
        // A dim lamp or a newly obstructed door is a valid save. A stale
        // claim to a mined or duplicated berth is not.
        let mut found = edits.iter().filter(|(p, _)| *p == self.chest);
        found.next().is_some_and(|(_, v)| *v == Bunk) && found.next().is_none()
    }
    fn examine(self, g: &Game) -> Survey {
        let chest = self.position();
        let tile = self.feet();
        let k = |p| g.world.get(p);
        let bunk = k(chest) == Bunk && steady(k(chest - UP));
        let footing = steady(k(tile - UP));
        let available =
            |p| !g.post_reserves(p) && !g.post_reserves(p + UP) && !g.post_reserves(p - UP);
        let clear =
            k(chest + UP) == Air && k(tile) == Air && k(tile + UP) == Air && available(tile);
        // A fitted light is part of the shelter, not just a bright cell.
        // Exclude luminous minerals, glass, kiln fires and powered lenses.
        let lantern = |p| matches!(k(p), Lamp | PearlShade | BlueShade);
        let lamp = SIDES
            .into_iter()
            .any(|d| lantern(chest + d) || lantern(chest + d + UP));
        let roof = [2, 3].into_iter().any(|h| {
            [tile, chest]
                .into_iter()
                .all(|p| canopy(k(p + h * UP)) && (h == 2 || k(p + 2 * UP) == Air))
        });
        let exit = [self.door, (self.door + 1) % 4, (self.door + 3) % 4]
            .into_iter()
            .map(|dir| SIDES[dir as usize])
            .find(|d| {
                let a = tile + *d;
                legal(a) && steady(k(a - UP)) && step(k(a)) && step(k(a + UP)) && available(a)
            });
        Survey {
            bunk,
            footing,
            clear,
            lamp,
            roof,
            exit,
        }
    }
}
impl Game {
    // An editable landing block can sit over a cave and under the
    // unbreakable cap of the Glassdeep. Do not rank that whole column
    // ahead of a step sideways on the pier. One level of climb costs two
    // steps, preferring the lower tile on ties. Search in bounded rings;
    // no later ring can beat a tile cheaper than its horizontal radius.
    fn walkable_quay(&self, origin: IVec3, radius: i32) -> Option<IVec3> {
        let mut best = None;
        let mut cost = i32::MAX;
        for d in 0..=radius {
            if d >= cost {
                break;
            }
            for z in -d..=d {
                for x in -d..=d {
                    if x.abs() != d && z.abs() != d {
                        continue;
                    }
                    let steps = x.abs() + z.abs();
                    for level in 0..TOP {
                        let score = steps + level * 2;
                        if score >= cost {
                            break;
                        }
                        for dy in [-level, level] {
                            let p = origin + IVec3::new(x, dy, z);
                            if self.dry_landing(p)
                                && SIDES.iter().any(|side| self.dry_landing(p + *side))
                            {
                                best = Some(p);
                                cost = score;
                                break;
                            }
                            if level == 0 {
                                break;
                            }
                        }
                    }
                }
            }
        }
        best
    }
    pub(super) fn quay(&mut self) -> Option<Vec3> {
        if [-32, 32].into_iter().any(|x| {
            [-32, 32]
                .into_iter()
                .any(|z| !self.world.chunks.contains_key(&key(x, z + 5)))
        }) {
            self.world.cross(self.world.realm, IVec2::ZERO);
        }
        let boot = |p: IVec3| p.as_vec3() + Vec3::new(0.5, 0.001, 0.5);
        if let Some(p) = self.walkable_quay(HOME.floor().as_ivec3(), 32) {
            return Some(boot(p));
        }
        // Exceptional maps only. Probe the surrounding coastline in a
        // bounded order with its real edits and the same clearance tests;
        // never stamp a pad onto a build or reuse an unchecked HOME.
        for ring in [4, 8, 16, 24, 32] {
            for d in SIDES {
                let key = IVec2::new(d.x, d.z) * ring;
                let origin = IVec3::new(key.x * SIDE + 8, 16, key.y * SIDE + 8);
                self.world.cross(self.world.realm, key);
                if let Some(p) = self.walkable_quay(origin, 9) {
                    return Some(boot(p));
                }
            }
        }
        None
    }
    pub(super) fn dry_landing(&self, p: IVec3) -> bool {
        // Glassdeep's choir vault ends below the floating basalt
        // shelves. Never use its roof as an emergency route. All three
        // shores reject the map cap, active devices and leaf canopies.
        (1..TOP - 1).contains(&p.y)
            && (self.world.realm != Realm::Hollow || p.y <= 26)
            && steady(self.world.get(p - UP))
            && step(self.world.get(p))
            && step(self.world.get(p + UP))
            && !self.post_reserves(p - UP)
            && !self.post_reserves(p)
            && !self.post_reserves(p + UP)
    }
    pub fn marked_here(&self) -> bool {
        self.berth
            .is_some_and(|b| b.shore == self.world.realm && b.position() == self.watch.site)
    }
    pub fn proposed_berth(&self) -> Option<(Berth, Survey)> {
        if self.pane != Pane::Watch
            || self.during_title
            || self.portal.is_some()
            || self.log.aboard
            || self.bearings.abroad
            || self.player.flying
            || self.player.swim
            || self.player.health <= 0.
        {
            return None;
        }
        let p = &self.player;
        let foot = cell(p.p, p.carry, Vec3::Y * 0.004);
        if (p.p.y + p.carry.y - foot.y as f32).abs() > 0.012
            || p.vel.y.abs() > 0.25
            || p.blocked(&self.world)
        {
            return None;
        }
        let door = SIDES.iter().position(|d| foot == self.watch.site + *d)? as u8;
        let site = Berth {
            shore: self.world.realm,
            chest: self.watch.site.to_array(),
            door,
        };
        if !site.sensible() {
            return None;
        }
        Some((site, site.examine(self)))
    }
    pub(super) fn visit_berth(&mut self, site: IVec3) {
        if self.bearings.abroad {
            self.tip("No watches beyond the home meridian.");
            return;
        }
        self.open(Pane::Watch);
        self.watch = Watch {
            site,
            ..Default::default()
        };
        self.notice = 0.;
        self.cues.push(Cue::Open);
    }
    pub(super) fn watch_key(&mut self, k: KeyCode) {
        let cmd = match k {
            Enter | NumpadEnter | KeyF => Cmd::Moor,
            KeyD | Digit1 => Cmd::Dawn,
            KeyN | Digit2 => Cmd::Dusk,
            Backspace | Delete => Cmd::Clear,
            Escape => Cmd::Back,
            _ => return,
        };
        self.watch_command(cmd);
    }
    pub(super) fn watch_command(&mut self, cmd: Cmd) {
        if self.pane != Pane::Watch {
            return;
        }
        if cmd == Cmd::Back {
            self.open(Pane::Play);
            self.notice = 0.;
            return;
        }
        if self.watch.turn.is_some() {
            return;
        }
        if cmd == Cmd::Clear {
            if self.marked_here() {
                self.berth = None;
                self.open(Pane::Play);
                self.pending_save = true;
                self.cues.push(Cue::Switch);
                self.tip("Mark untied   ·   Return at the landing");
            }
            return;
        }
        let Some((site, check)) = self.proposed_berth() else {
            self.tip("Plant both feet on a level tile by the berth.");
            return;
        };
        if !check.good() {
            self.tip(check.reason());
            return;
        }
        match cmd {
            Cmd::Moor => {
                self.berth = Some(site);
                self.open(Pane::Play);
                self.pending_save = true;
                self.cues.push(Cue::Chime);
                self.tip("Berth marked   ·   Recall stays at the landing");
            }
            Cmd::Dawn | Cmd::Dusk => {
                self.watch.turn = Some(cmd);
                self.watch.progress = 0.;
                self.notice = 0.;
                self.cues.push(Cue::Buoy(0));
            }
            Cmd::Back | Cmd::Clear => unreachable!(),
        }
    }
    pub fn watch_clock(&self) -> f32 {
        let target = match self.watch.turn {
            Some(Cmd::Dawn) => 0.270,
            Some(Cmd::Dusk) => 0.795,
            _ => return self.clock,
        };
        if self.watch.progress >= 1. {
            return target;
        }
        // Keep the horizon still for the first and last second of the
        // camera's sweep. No simulation clock is touched by this preview.
        let f = ((self.watch.progress - 0.155) / 0.69).clamp(0., 1.);
        let offset = (target - self.clock).rem_euclid(1.);
        (self.clock + smooth(f) * if offset < 0.0001 { 1. } else { offset }).rem_euclid(1.)
    }
    pub(super) fn watch_view(&self, view: &mut View) {
        if self.pane != Pane::Watch || self.watch.turn.is_none() {
            return;
        }
        let Some(dir) = self.proposed_berth().and_then(|(_, s)| s.exit) else {
            return;
        };
        let f = self.watch.progress;
        let move_by = smooth((f.min(1. - f) / 0.15).clamp(0., 1.));
        let d = dir.as_vec3();
        let yaw = self.player.yaw;
        let delta = (d.x.atan2(-d.z) - yaw + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let (s, c) = (yaw + delta * move_by).sin_cos();
        let (y, h) = (self.player.pitch * (1. - move_by) + 0.085 * move_by).sin_cos();
        view.forward = Vec3::new(s * h, y, -c * h);
        view.fov += (79. - view.fov) * move_by;
        view.clock = self.watch_clock();
    }
    // A watch is transactional: only the sun angle changes, and only on
    // completion. Saving or closing mid-watch preserves the old value.
    pub(super) fn tick_watch(&mut self, dt: f32) {
        if self.watch.turn.is_none() {
            return;
        }
        if !self.proposed_berth().is_some_and(|(_, s)| s.good()) {
            self.open(Pane::Play);
            self.tip("Shelter changed. The watch was cancelled.");
            return;
        }
        let from = self.watch.progress;
        self.watch.progress = (from + dt / TURN).min(1.);
        for (f, n) in [(0.23, 1), (0.5, 2), (0.77, 1)] {
            if from < f && self.watch.progress >= f {
                self.cues.push(Cue::Buoy(n));
            }
        }
        if self.watch.progress >= 1. {
            let dawn = self.watch.turn == Some(Cmd::Dawn);
            self.clock = self.watch_clock();
            self.open(Pane::Play);
            self.pending_save = true;
            self.cues.push(Cue::Chime);
            self.tip(if dawn {
                "First light   ·   Dawn watch"
            } else {
                "Last light   ·   Evening watch"
            });
        }
    }
    // A loaded shelter can say where the next step lands. For a distant
    // chunk keep the promise conditional, then recheck on actual return.
    fn local_berth(&self, feet: IVec3) -> bool {
        [(-3, -3), (-3, 3), (3, -3), (3, 3)]
            .into_iter()
            .all(|(x, z)| {
                self.world
                    .chunks
                    .contains_key(&key_at(feet + IVec3::new(x, 0, z)))
            })
    }
    pub fn return_caption(&self) -> (&'static str, &'static str) {
        let Some(b) = self.berth.filter(|_| self.can_try_berth()) else {
            return ("Your field kit is safe.", "Return to the landing");
        };
        if !self.local_berth(b.feet()) {
            return (
                "Your kit is safe. The berth is far away.",
                "Check berth, else landing",
            );
        }
        let s = b.examine(self);
        if s.good() {
            return (
                "Your kit is safe. Both tiles are clear.",
                "Wake at the berth",
            );
        }
        let why = if !s.footing || !s.bunk {
            "Kit safe. The shelter needs firm footing."
        } else if !s.clear {
            "Kit safe. The berth is obstructed."
        } else if !s.lamp {
            "Kit safe. The berth has no lantern."
        } else if !s.roof {
            "Kit safe. The roof needs repair."
        } else {
            "Kit safe. The exit is blocked."
        };
        (why, "Return to the landing")
    }
    fn can_try_berth(&self) -> bool {
        !self.bearings.abroad
            && self
                .berth
                .is_some_and(|b| b.shore == self.world.realm && b.sensible())
    }
    pub(super) fn wake_at_berth(&mut self) -> bool {
        if !self.can_try_berth() {
            return false;
        }
        let Some(b) = self.berth else {
            return false;
        };
        let feet = b.feet();
        let middle = key_at(feet);
        if !self.local_berth(feet) {
            self.world.cross(b.shore, middle);
        }
        let check = b.examine(self);
        let Some(dir) = check.exit.filter(|_| check.good()) else {
            return false;
        };
        let p = &mut self.player;
        p.p = feet.as_vec3() + Vec3::new(0.5, 0.001, 0.5);
        p.yaw = (dir.x as f32).atan2(-dir.z as f32);
        p.immune = 2.;
        self.progress = 0.;
        self.focus = None;
        self.populate();
        true
    }
}

#[cfg(test)]
#[test]
fn port_ceilings_shelter_a_berth_without_turning_raw_earth_into_roofing() {
    for &k in &crate::catalogue::ALL[81..109] {
        assert!(canopy(k) && k.sheds_rain());
    }
    assert!(!canopy(Loam) && !canopy(Leaves));
}
