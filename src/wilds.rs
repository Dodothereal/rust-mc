//! Tidewatch. One family territory per patch of coast. Positions are integer
//! cells plus a timed crossing, not two-million-metre floats. The three
//! journals stay independent, including while a territory is streamed out.
use crate::{
    catalogue::Kind::{self, *},
    meridian::{cell, on_chart},
    sim::{Cue, Game, HOME, Pane, Player, STEP},
    terrain::{BASE, Realm, TOP, bits, hash, smooth},
    world::World,
};
use glam::{IVec3, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[cfg(test)]
#[path = "gait_trial.rs"]
mod gait_trial;
#[cfg(test)]
#[path = "wilds_tests.rs"]
mod tests;
#[path = "wilds_trial.rs"]
pub mod trial;

const WIDTH: i32 = 11;
const LIVE: usize = 48;
const SLEEP: u16 = 90 * 120;
const FIRST_WATCH: f32 = 120.;
const REFUGE: f32 = 82.;
const STEP_IN: f32 = 36.;
const STEP_OUT: f32 = 47.;
const DEFLECT: f32 = 4.25;
const WAKE: u16 = 3 * 120;
const ORIGIN: Vec3 = vec3(0.5, 0., 0.5);
const CARDINAL: [IVec3; 4] = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X];
type Cell = [i32; 3];
type Patch = [i32; 2];

#[derive(Copy, Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Species {
    Spoonbill,
    Flagbuck,
    Hermit,
    Axolotl,
    Thistle,
    Sawtooth,
    DeepIris,
    Sunwheel,
}
use Species::*;
impl Species {
    pub fn hostile(self) -> bool {
        matches!(self, Sawtooth | DeepIris | Sunwheel)
    }
    pub fn core(self) -> f32 {
        match self {
            Sawtooth => 0.53,
            DeepIris => 0.84,
            Sunwheel => 1.02,
            Spoonbill => 0.73,
            Flagbuck => 0.59,
            Hermit => 0.28,
            Axolotl => 0.25,
            Thistle => 0.41,
        }
    }
    fn telegraph(self) -> u16 {
        match self {
            Sawtooth => 162,
            DeepIris => 240,
            Sunwheel => 198,
            _ => 0,
        }
    }
    fn recovery(self) -> u16 {
        match self {
            Sawtooth => 420,
            DeepIris => 540,
            Sunwheel => 480,
            _ => 0,
        }
    }
    fn reach(self) -> f32 {
        match self {
            Sawtooth => 2.45,
            DeepIris => 3.25,
            Sunwheel => 2.96,
            _ => 0.,
        }
    }
    fn stride(self) -> u8 {
        match self {
            Spoonbill => 94,
            Flagbuck => 72,
            Thistle => 66,
            Axolotl => 101,
            Hermit => 102,
            Sawtooth => 77,
            DeepIris => 91,
            Sunwheel => 65,
        }
    }
}
fn patch(at: IVec3) -> Patch {
    [at.x.div_euclid(WIDTH), at.z.div_euclid(WIDTH)]
}
fn mark(seed: u32, realm: Realm, [x, z]: Patch) -> u32 {
    bits(x, z, realm.seed(seed) ^ 0x7d13_af83)
}
// The oldest expedition's farthest story pier also gets a buffer. Use
// f64 here because patch centres can be millions of blocks from the quay.
fn species(seed: u32, realm: Realm, area: Patch) -> Species {
    let n = mark(seed, realm, area);
    let [x, z] = area.map(|v| v as f64 * WIDTH as f64 + 5.5);
    if n.is_multiple_of(4) && x * x + z * z >= (REFUGE as f64 + 9.).powi(2) {
        return [Sawtooth, DeepIris, Sunwheel][realm as usize];
    }
    let table = match realm {
        Realm::Sound => [Spoonbill, Flagbuck, Hermit, Thistle],
        Realm::Hollow => [Axolotl, Hermit, Axolotl, Thistle],
        Realm::Orchard => [Thistle, Flagbuck, Spoonbill, Flagbuck],
    };
    table[(n >> 5) as usize % 4]
}
fn inside(p: IVec3) -> bool {
    on_chart(p.x, p.z) && (BASE + 2..TOP - 1).contains(&p.y)
}
fn natural(k: Kind) -> bool {
    matches!(
        k,
        Sward
            | Turf
            | Loam
            | Ochre
            | Sand
            | Shingle
            | Limestone
            | Slate
            | Basalt
            | Vein
            | Velvet
            | Fossil
            | Cloud
            | Frost
    )
}
fn footing(w: &World, p: IVec3) -> bool {
    inside(p)
        && natural(w.get(p - IVec3::Y))
        && (0..2).all(|i| {
            let k = w.get(p + IVec3::Y * i);
            k == Air || k.sprig() && !matches!(k, Bush | BerryBloom | Seedling)
        })
}
// Walk the high lip first (low lip last on descent). Never cut through
// the corner of the step or beneath an overhanging two-block doorway.
fn lane(w: &World, a: IVec3, b: IVec3) -> bool {
    if !footing(w, b) {
        return false;
    }
    if a.y == b.y {
        return true;
    }
    let low = if a.y < b.y { a } else { b };
    w.get(low + IVec3::Y * 2) == Air
}
fn angle(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Crossing {
    to: Cell,
    tick: u8,
    haste: bool,
}
impl Crossing {
    fn duration(self, a: IVec3, animal: Species) -> u8 {
        let n = animal.stride();
        (if self.haste { n * 2 / 3 } else { n }) + if self.to[1] == a.y { 0 } else { 45 }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resident {
    pub animal: Species,
    feet: Cell,
    edge: Option<Crossing>,
    pub yaw: f32,
    tick: u32,
    pause: u16,
    charge: u16,
    rest: u16,
    // Feeding eases out once at departure, not once per footstep. Retain
    // this short pose transition over a save without touching the old walk.
    #[serde(default, skip_serializing_if = "alert_head")]
    browse: u8,
}
const BROWSE: u8 = 96;
fn alert_head(t: &u8) -> bool {
    *t == 0
}
impl Resident {
    fn start(at: IVec3, animal: Species, n: u32) -> Self {
        Self {
            animal,
            feet: at.to_array(),
            edge: None,
            yaw: angle((n % 628) as f32 * 0.01),
            tick: n % 60_000,
            pause: 42 + (n % 117) as u16,
            charge: 0,
            rest: 0,
            browse: 0,
        }
    }
    fn tile(&self) -> IVec3 {
        IVec3::from_array(self.feet)
    }
    fn area(&self) -> Patch {
        patch(self.tile())
    }
    fn valid(&self, seed: u32, shore: Realm) -> bool {
        let a = self.tile();
        inside(a)
            && self.animal == species(seed, shore, self.area())
            && (-PI - 0.0001..=PI + 0.0001).contains(&self.yaw)
            && self.pause <= 420
            && (self.browse == 0 || self.animal == Flagbuck && self.browse <= BROWSE)
            && self.charge <= self.animal.telegraph()
            && self.rest <= self.animal.recovery()
            && (self.charge == 0 || self.rest == 0 && self.pause == 0 && self.edge.is_none())
            && self.edge.is_none_or(|edge| {
                let b = IVec3::from_array(edge.to);
                if !inside(b) || patch(b) != self.area() {
                    return false;
                }
                let dist = (a - b).abs();
                self.pause == 0
                    && dist.x + dist.z == 1
                    && dist.y <= 1
                    && edge.tick < edge.duration(a, self.animal)
            })
    }
    fn grounded(&self, w: &World) -> bool {
        footing(w, self.tile())
            && self
                .edge
                .is_none_or(|e| lane(w, self.tile(), IVec3::from_array(e.to)))
    }
    pub fn phase(&self) -> f32 {
        // Keep breathing, eyelid and step phases away from large world time.
        (self.tick % 120_000) as f32 * STEP
    }
    pub fn charge(&self) -> f32 {
        self.charge as f32 / self.animal.telegraph().max(1) as f32
    }
    pub fn pulse(&self) -> f32 {
        if self.rest == 0 {
            return 0.;
        }
        (1. - (self.animal.recovery() - self.rest) as f32 / 53.).max(0.)
    }
    fn feed(&mut self, calm: bool) {
        if self.animal == Flagbuck {
            self.browse = if calm {
                (self.browse + 1).min(BROWSE)
            } else {
                self.browse.saturating_sub(1)
            };
        }
    }
    pub fn grazing(&self) -> f32 {
        smooth(f32::from(self.browse) / f32::from(BROWSE))
    }
    pub fn pace(&self) -> f32 {
        self.edge.map_or(0., |e| {
            let u = e.tick as f32 / e.duration(self.tile(), self.animal) as f32;
            (u * PI).sin()
                * if (self.feet[0] ^ self.feet[2]) & 1 == 0 {
                    1.
                } else {
                    -1.
                }
        })
    }
    /// Motion measured from the exact start cell, before camera rounding.
    /// No visual oscillator or phase needs to enter the save format.
    pub fn trail(&self) -> (Vec3, Vec3) {
        let Some(edge) = self.edge else {
            return (Vec3::ZERO, Vec3::ZERO);
        };
        let origin = self.tile();
        (
            self.at(origin.as_vec3()) - ORIGIN,
            (IVec3::from_array(edge.to) - origin).as_vec3(),
        )
    }
    pub fn level(&self) -> bool {
        self.edge.is_none_or(|e| e.to[1] == self.feet[1])
    }
    pub fn at(&self, origin: Vec3) -> Vec3 {
        let a = self.tile();
        let base = (a.as_vec3() - origin) + ORIGIN;
        let Some(e) = self.edge else {
            return base;
        };
        let delta = (IVec3::from_array(e.to) - a).as_vec3();
        let u = e.tick as f32 / e.duration(a, self.animal) as f32;
        let (x, y) = if delta.y > 0. {
            (smooth((u - 0.44) / 0.56), smooth(u / 0.44))
        } else if delta.y < 0. {
            (smooth(u / 0.56), smooth((u - 0.56) / 0.44))
        } else {
            (smooth(u), 0.)
        };
        base + delta.with_y(0.) * x + Vec3::Y * (delta.y * y)
    }
    fn turn(&mut self, to: Vec3) {
        if to.with_y(0.).length_squared() > 0.0001 {
            let target = to.x.atan2(-to.z);
            self.yaw = angle(self.yaw + angle(target - self.yaw).clamp(-0.081, 0.081));
        }
    }
    fn step_edge(&mut self) {
        let Some(mut e) = self.edge else {
            return;
        };
        let mut delta = (IVec3::from_array(e.to) - self.tile()).as_vec3();
        self.feed(false);
        if self.animal == Hermit {
            delta = Vec3::Y.cross(delta);
        }
        self.turn(delta);
        e.tick += 1;
        if e.tick >= e.duration(self.tile(), self.animal) {
            self.feet = e.to;
            self.edge = None;
            self.pause = if e.haste {
                3
            } else {
                23 + (hash(self.tick) % 147) as u16
            };
        } else {
            self.edge = Some(e);
        }
    }
    fn roam(&mut self, w: &World, seek: Vec3, urgent: bool, player: Vec3) {
        // A short, bounded choice. Residents never follow the camera across
        // a strait or snap to a player-placed platform when their floor goes.
        let mut best = None;
        let mut score = if urgent { -0.035 } else { -1.25 };
        let noise = hash(self.tick);
        for (i, d) in CARDINAL.into_iter().enumerate() {
            let a = self.tile();
            for dy in [0, 1, -1] {
                let b = a + d + IVec3::Y * dy;
                if patch(b) != self.area() || !lane(w, a, b) {
                    continue;
                }
                let travel = (b - a).as_vec3();
                if (player - travel).with_y(0.).length_squared() < 0.86 {
                    continue;
                }
                let mut value = seek.dot(d.as_vec3()) - 0.16 * dy.abs() as f32;
                value += ((noise >> (i * 8)) & 255) as f32 * 0.0005;
                if value > score {
                    score = value;
                    best = Some(b);
                }
                break;
            }
        }
        if let Some(b) = best {
            self.edge = Some(Crossing {
                to: b.to_array(),
                tick: 0,
                haste: urgent,
            });
        } else {
            self.pause = 31 + (noise % 75) as u16;
        }
    }
}
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Truce {
    area: Patch,
    left: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wilds {
    shores: [Vec<Resident>; 3],
    quiet: [Vec<Truce>; 3],
    // A restore, a crossing and a recovery all get a fresh safety interval.
    #[serde(skip)]
    grace: u16,
    #[serde(skip)]
    scan: u8,
}
impl Wilds {
    pub fn arrival(&mut self) {
        self.grace = WAKE;
        self.scan = 0;
    }
    pub fn supports(&self, revision: u32) -> bool {
        match revision {
            0..=12 => self.empty(),
            13..=15 => self.shores.iter().flatten().all(|r| r.browse == 0),
            _ => true,
        }
    }
    pub fn valid(&self, seed: u32, visited: u8) -> bool {
        Realm::all().into_iter().all(|shore| {
            let index = shore as usize;
            let group = &self.shores[index];
            let marks = &self.quiet[index];
            if group.len() > LIVE
                || marks.len() > LIVE
                || (visited & (1 << index) == 0 && (!group.is_empty() || !marks.is_empty()))
            {
                return false;
            }
            let mut cells = std::collections::HashSet::new();
            if !group
                .iter()
                .all(|r| r.valid(seed, shore) && cells.insert(r.area()))
            {
                return false;
            }
            cells.clear();
            marks.iter().all(|m| {
                m.left > 0
                    && m.left <= SLEEP
                    && cells.insert(m.area)
                    && m.area
                        .iter()
                        .all(|&x| x.unsigned_abs() <= crate::meridian::LIMIT / WIDTH as u32 + 1)
                    && species(seed, shore, m.area).hostile()
                    && group.iter().all(|r| {
                        r.area() != m.area || r.charge == 0 && r.rest == 0 && r.edge.is_none()
                    })
            })
        })
    }
    pub fn empty(&self) -> bool {
        self.shores.iter().all(Vec::is_empty) && self.quiet.iter().all(Vec::is_empty)
    }
    pub fn locals(&self, shore: Realm) -> &[Resident] {
        &self.shores[shore as usize]
    }
    pub fn asleep(&self, shore: Realm, r: &Resident) -> f32 {
        self.quiet[shore as usize]
            .iter()
            .find(|m| m.area == r.area())
            .map_or(0., |m| {
                let tuck = smooth((SLEEP - m.left) as f32 / 56.);
                tuck * smooth(m.left as f32 / 144.)
            })
    }
    fn discover(&mut self, w: &World, player: &Player) {
        let group = &mut self.shores[w.realm as usize];
        let near = cell(player.p, player.carry, Vec3::ZERO);
        let [cx, cz] = patch(near);
        let initial = self.grace == WAKE;
        for i in 0..49_i32 {
            if group.len() >= LIVE {
                break;
            }
            let area = [cx + i % 7 - 3, cz + i / 7 - 3];
            if group.iter().any(|r| r.area() == area) {
                continue;
            }
            let n = mark(w.seed, w.realm, area);
            let animal = species(w.seed, w.realm, area);
            let [x, z] = area.map(|v| v * WIDTH);
            for j in 0..11_u32 {
                let roll = hash(n.wrapping_add(j));
                let px = x + 1 + (roll % 9) as i32;
                let pz = z + 1 + ((roll >> 8) % 9) as i32;
                let d = (near.x - px).pow(2) + (near.z - pz).pow(2);
                if d > (STEP_IN * STEP_IN) as i32
                    || d < if initial { 9 } else { 14 * 14 }
                    || !on_chart(px, pz)
                {
                    continue;
                }
                let Some(floor) = w.floor(px, pz, player.p.y) else {
                    continue;
                };
                let at = IVec3::new(px, floor + 1, pz);
                if !footing(w, at) {
                    continue;
                }
                group.push(Resident::start(at, animal, n));
                break;
            }
        }
    }
}
// The same eye ray and mid-body ray must both be clear before a warning
// can become damage. An open lift is transparent only through its opening.
fn sight(w: &World, p: &Player, r: &Resident) -> bool {
    let at = r.at(p.p) - p.carry + Vec3::Y * r.animal.core();
    let chest = Vec3::Y * (0.95 - p.crouch * 0.17);
    let eye = p.eye() - p.p;
    [chest, eye].into_iter().all(|offset| {
        let d = at - offset;
        w.ray_split(p.p + offset, p.carry, d, d.length()).is_none()
    })
}
fn safe(g: &Game) -> bool {
    let p = g.player.p;
    let near = |at: Vec3, d: f32| (at - p).with_y(0.).length_squared() < d * d;
    g.creative
        || g.during_title
        || g.portal.is_some()
        || g.passage > 0.
        || g.log.aboard
        || g.player.health <= 0.
        || g.arrivals > 0.
        || g.played < FIRST_WATCH
        || near(HOME, REFUGE)
        || near(g.world.gate().as_vec3(), 9.)
        || g.berth
            .is_some_and(|b| b.shore == g.world.realm && near(b.feet().as_vec3() + ORIGIN, 8.))
}
#[derive(Clone, Copy)]
enum Event {
    Warn,
    Hit(f32),
    Miss,
}

impl Resident {
    // Re-evaluate the *same* locked arc at the moment of a mouse press.
    // Movement / a door edit may have landed since the previous fixed tick.
    fn tracks(&self, player: Vec3) -> bool {
        let arc = match self.animal {
            Sawtooth => 0.25,
            DeepIris => 0.70,
            Sunwheel => 0.54,
            _ => return false,
        };
        let dst = player.length_squared();
        let forward = vec3(self.yaw.sin(), 0., -self.yaw.cos());
        dst <= (self.animal.reach() + 0.26).powi(2)
            && player.y.abs() < 2.3
            && (dst <= 0.04 || forward.dot(player.with_y(0.).normalize_or_zero()) >= arc)
    }
    fn advance(&mut self, g: &Game, guarded: bool) -> Option<Event> {
        self.tick = self.tick.wrapping_add(1);
        let player = g.player.carry - self.at(g.player.p);
        let dst = player.length_squared();
        if self.edge.is_some() {
            self.step_edge();
            return None;
        }
        self.feed(self.pause > 3 && dst > 3.0 * 3.0);
        let planar = player.with_y(0.).normalize_or_zero();
        let hostile = self.animal.hostile();
        let watch = hostile
            && !guarded
            && dst < 8. * 8.
            && player.y.abs() < 2.3
            && (self.charge > 0 || g.player.crouch < 0.7 || dst < 1.55)
            && sight(&g.world, &g.player, self);
        if self.charge > 0 {
            // The arc locks when the warning starts. Running sideways,
            // retreating, or closing a door all defeat it.
            if !watch || !self.tracks(player) {
                self.charge = 0;
                self.rest = self.animal.recovery() / 2;
                return Some(Event::Miss);
            }
            if self.charge >= self.animal.telegraph() {
                self.charge = 0;
                self.rest = self.animal.recovery();
                return Some(Event::Hit(if self.animal == DeepIris { 3. } else { 2. }));
            }
            self.charge += 1;
            return None;
        }
        self.pause = self.pause.saturating_sub(1);
        if self.rest > 0 {
            self.rest -= 1;
            return None;
        }
        if watch && dst < self.animal.reach().powi(2) {
            self.turn(player);
            if dst < 0.04 || vec3(self.yaw.sin(), 0., -self.yaw.cos()).dot(planar) > 0.97 {
                self.charge = 1;
                self.pause = 0;
                return Some(Event::Warn);
            }
            return None;
        }
        let lure = !hostile
            && matches!(self.animal, Flagbuck | Thistle)
            && g.pack.active().kind == Berry
            && dst < 6.5 * 6.5;
        let flee = !hostile && !lure && dst < 2.45 * 2.45 && g.player.crouch < 0.55;
        if lure && dst < 2.1 * 2.1 {
            self.turn(player);
            return None;
        }
        if self.pause > 0 && !watch && !flee {
            return None;
        }
        self.pause = 0;
        let target = if watch || lure {
            planar
        } else if flee {
            -planar
        } else {
            let a = (hash(self.tick) % 628) as f32 * 0.01;
            vec3(a.sin(), 0., -a.cos())
        };
        self.roam(&g.world, target, watch || flee, player);
        None
    }
}
impl Game {
    pub fn wild_step(&mut self) {
        if self.pane != Pane::Play || self.during_title || self.portal.is_some() {
            return;
        }
        let mut ledger = std::mem::take(&mut self.wilds);
        let shore = self.world.realm as usize;
        if ledger.scan == 0 {
            ledger.discover(&self.world, &self.player);
            ledger.scan = 59;
        } else {
            ledger.scan -= 1;
        }
        let guarded = ledger.grace > 0 || safe(self);
        ledger.grace = ledger.grace.saturating_sub(1);
        let marks = &mut ledger.quiet[shore];
        for m in marks.iter_mut() {
            m.left -= 1;
        }
        marks.retain(|m| m.left > 0);
        let mut hit = 0_f32;
        let mut warn = false;
        ledger.shores[shore].retain_mut(|r| {
            if r.at(self.player.p).length_squared() > STEP_OUT * STEP_OUT
                || !r.grounded(&self.world)
            {
                return false;
            }
            if r.animal.hostile() && marks.iter().any(|m| m.area == r.area()) {
                r.tick = r.tick.wrapping_add(1);
                return true;
            }
            match r.advance(self, guarded) {
                Some(Event::Warn) => warn = true,
                Some(Event::Hit(n)) => hit = hit.max(n),
                Some(Event::Miss) | None => {}
            }
            true
        });
        self.wilds = ledger;
        if warn {
            self.cues.push(Cue::Buoy(2));
        }
        if hit > 0. {
            self.damage(hit);
        }
    }
    /// Only a live, charging body can supersede the block under the reticle.
    /// Rendering and the RMB press share this exact hit test.
    pub fn wild_target(&self) -> Option<usize> {
        if self.pane != Pane::Play
            || self.keys.shift()
            || self.spindle.held()
            || safe(self)
            || self.wilds.grace > 0
        {
            return None;
        }
        let shore = self.world.realm as usize;
        let eye = self.player.eye();
        let aim = self.player.look();
        self.wilds.shores[shore]
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                if r.charge == 0
                    || !r.tracks(self.player.carry - r.at(self.player.p))
                    || !r.grounded(&self.world)
                {
                    return None;
                }
                let delta = r.at(eye) - self.player.carry + Vec3::Y * r.animal.core();
                let t = aim.dot(delta);
                let radial = delta.length_squared() - t * t;
                if t <= 0.
                    || t > DEFLECT
                    || radial > 0.34 * 0.34
                    || self
                        .world
                        .ray_split(eye, self.player.carry, aim, t)
                        .is_some()
                    || !sight(&self.world, &self.player, r)
                {
                    return None;
                }
                Some((i, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    /// A block behind a resting face shouldn't label that face. This is
    /// *visual* occlusion only: it never changes focus, collision, placement,
    /// or mining. An intentional block gesture immediately restores the
    /// outline. Only a genuinely focused warning can take over a right click.
    pub fn wild_masks_block(&self) -> bool {
        if self.wild_target().is_some() {
            return true;
        }
        let Some(hit) = self.focus else {
            return false;
        };
        if self.pane != Pane::Play
            || self.during_title
            || self.keys.shift()
            || self.keys.left
            || self.keys.right
            || self.spindle.held()
        {
            return false;
        }
        let realm = self.world.realm;
        let eye = self.player.eye();
        let aim = self.player.look();
        self.wilds.locals(realm).iter().any(|r| {
            let at = r.at(eye) - self.player.carry;
            if at.length_squared() > (hit.dist + 1.5).powi(2) {
                return false;
            }
            let (radius, dip) = match r.animal {
                Hermit | Thistle | Axolotl => (0.25, 0.),
                Spoonbill | Flagbuck => (0.31, 0.),
                Sawtooth => (0.34, 0.10),
                DeepIris => (0.34, 0.36),
                Sunwheel => (0.34, 0.54),
            };
            let y = r.animal.core() - dip * self.wilds.asleep(realm, r);
            let d = at + Vec3::Y * y;
            let t = d.dot(aim);
            t > 0. && t < hit.dist && d.length_squared() - t * t < radius * radius
        })
    }
    /// Consumes the *press*, not the held state. A miss belongs to the normal
    /// block/item route. No gear, drops, free inventory changes or auto-repeat.
    pub fn repel_wild(&mut self) -> bool {
        let shore = self.world.realm as usize;
        let Some(i) = self.wild_target() else {
            return false;
        };
        let r = &mut self.wilds.shores[shore][i];
        let at = r.at(Vec3::ZERO) + Vec3::Y * r.animal.core();
        r.charge = 0;
        r.rest = 0;
        r.pause = 100;
        let marks = &mut self.wilds.quiet[shore];
        if marks.len() == LIVE {
            marks.remove(0);
        }
        marks.push(Truce {
            area: r.area(),
            left: SLEEP,
        });
        self.burst(at, 0x88f9c4, 15);
        self.cues.push(Cue::Chime);
        self.swing = 1.;
        self.pending_save = true;
        true
    }
}
