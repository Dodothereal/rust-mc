//! A sparse, edit-driven process for loose shell sand and moving water.
//!
//! The ocean is terrain, not a few million scheduled blocks. Only an edit
//! can seed the frontier. Distance is a *property of a flowing cell*, never
//! inferred from adjacency: two streams meeting cannot create a new spring.
//! Every shore owns a separate frontier and every visual fall owns exactly
//! one sand block, either in transit or placed in the terrain, never both.
use super::{BASE, Chunk, TOP, World, key_at};
use crate::{
    catalogue::Kind::{self, *},
    sim::{Cue, Game},
};
use glam::{IVec3, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Cell = [i32; 3];
const UP: IVec3 = IVec3::Y;
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];
const BEAT: u8 = 12; // 10 Hz from the fixed 120 Hz clock, not one cell per display frame.
pub(crate) const DROP: u8 = 8;
const RUN: u8 = 7;
const FLOW_BATCH: usize = 512;
const BODY_BATCH: usize = 192;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Currents([Shore; 3]);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shore {
    phase: u8,
    /// Coordinates here own a Sand voxel moving to that destination. It
    /// leaves the water below it intact until the instant it comes to rest.
    #[serde(deserialize_with = "distinct")]
    sand: BTreeSet<Cell>,
    /// Interruption by an occupied cell pauses motion at the neighbourhood
    /// boundary. No alternating jump from drawing a paused fall repeatedly.
    #[serde(deserialize_with = "distinct")]
    still: BTreeSet<Cell>,
    loose: BTreeSet<Cell>,
    #[serde(with = "pairs")]
    flow: BTreeMap<Cell, u8>,
    wake: BTreeSet<Cell>,
}
fn distinct<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeSet<Cell>, D::Error> {
    let v = Vec::<Cell>::deserialize(d)?;
    let len = v.len();
    let set = BTreeSet::from_iter(v);
    if set.len() != len {
        return Err(serde::de::Error::custom("Repeated sand body"));
    }
    Ok(set)
}
mod pairs {
    use super::*;
    use serde::{Deserializer, Serializer};
    pub fn serialize<S: Serializer>(t: &BTreeMap<Cell, u8>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(t.iter())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Cell, u8>, D::Error> {
        let entries = Vec::<(Cell, u8)>::deserialize(d)?;
        let mut t = BTreeMap::new();
        for (p, n) in entries {
            if t.insert(p, n).is_some() {
                return Err(serde::de::Error::custom("Duplicate current"));
            }
        }
        Ok(t)
    }
}
fn legal(p: IVec3) -> bool {
    p.y > BASE && p.y < TOP && crate::meridian::on_chart(p.x, p.z)
}
impl Shore {
    fn quiet(&self) -> bool {
        self.sand.is_empty() && self.loose.is_empty() && self.wake.is_empty()
    }
    fn empty(&self) -> bool {
        self.quiet() && self.flow.is_empty() && self.still.is_empty() && self.phase == 0
    }
    fn entered(&self, p: IVec3) -> bool {
        self.sand.contains(&p.to_array())
    }
    fn feed(&mut self, p: IVec3) {
        if legal(p) {
            self.wake.insert(p.to_array());
        }
    }
    fn splash(&mut self, p: IVec3) {
        self.feed(p);
        self.feed(p - UP);
        for step in SIDES {
            self.feed(p + step);
        }
    }
}

impl Currents {
    pub fn empty(&self) -> bool {
        self.0.iter().all(Shore::empty)
    }
    pub fn valid(&self, revision: u32, visited: u8, edits: &[Vec<(Cell, Kind)>; 3]) -> bool {
        if revision < 15 {
            return self.empty();
        }
        for (i, s) in self.0.iter().enumerate() {
            if s.empty() {
                continue;
            }
            if visited & (1 << i) == 0
                || s.phase >= BEAT
                || !s.still.is_subset(&s.sand)
                || s.sand
                    .iter()
                    .chain(&s.wake)
                    .chain(&s.loose)
                    .chain(s.flow.keys())
                    .any(|&p| !legal(IVec3::from_array(p)))
            {
                return false;
            }
            let tiles: BTreeMap<_, _> = edits[i].iter().copied().collect();
            if s.flow
                .iter()
                .any(|(p, n)| !(1..=DROP).contains(n) || tiles.get(p) != Some(&Tide))
                || s.sand
                    .iter()
                    .any(|p| !matches!(tiles.get(p), Some(Air | Tide)))
            {
                return false;
            }
        }
        true
    }
}
pub(crate) fn height(n: u8) -> f32 {
    if n == DROP {
        1.
    } else {
        0.875 - f32::from(n) * 0.1
    }
}
impl World {
    fn bank(&self) -> &Shore {
        &self.swash.0[self.realm as usize]
    }
    fn bank_mut(&mut self) -> &mut Shore {
        &mut self.swash.0[self.realm as usize]
    }
    /// A flight may cross unedited air or ocean between edits. Keep the
    /// actual substrate, even if generated, as the paid body's receipt.
    /// Then a reader can reject a blocked flight without regenerating
    /// potentially remote islands from an unverified chart.
    fn own_fall(&mut self, q: IVec3) {
        let below = self.get(q);
        debug_assert!(matches!(below, Air | Tide));
        self.changes[self.realm as usize]
            .entry(q.to_array())
            .or_insert(below);
        self.bank_mut().sand.insert(q.to_array());
    }
    pub(crate) fn reserve_sand(&self, p: IVec3) -> bool {
        self.bank().entered(p)
    }
    pub(crate) fn depth(&self, p: IVec3) -> u8 {
        self.bank().flow.get(&p.to_array()).copied().unwrap_or(0)
    }
    pub(crate) fn wet_sample(&self, at: Vec3, carry: Vec3, delta: Vec3) -> bool {
        let p = crate::meridian::cell(at, carry, delta);
        if self.get(p) != Tide {
            return false;
        }
        let level = self.depth(p);
        // Keep the seafaring datum in old coves. Only shallow moving water
        // changes its swim threshold; a thin reach cannot submerge a head.
        level == 0
            || self.get(p + UP) == Tide
            || (at.y - p.y as f32) + carry.y + delta.y < height(level)
    }
    pub(crate) fn moving_sand(&self) -> impl Iterator<Item = (IVec3, f32)> + '_ {
        let s = self.bank();
        s.sand.iter().filter_map(move |p| {
            let at = IVec3::from_array(*p);
            if !self.chunks.contains_key(&key_at(at)) {
                return None;
            }
            let lift = if s.still.contains(p) {
                0.
            } else {
                1. - s.phase as f32 / BEAT as f32
            };
            Some((at, lift))
        })
    }
    pub(crate) fn adopt_currents(&mut self, water: Currents) {
        self.swash = water;
        // On creation and cross, no mesh exists yet for a loaded chunk.
        // Subsequent arrivals are covered by restore_current below.
        for (&q, &n) in &self.swash.0[self.realm as usize].flow {
            let [x, y, z] = q;
            if let Some(chunk) = self.chunks.get_mut(&key_at(IVec3::from_array(q))) {
                std::sync::Arc::make_mut(chunk)
                    .runoff
                    .insert(Chunk::index(x, y, z), n);
            }
        }
    }
    pub(super) fn restore_current(&self, c: &mut Chunk, p: IVec3) {
        let n = self.depth(p);
        if n > 0 {
            c.runoff.insert(Chunk::index(p.x, p.y, p.z), n);
        }
    }
    /// Called only on an accepted write. This schedules checks, never
    /// changes neighbours mid-transaction (particularly paid joinery).
    pub(super) fn disturb(&mut self, p: IVec3, old: Kind, k: Kind, level: u8) {
        let above = self.get(p + UP);
        let wet = k == Tide || old == Tide;
        let vacant = k == Air || k == Tide;
        let coast = k == Air
            && (above == Tide
                || SIDES.iter().any(|&d| {
                    let q = p + d;
                    self.get(q) == Tide || !self.chunks.contains_key(&key_at(q))
                }));
        let slip =
            k == Sand && (matches!(self.get(p - UP), Air | Tide) || self.get(p - UP).sprig());
        let s = self.bank_mut();
        if wet {
            if level == 0 {
                s.flow.remove(&p.to_array());
            } else {
                s.flow.insert(p.to_array(), level);
            }
            s.splash(p);
        } else if coast {
            s.feed(p);
        }
        if above == Tide && old != k {
            // A waterfall becomes a fan when its foot gains a floor, and
            // retracts sideways when its floor is excavated.
            s.splash(p + UP);
        }
        if slip {
            s.loose.insert(p.to_array());
        }
        if vacant && above == Sand {
            s.loose.insert((p + UP).to_array());
        }
    }
    fn level_for(&self, p: IVec3) -> u8 {
        if self.get(p + UP) == Tide {
            return DROP;
        }
        let mut result = u8::MAX;
        for side in SIDES {
            let q = p + side;
            if self.get(q) != Tide {
                continue;
            }
            let donor = self.depth(q);
            if donor == 0 {
                return 1;
            }
            if matches!(self.get(q - UP), Air | Tide) {
                continue;
            }
            let next = if donor == DROP { 1 } else { donor + 1 };
            result = result.min(next);
        }
        if result <= RUN { result } else { 0 }
    }
    fn advance_water(&mut self, post: Option<crate::leaf::Post>) {
        if self.bank().wake.is_empty() {
            return;
        }
        // Read a common old frontier before committing. Otherwise positive
        // coordinates would outrun negative ones on a sorted journal.
        let mut batch = Vec::new();
        for &cell in &self.bank().wake {
            let p = IVec3::from_array(cell);
            if !self.chunks.contains_key(&key_at(p))
                || SIDES
                    .iter()
                    .any(|&d| !self.chunks.contains_key(&key_at(p + d)))
            {
                continue;
            }
            let k = self.get(p);
            let old = self.depth(p);
            let next = if k == Air || k == Tide && old != 0 {
                self.level_for(p)
            } else {
                old
            };
            // The courier owns both supports, the stepping arc and a
            // short swept landing. Keep a wet proposal on the frontier
            // rather than consuming it or turning this pad into a dam.
            // Re-evaluate the *current* donors on the first free beat.
            if k == Air && next > 0 && post.is_some_and(|s| s.reserves(p)) {
                continue;
            }
            batch.push((p, old, next));
            if batch.len() == FLOW_BATCH {
                break;
            }
        }
        for &(p, _, _) in &batch {
            self.bank_mut().wake.remove(&p.to_array());
        }
        for (p, old, next) in batch {
            if old == next {
                continue;
            }
            let k = if next == 0 { Air } else { Tide };
            if !self.replace(p, k, next) && self.reserve_sand(p) {
                self.bank_mut().feed(p);
            }
        }
    }
}

impl Game {
    fn fall_blocked(&self, p: IVec3) -> bool {
        self.player.touches(p) || self.post_reserves(p)
    }
    fn fallable(&self, p: IVec3) -> bool {
        legal(p)
            && (matches!(self.world.get(p), Air | Tide) || self.world.get(p).sprig())
            && !crate::soundings::fixed(self.world.edition, self.world.realm, p)
    }
    fn sweep_growth(&mut self, p: IVec3) {
        let old = self.world.get(p);
        if old.sprig() && self.world.edit(p, Air) {
            self.dislodge(p, old);
        }
    }
    fn fall_one(&mut self, p: IVec3) {
        let at = p.to_array();
        let q = p - UP;
        if !self.world.chunks.contains_key(&key_at(p))
            || self.fall_blocked(p)
            || self.world.reserve_sand(q)
            || self.fall_blocked(q)
        {
            self.world.bank_mut().still.insert(at);
            return;
        }
        if self.fallable(q) {
            self.sweep_growth(q);
            let s = self.world.bank_mut();
            s.sand.remove(&at);
            s.still.remove(&at);
            self.world.own_fall(q);
            return;
        }
        // Only this branch returns the object's stock to the voxel journal.
        // Remove the claim while committing; restore it on failure.
        self.world.bank_mut().sand.remove(&at);
        if matches!(self.world.get(p), Air | Tide) && self.world.edit(p, Sand) {
            self.world.bank_mut().still.remove(&at);
            if p.as_vec3().distance_squared(self.player.p) < 18. * 18. {
                self.cues.push(Cue::Build);
                self.burst(p.as_vec3() + Vec3::new(0.5, 0.84, 0.5), Sand.color(), 5);
            }
        } else {
            self.world.bank_mut().sand.insert(at);
            self.world.bank_mut().still.insert(at);
        }
    }
    fn collapse(&mut self, mut p: IVec3, budget: &mut usize) {
        while self.world.get(p) == Sand {
            let q = p - UP;
            if !self.fallable(q) {
                break;
            }
            // A paid body leaving p can remove the courier's floor even
            // when q is free. Defer the whole column without claiming q.
            if *budget == 0
                || self.post_reserves(p)
                || self.world.reserve_sand(q)
                || self.fall_blocked(q)
            {
                self.world.bank_mut().loose.insert(p.to_array());
                break;
            }
            if !self.world.edit(p, Air) {
                break;
            }
            self.sweep_growth(q);
            self.world.own_fall(q);
            let next = p + UP;
            self.world.bank_mut().loose.remove(&next.to_array());
            self.sweep_growth(next);
            p = next;
            *budget -= 1;
        }
    }
    pub(crate) fn sediment_step(&mut self) {
        if self.world.bank().quiet() {
            return;
        }
        let bank = self.world.bank_mut();
        bank.phase += 1;
        if bank.phase < BEAT {
            return;
        }
        bank.phase = 0;
        // BTree order visits the bottom of each column first. The cell just
        // released by one member can receive its immediate neighbour in this
        // same beat without either duplicating or teleporting a whole stack.
        let active: Vec<_> = bank.sand.iter().copied().collect();
        for cell in active {
            self.fall_one(IVec3::from_array(cell));
        }
        let mut budget = BODY_BATCH;
        let mut batch = Vec::new();
        for &cell in &self.world.bank().loose {
            let p = IVec3::from_array(cell);
            if self.world.chunks.contains_key(&key_at(p)) {
                batch.push(p);
            }
            if batch.len() == BODY_BATCH {
                break;
            }
        }
        for p in batch {
            if self.world.bank_mut().loose.remove(&p.to_array()) {
                self.collapse(p, &mut budget);
            }
        }
        let post = self.post.filter(|s| s.shore == self.world.realm);
        self.world.advance_water(post);
    }
}

#[path = "flume.rs"]
pub(crate) mod trial;

#[cfg(test)]
#[path = "swash_tests.rs"]
mod tests;
