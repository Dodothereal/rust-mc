//! The Copper Choir. Six-face circuits in the actual edited landscape.
//! Each eighth-second beat samples all sources, solves maximum remaining
//! reach, then commits actuators. No visit-order feedback or infinite loops.
use crate::{
    catalogue::Kind::{self, *},
    pack::{LOCKER, Stack, put},
    sim::{Cue, Game},
    tending::{Site, position, site_ok, soil},
    terrain::{focus_box, key_at},
    world::Journal,
};
use glam::{IVec3, Vec3, ivec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Cell = [i32; 3];
const STEPS: u8 = 12;
const INTERVAL: f32 = 0.125;
pub const NOTES: [&str; 8] = ["D4", "E4", "F#4", "A4", "B4", "D5", "E5", "F#5"];

/// Promote *before* multiplying. Beat slots are u8 but the last offset is 875 ms.
pub const fn delay_ms(step: u8) -> u16 {
    step as u16 * 125
}
const PERIODS: [u32; 4] = [16, 8, 64, 32];
const ADJ: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Z,
    IVec3::NEG_Z,
    IVec3::Y,
    IVec3::NEG_Y,
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    pub dial: u8,   // switch / reed pitch / clock ratio / chute direction
    pub delay: u8,  // reed latency in beats or chute filter
    pub held: bool, // edge detection survives a save and reload
    pub wait: u8,   // pending note mask, or number of chute conflicts lost
}
impl Control {
    fn accepts(self, k: Kind) -> bool {
        let Self {
            dial,
            delay,
            held,
            wait,
        } = self;
        match k {
            Pipe => dial < 8 && delay < 8 && wait <= 127,
            Chute => dial < 4 && delay < crate::supply::FILTERS && wait <= 127,
            Picker => dial == 0 && delay == 0 && wait == 0,
            Tap => dial < 2 && delay == 0 && wait == 0 && !held,
            Iris | IrisOpen => dial == 1 && delay == 0 && wait == 0 && !held,
            Rotor => dial < 4 && delay == 0 && wait == 0 && !held,
            _ => false,
        }
    }
    pub fn period(self) -> u32 {
        PERIODS[usize::from(self.dial % 4)]
    }
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    beat: u32,
    rest: f32,
    picked: u32,
    heard: u32,
    #[serde(default)]
    turn: u32,
    #[serde(default)]
    shipped: u32,
    units: Vec<(Site, Control)>,
}
impl Archive {
    pub fn includes_glass_filter(&self) -> bool {
        self.units.iter().any(|(_, u)| u.delay == 8)
    }
    pub fn valid(&self, edits: &[Vec<(Cell, Kind)>; 3], revision: u32) -> bool {
        if !self.rest.is_finite() || !(0.0..INTERVAL).contains(&self.rest) {
            return false;
        }
        let mut keys = BTreeSet::new();
        // Validate against the same last-write-wins terrain chart the loader sees.
        let mut parts = BTreeMap::new();
        for (realm, changes) in edits.iter().enumerate() {
            for &([x, y, z], k) in changes {
                let key = [realm as i32, x, y, z];
                if k.device() {
                    parts.insert(key, k);
                } else {
                    parts.remove(&key);
                }
            }
        }
        self.units.iter().all(|&(key, c)| {
            site_ok(&key)
                && keys.insert(key)
                && parts.get(&key).is_some_and(|&k| {
                    c.accepts(k)
                        && (revision >= 13 || (k.article() != Iris && (k != Chute || c.delay < 9)))
                })
        })
    }
    pub fn restore(self) -> Band {
        Band {
            beat: self.beat,
            rest: self.rest,
            picked: self.picked,
            heard: self.heard,
            turn: self.turn,
            shipped: self.shipped,
            units: self.units.into_iter().collect(),
            ..Band::default()
        }
    }
}
#[derive(Clone, Copy)]
pub struct Gesture {
    pub when: f32,
    pub target: Vec3,
    pub bin: Vec3,
}
#[derive(Default)]
pub struct Band {
    pub beat: u32,
    pub rest: f32,
    pub picked: u32,
    pub heard: u32,
    pub turn: u32,
    pub shipped: u32,
    pub parcels: VecDeque<crate::supply::Trip>,
    pub units: BTreeMap<Site, Control>,
    pub live: BTreeMap<Cell, u8>,
    pub selected: Option<Cell>,
    pub motion: BTreeMap<Cell, Gesture>,
    shore: i32,
}
impl Band {
    pub fn archive(&self) -> Archive {
        Archive {
            beat: self.beat,
            rest: self.rest,
            picked: self.picked,
            heard: self.heard,
            turn: self.turn,
            shipped: self.shipped,
            units: self.units.iter().map(|(&s, &v)| (s, v)).collect(),
        }
    }
    pub fn detach(&mut self, site: Site) {
        self.units.remove(&site);
        let xyz = position(&site).to_array();
        self.motion.remove(&xyz);
        self.live.remove(&xyz);
        self.parcels
            .retain(|parcel| !parcel.line.path().contains(&position(&site)));
    }
    pub fn unit(&self, site: Site) -> Control {
        self.units.get(&site).copied().unwrap_or_default()
    }
    fn enter(&mut self, shore: i32) {
        if self.shore != shore {
            self.shore = shore;
            self.motion.clear();
            self.parcels.clear();
            self.live.clear();
        }
    }
}
fn solve(devices: &Journal, sources: impl IntoIterator<Item = Cell>) -> BTreeMap<Cell, u8> {
    let mut hot = BTreeMap::new();
    let mut queue = VecDeque::new();
    for at in sources {
        hot.insert(at, STEPS + 1);
        queue.push_back((IVec3::from_array(at), STEPS));
    }
    while let Some((p, left)) = queue.pop_front() {
        for d in ADJ {
            let at = p + d;
            let xyz = at.to_array();
            let Some(&k) = devices.get(&xyz) else {
                continue;
            };
            if matches!(k, Tap | Rotor | Tread) || hot.contains_key(&xyz) {
                continue;
            }
            if k == Coil {
                if left == 0 {
                    continue;
                }
                hot.insert(xyz, left);
                queue.push_back((at, left - 1));
            } else {
                // A receiver draws on the terminal face; it is not a repeater.
                hot.insert(xyz, left + 1);
            }
        }
    }
    hot
}
impl Game {
    pub fn circuits_nearby(&self) -> Vec<Cell> {
        let at = self.player.p.floor().as_ivec3();
        let mut keys = self
            .world
            .devices
            .keys()
            .copied()
            .filter(|&p| {
                // Long-distance edits can exceed the range of a squared i32.
                let cell = IVec3::from_array(p);
                cell.as_i64vec3().distance_squared(at.as_i64vec3()) <= 32 * 32
                    && self.world.chunks.contains_key(&key_at(cell))
            })
            .collect::<Vec<_>>();
        keys.sort_by_key(|&p| (IVec3::from_array(p).distance_squared(at), p));
        keys
    }
    pub fn open_score(&mut self) {
        self.open(crate::sim::Pane::Journal);
        let keys = self.circuits_nearby();
        self.choir.selected = self
            .focus
            .map(|h| h.p.to_array())
            .filter(|p| keys.contains(p))
            .or_else(|| keys.first().copied());
        self.page = if self.choir.selected.is_some() { 1 } else { 2 };
    }
    pub fn score_key(&mut self, step: i32) {
        let keys = self.circuits_nearby();
        if keys.is_empty() {
            return;
        }
        let current = keys
            .iter()
            .position(|&p| Some(p) == self.choir.selected)
            .unwrap_or(0);
        let index = (current as i32 + step).rem_euclid(keys.len() as i32);
        self.choir.selected = Some(keys[index as usize]);
        self.page = 1;
        self.cues.push(Cue::Switch);
    }
    pub fn device_action(&self, p: IVec3, k: Kind) -> String {
        let unit = self.choir.unit(self.site(p));
        let on = self.choir.live.get(&p.to_array()).copied().unwrap_or(0);
        match k {
            Tap => if unit.dial == 1 {
                "ON   ·   F  Switch off"
            } else {
                "OFF   ·   F  Switch on"
            }
            .into(),
            Pipe => format!(
                "{}   +{} ms   ·   F  Tune   ·   Shift F  Delay",
                NOTES[unit.dial as usize],
                delay_ms(unit.delay)
            ),
            Rotor => format!("{} s   ·   F  Change tempo", unit.period() / 8),
            Tread => "Stand here to play a pulse".into(),
            LensOn => "Signal lens   ·   lit".into(),
            Iris | IrisOpen if unit.dial == 1 => "RMB   Release latch".into(),
            IrisOpen => "Lattice lift   ·   held open".into(),
            Iris => "RMB   Open lift".into(),
            Coil if on != 0 => format!("Copper coil   ·   live   ·   {} more", on - 1),
            Chute => self.chute_label(p),
            Picker if !self.has_bin(p) => "Picking arm   ·   needs adjacent coffer".into(),
            Picker => if on == 0 {
                "Picking arm   ·   awaiting pulse"
            } else {
                "Picking arm   ·   powered"
            }
            .into(),
            _ => format!("{}   ·   idle", k.name()),
        }
    }
    pub fn configure(&mut self, p: IVec3, k: Kind) {
        let site = self.site(p);
        match k {
            Iris | IrisOpen => {
                // A manual catch on any rail works the full continuous
                // column. Opening is immediate; release goes through the
                // exact same power/occupancy checks as a timed lift.
                let mut base = p;
                while matches!(self.world.get(base - IVec3::Y), Iris | IrisOpen) {
                    base -= IVec3::Y;
                }
                let mut top = p;
                while matches!(self.world.get(top + IVec3::Y), Iris | IrisOpen) {
                    top += IVec3::Y;
                }
                let pinned =
                    (base.y..=top.y).any(|y| self.choir.unit(self.site(p.with_y(y))).dial != 0);
                if !pinned && k == IrisOpen {
                    self.tip("Held open by the circuit or a traveller.");
                    return;
                }
                for y in base.y..=top.y {
                    let leaf = p.with_y(y);
                    let key = self.site(leaf);
                    if pinned {
                        self.choir.units.remove(&key);
                    } else {
                        self.choir.units.insert(
                            key,
                            Control {
                                dial: 1,
                                ..Control::default()
                            },
                        );
                        self.world.edit(leaf, IrisOpen);
                        self.choir.motion.insert(
                            leaf.to_array(),
                            Gesture {
                                when: self.time,
                                target: Vec3::ZERO,
                                bin: Vec3::ZERO,
                            },
                        );
                    }
                }
                self.cues.push(if pinned { Cue::Switch } else { Cue::Open });
                self.motion.begin(crate::hold::Gesture::Reach, Air);
                self.swing = 0.;
                self.lift = 0.;
            }
            Chute => {
                let u = self.choir.units.entry(site).or_default();
                u.wait = 0;
                if self.keys.shift() {
                    u.delay = (u.delay + 1) % crate::supply::FILTERS;
                } else {
                    u.dial = (u.dial + 1) % 4;
                }
                self.cues.push(Cue::Switch);
                self.motion.begin(crate::hold::Gesture::Reach, Air);
                self.swing = 0.;
                self.lift = 0.;
                self.notice = 0.;
            }
            Tap | Rotor | Pipe => {
                let u = self.choir.units.entry(site).or_default();
                if k == Tap {
                    u.dial ^= 1;
                }
                if k == Rotor {
                    u.dial = (u.dial + 1) % 4;
                }
                if k == Pipe {
                    if self.keys.shift() {
                        u.delay = (u.delay + 1) % 8;
                    } else {
                        u.dial = (u.dial + 1) % 8;
                    }
                    self.cues.push(Cue::Pipe(u.dial));
                } else {
                    self.cues.push(Cue::Switch);
                }
                self.motion.begin(crate::hold::Gesture::Reach, Air);
                self.swing = 0.;
                self.lift = 0.;
                self.choir.motion.insert(
                    p.to_array(),
                    Gesture {
                        when: self.time,
                        target: Vec3::ZERO,
                        bin: Vec3::ZERO,
                    },
                );
                let label = match k {
                    Tap if u.dial == 1 => "Switch on".to_owned(),
                    Tap => "Switch off".to_owned(),
                    Rotor => format!("Clock set to {} s", u.period() / 8),
                    _ => format!(
                        "Pipe set to {}   ·   +{} ms",
                        NOTES[u.dial as usize],
                        delay_ms(u.delay)
                    ),
                };
                self.tip(label);
            }
            _ => self.tip(k.hint()),
        }
    }
    fn has_bin(&self, at: IVec3) -> bool {
        ADJ.into_iter().any(|d| self.world.get(at + d) == Store)
    }
    fn pulse_picker(&mut self, at: IVec3) {
        // Trace the upper link of the articulated arm, not a ray straight
        // down through its own pivot. The latter rejects adjacent plants.
        let from = at.as_vec3() + vec3(0.5, 1.84, 0.5);
        if self.world.get(at + IVec3::Y).solid() {
            return;
        }
        let mut options = Vec::new();
        for dx in -3..=3 {
            for dz in -3..=3 {
                for dy in [-1, 0, 1] {
                    let p = at + ivec3(dx, dy, dz);
                    let d = p.distance_squared(at);
                    if d > 10
                        || d == 0
                        || self.world.get(p) != Bush
                        || !soil(self.world.get(p - IVec3::Y))
                    {
                        continue;
                    }
                    let (center, extent) = focus_box(p, Bush);
                    let aim = center + Vec3::Y * extent.y * 0.78;
                    if self
                        .world
                        .ray(from, aim - from, from.distance(aim) + 0.01)
                        .is_some_and(|h| h.p == p)
                    {
                        options.push((d, p.to_array()))
                    }
                }
            }
        }
        let Some((_, cell)) = options.into_iter().min() else {
            return;
        };
        let plant = IVec3::from_array(cell);
        for d in ADJ {
            let bin = at + d;
            if self.world.get(bin) != Store {
                continue;
            }
            let site = self.site(bin);
            let mut cells = self
                .lockers
                .get(&site)
                .cloned()
                .unwrap_or_else(|| vec![Stack::default(); LOCKER]);
            // Three berries leave the branch. Two go to storage; one is replanted.
            if !put(&mut cells, Stack::new(Berry, 2)).empty() {
                continue;
            }
            if !self.pick_crop(plant) {
                return;
            }
            self.lockers.insert(site, cells);
            self.choir.picked = self.choir.picked.saturating_add(2);
            self.choir.motion.insert(
                at.to_array(),
                Gesture {
                    when: self.time,
                    target: focus_box(plant, Bush).0,
                    bin: bin.as_vec3() + vec3(0.5, 1., 0.5),
                },
            );
            if from.distance_squared(self.player.p) < 144. {
                self.cues.push(Cue::Collect);
            }
            return;
        }
    }
    pub fn choir_step(&mut self, dt: f32) {
        self.choir.enter(self.world.realm as i32);
        if self.world.devices.is_empty() {
            return;
        }
        self.choir.rest += dt;
        while self.choir.rest >= INTERVAL {
            self.choir.rest -= INTERVAL;
            self.choir.beat = self.choir.beat.wrapping_add(1);
            self.choir.motion.retain(|_, g| self.time - g.when < 1.125);
            self.play_beat();
        }
    }
    fn play_beat(&mut self) {
        let underneath = (self.player.p - Vec3::Y * 0.08)
            .floor()
            .as_ivec3()
            .to_array();
        let devices: Journal = self
            .world
            .devices
            .iter()
            .filter(|(p, _)| {
                self.world
                    .chunks
                    .contains_key(&key_at(IVec3::from_array(**p)))
            })
            .map(|(p, k)| (*p, *k))
            .collect();
        let sources = devices.iter().filter_map(|(&p, &k)| {
            let u = self.choir.unit(self.site(IVec3::from_array(p)));
            match k {
                Tap => u.dial != 0,
                Tread => {
                    self.player.floor && !self.player.flying && !self.log.aboard && p == underneath
                }
                Rotor => self.choir.beat % u.period() < u.period() / 2,
                _ => false,
            }
            .then_some(p)
        });
        let mut hot = solve(&devices, sources);
        let mut gates = BTreeSet::new();
        let mut rising = Vec::new();
        for (&at, &k) in &devices {
            let p = IVec3::from_array(at);
            let on = hot.contains_key(&at);
            let site = self.site(p);
            let close = p.as_vec3().distance_squared(self.player.p) < 32. * 32.;
            match k {
                Lens | LensOn => {
                    if (k == LensOn) != on {
                        self.world.edit(p, if on { LensOn } else { Lens });
                    }
                }
                Iris | IrisOpen => {
                    if gates.contains(&at) {
                        continue;
                    }
                    // Sorted xyz visits a column bottom first. Treat it as one
                    // lift and only let it close after the player clears every leaf.
                    let mut top = p;
                    let mut open = false;
                    while let Some(Iris | IrisOpen) = devices.get(&top.to_array()) {
                        open |= hot.contains_key(&top.to_array())
                            || self.choir.unit(self.site(top)).dial == 1
                            || self.player.touches(top)
                            || self.post_reserves(top)
                            || (self.log.aboard
                                && self
                                    .player
                                    .p
                                    .distance_squared(top.as_vec3() + Vec3::splat(0.5))
                                    < 4.);
                        gates.insert(top.to_array());
                        top += IVec3::Y;
                    }
                    let mut changed = false;
                    for y in p.y..top.y {
                        let part = p.with_y(y);
                        if open {
                            hot.insert(part.to_array(), 1);
                        }
                        let next = if open { IrisOpen } else { Iris };
                        if self.world.get(part) != next && self.world.edit(part, next) {
                            changed = true;
                            self.choir.motion.insert(
                                part.to_array(),
                                Gesture {
                                    when: self.time,
                                    target: Vec3::ZERO,
                                    bin: Vec3::ZERO,
                                },
                            );
                        }
                    }
                    if changed && close {
                        self.cues.push(Cue::Open);
                    }
                }
                Chute => {
                    let u = self.choir.units.entry(site).or_default();
                    if on && !u.held {
                        rising.push(p);
                    }
                    u.held = on;
                }
                Pipe | Picker => {
                    let u = self.choir.units.entry(site).or_default();
                    let rise = on && !u.held;
                    u.held = on;
                    if k == Picker {
                        if rise {
                            self.pulse_picker(p);
                        }
                    } else {
                        let due = u.wait & 1 != 0;
                        u.wait >>= 1;
                        if rise && u.delay > 0 {
                            u.wait |= 1 << (u.delay - 1);
                        }
                        if due || rise && u.delay == 0 {
                            if close {
                                self.cues.push(Cue::Pipe(u.dial));
                            }
                            self.choir.heard = self.choir.heard.saturating_add(1);
                            self.choir.motion.insert(
                                at,
                                Gesture {
                                    when: self.time,
                                    target: Vec3::ZERO,
                                    bin: Vec3::ZERO,
                                },
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        self.dispatch(rising);
        self.choir.live = hot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        sim::Pane,
        terrain::{Realm, SEED},
        world::World,
    };
    use winit::keyboard::KeyCode::*;
    fn line(kinds: &[Kind]) -> Game {
        let mut g = Game::new(SEED, false);
        for (i, &k) in kinds.iter().enumerate() {
            assert!(g.world.edit(ivec3(14 + i as i32, 32, 1), k))
        }
        g
    }
    const ROOT: IVec3 = ivec3(14, 32, 1);
    #[test]
    fn score_beat_labels_do_not_wrap_even_in_release() {
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 6, 7].map(delay_ms),
            [0, 125, 250, 375, 500, 625, 750, 875]
        );
    }
    fn beat(g: &mut Game, n: usize) {
        for _ in 0..n {
            g.time += INTERVAL;
            g.choir_step(INTERVAL);
        }
    }
    #[test]
    fn twelve_coils_not_thirteen_feedback_ring_and_second_source() {
        let mut a = Journal::new();
        for x in 1..=13 {
            a.insert([x, 32, 0], Coil);
        }
        for x in 2..=11 {
            a.insert([x, 32, 1], Coil);
        }
        a.insert([0, 32, 0], Tap);
        a.insert([12, 32, -1], Lens);
        a.insert([13, 32, -1], Picker);
        a.insert([14, 32, 0], Tread);
        a.insert([12, 32, -2], Pipe);
        let one = solve(&a, [[0, 32, 0]]);
        assert_eq!(one[&[12, 32, 0]], 1);
        assert!(one.contains_key(&[12, 32, -1]));
        assert!(!one.contains_key(&[13, 32, -1]));
        assert!(!one.contains_key(&[13, 32, 0]));
        assert!(!one.contains_key(&[12, 32, -2]));
        let many = solve(&a, [[0, 32, 0], [14, 32, 0]]);
        assert_eq!(many, solve(&a, [[14, 32, 0], [0, 32, 0]]));
        assert!(many.contains_key(&[13, 32, -1]));
        assert_eq!(many[&[13, 32, 0]], 12);
        assert!(solve(&a, []).is_empty());
    }
    #[test]
    fn true_switch_input_across_seam_disconnects_cleanly() {
        let mut g = line(&[Tap, Coil, Coil, Lens]);
        let lens = ROOT + IVec3::X * 3;
        let seam = ROOT + IVec3::X;
        g.player.p = vec3(14.5, 32., 4.5);
        g.player.face(ROOT.as_vec3() + Vec3::splat(0.5));
        g.press(KeyF, true);
        g.press(KeyF, false);
        beat(&mut g, 1);
        assert_eq!(g.world.get(lens), LensOn);
        assert_eq!(g.world.devices[&lens.to_array()], LensOn);
        assert_eq!(g.choir.live[&seam.to_array()], 12);
        g.world.edit(seam, Air);
        beat(&mut g, 1);
        assert_eq!(g.world.get(lens), Lens);
        assert!(!g.world.devices.contains_key(&seam.to_array()));
        assert!(!g.choir.live.contains_key(&seam.to_array()));
        let mut w = World::new(
            SEED,
            Realm::Sound,
            glam::IVec2::ZERO,
            5,
            g.world.changes.clone(),
        );
        assert_eq!(w.devices, g.world.devices);
        w.cross(Realm::Hollow, glam::IVec2::ZERO);
        assert!(w.devices.is_empty());
        w.cross(Realm::Sound, glam::IVec2::ZERO);
        assert_eq!(w.devices, g.world.devices);
    }
    #[test]
    fn delayed_notes_survive_off_edges_and_shorter_pulses() {
        let mut g = line(&[Tap, Pipe]);
        let at = ROOT + IVec3::X;
        g.player.p = vec3(14.5, 32., 4.5);
        for _ in 0..3 {
            g.configure(at, Pipe);
        }
        g.press(ShiftLeft, true);
        for _ in 0..5 {
            g.configure(at, Pipe);
        }
        g.press(ShiftLeft, false);
        g.cues.clear();
        for _ in 0..3 {
            g.configure(ROOT, Tap);
            beat(&mut g, 1);
            g.configure(ROOT, Tap);
            beat(&mut g, 1);
        }
        assert_eq!(g.choir.heard, 1);
        g.open(Pane::Pack);
        let frozen = g.choir.archive();
        for _ in 0..48 {
            g.tick(0.1);
        }
        assert_eq!(g.choir.archive(), frozen);
        g.open(Pane::Play);
        beat(&mut g, 4);
        assert_eq!(g.choir.heard, 3);
        assert_eq!(g.cues.iter().filter(|&&c| c == Cue::Pipe(3)).count(), 3);
        beat(&mut g, 50);
        assert_eq!(g.choir.heard, 3);
    }
    #[test]
    fn one_secondary_gesture_never_toggles_a_device_twice_and_sneak_places_against_it() {
        use crate::pack::Stack;
        for kind in [Tap, Rotor, Pipe, Chute] {
            let mut g = Game::new(SEED, false);
            let at = ivec3(0, 16, 3);
            g.world.edit(at, kind);
            g.player.face(at.as_vec3() + Vec3::splat(0.5));
            g.pack.slots[0] = Stack::new(Boards, 4);
            g.click(false, true);
            assert!(!g.keys.right);
            for _ in 0..96 {
                g.tick(1. / 120.);
            }
            g.click(false, false);
            assert_eq!(g.choir.unit(g.site(at)).dial, 1, "{kind:?}");
            assert_eq!(g.pack.count(Boards), 4);
            g.press(ShiftLeft, true);
            g.click(false, true);
            g.click(false, false);
            g.press(ShiftLeft, false);
            assert_eq!(g.choir.unit(g.site(at)).dial, 1);
            assert_eq!(g.world.get(at + IVec3::Z), Boards, "{kind:?}");
            assert_eq!(g.pack.count(Boards), 3);
        }
    }
    #[test]
    fn a_build_drag_meeting_a_fresh_interactive_face_is_not_a_new_click() {
        use crate::pack::Stack;
        let mut g = Game::new(SEED, false);
        g.pack.slots[0] = Stack::new(Tap, 3);
        g.player.face(vec3(0.5, 15.99, 4.5));
        g.click(false, true);
        for _ in 0..80 {
            g.tick(1. / 120.);
        }
        let at = ivec3(0, 16, 4);
        assert_eq!(g.pack.count(Tap), 2);
        assert_eq!(g.choir.unit(g.site(at)).dial, 0);
        assert_eq!(g.world.get(at), Tap);
        g.click(false, false);
        g.click(false, true);
        g.click(false, false);
        assert_eq!(g.choir.unit(g.site(at)).dial, 1);
    }
    #[test]
    fn foot_pedal_lift_never_crushes_and_raycast_hits_only_posts() {
        let mut g = line(&[Tread, Iris]);
        let p = ROOT + IVec3::X;
        let above = p + IVec3::Y;
        let beyond = p + IVec3::NEG_Z;
        assert!(g.world.edit(above, Iris));
        g.world.edit(beyond, Lens);
        g.player.p = ROOT.as_vec3() + vec3(0.5, 1., 0.5);
        beat(&mut g, 1);
        assert_eq!(g.world.get(p), IrisOpen);
        assert_eq!(g.world.get(above), IrisOpen);
        let through = |world: &World, x: f32| {
            world
                .ray(p.as_vec3() + vec3(x, 0.5, 1.8), Vec3::NEG_Z, 4.)
                .unwrap()
                .p
        };
        assert_eq!(through(&g.world, 0.5), beyond);
        assert_eq!(through(&g.world, 0.035), p);
        assert_eq!(through(&g.world, 0.965), p);
        g.player.p = p.as_vec3() + vec3(0.5, 0., 0.5);
        beat(&mut g, 40);
        assert_eq!(g.world.get(p), IrisOpen);
        assert_eq!(g.world.get(above), IrisOpen);
        g.player.p += Vec3::Z * 2.;
        beat(&mut g, 1);
        assert_eq!(g.world.get(p), Iris);
        assert_eq!(g.world.get(above), Iris);
        assert_eq!(through(&g.world, 0.5), p);
        g.player.p = ROOT.as_vec3() + vec3(0.5, 1., 0.5);
        g.player.flying = true;
        beat(&mut g, 1);
        assert_eq!(g.world.get(p), Iris);
    }
    #[test]
    fn picker_can_reach_over_its_own_rim_and_a_replanted_sprout() {
        let mut g = line(&[Tap, Picker, Store]);
        let base = ROOT + IVec3::X;
        let first = base + ivec3(-1, 0, 1);
        let second = base + ivec3(-2, 0, 2);
        for at in [first, second] {
            g.world.edit(at - IVec3::Y, Turf);
            g.world.edit(at, Bush);
        }
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        assert_eq!(g.world.get(first), Seedling);
        assert_eq!(g.world.get(second), Bush);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        assert_eq!(g.world.get(second), Seedling);
        assert_eq!(g.choir.picked, 4);
    }
    #[test]
    fn full_coffer_obstruction_recovery_replant_and_exactly_once_per_rise() {
        let mut g = line(&[Tap, Picker, Store]);
        let p = ROOT + IVec3::X;
        let bin = g.site(ROOT + IVec3::X * 2);
        let crop = p + IVec3::Z * 2;
        g.world.edit(crop, Bush);
        g.world.edit(crop - IVec3::Y, Sward);
        let mut slots = vec![Stack::new(Amber, 64); LOCKER];
        slots[0] = Stack::new(Berry, 63);
        g.lockers.insert(bin, slots.clone());
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        assert_eq!(g.lockers[&bin], slots);
        assert_eq!(g.world.get(crop), Bush);
        g.lockers.get_mut(&bin).unwrap()[0].n = 62;
        beat(&mut g, 2);
        assert_eq!(g.world.get(crop), Bush);
        let wall = p + IVec3::Z;
        g.world.edit(wall, Boards);
        g.world.edit(wall + IVec3::Y, Boards);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        assert_eq!(g.choir.picked, 0);
        g.world.edit(wall, Air);
        g.world.edit(wall + IVec3::Y, Air);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        assert_eq!(g.choir.picked, 2);
        assert_eq!(g.world.get(crop), Seedling);
        assert_eq!(g.garden[&g.site(crop)], 0);
        assert_eq!(g.lockers[&bin][0].n, 64);
        g.lockers.get_mut(&bin).unwrap()[0] = Stack::default();
        for _ in 0..147 {
            g.garden_step(0.25);
        }
        assert_eq!(g.world.get(crop), Bush);
        beat(&mut g, 2);
        assert_eq!(g.choir.picked, 2);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        g.configure(ROOT, Tap);
        beat(&mut g, 1);
        assert_eq!(g.choir.picked, 4);
        assert_eq!(g.lockers[&bin][0].n, 2);
    }
    #[test]
    fn ratios_resolve_deterministically_and_powered_variants_cannot_be_farmed() {
        let mut g = line(&[Rotor, Pipe]);
        for (id, period) in PERIODS.into_iter().enumerate() {
            let from = g.choir.heard;
            g.choir.beat = 0;
            let unit = g.site(ROOT + IVec3::X);
            g.choir.units.remove(&unit);
            beat(&mut g, (period * 3 - 1) as usize);
            assert_eq!(g.choir.heard - from, 3, "ratio {id}");
            g.configure(ROOT, Rotor);
        }
        for (k, article) in [(IrisOpen, Iris), (LensOn, Lens)] {
            assert!(!Game::palette().contains(&k));
            assert!(Game::palette().contains(&article));
            assert_eq!(k.loot(), (article, 1));
            assert!(!Stack::new(k, 1).valid());
        }
    }
}
