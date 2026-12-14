//! Streaming is optimistic only for rendering. Player motion cannot enter an
//! ungenerated chunk. A late chunk always merges the latest journal, never a
//! stale snapshot of player edits.
use crate::{
    catalogue::Kind::{self, *},
    terrain::*,
};
use glam::{IVec2, IVec3, Vec3};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Lamps start at 15 and attenuate by two per voxel. A surface vertex also
/// samples one cell past its own patch for a symmetric four-point blend.
pub const LIGHT_HALO: i32 = 8;
// At startup we stage a thin strip of *data* ahead of the visible mesh
// queue. This gives lighting and exposed faces a stable set of neighbours
// before baking, instead of repeatedly rebuilding a patch on every arrival.
// One straight radius-ten seam usually requests 21 fresh cells. Let the
// three workers finish that band without an intervening render; selection,
// eviction, the interactive core and urgent edits remain unchanged.
const DATA_IN_FLIGHT: usize = 32;
const ARRIVALS: usize = 32;
const STAGED: usize = 160;
pub type Journal = BTreeMap<[i32; 3], Kind>;
#[path = "swash.rs"]
pub(crate) mod swash;
pub struct World {
    pub seed: u32,
    pub realm: Realm,
    pub radius: i32,
    pub edition: Edition,
    pub chunks: HashMap<Key, std::sync::Arc<Chunk>>,
    pub changes: [Journal; 3],
    pub(crate) swash: swash::Currents,
    // Sparse device index for the current shore. Avoid walking every mined cell each beat.
    pub devices: Journal,
    pub dirty: HashSet<Key>,
    loading: HashSet<Key>,
    tx: Sender<Chunk>,
    rx: std::sync::Mutex<Receiver<Chunk>>,
    pub center: Key,
    pub epoch: u32,
    pub stamp: u64,
    pub removed: Vec<Key>,
    urgent: HashSet<Key>,
    pending: Vec<Key>,
}
pub fn ring(center: Key, radius: i32) -> Vec<Key> {
    let mut keys = vec![];
    for z in -radius..=radius {
        for x in -radius..=radius {
            let v = IVec2::new(x, z);
            if v.length_squared() <= radius * radius + radius {
                keys.push(center + v)
            }
        }
    }
    keys.sort_by_key(|k| (k.distance_squared(center), k.y, k.x));
    keys
}
impl World {
    pub fn new(seed: u32, realm: Realm, center: Key, radius: i32, changes: [Journal; 3]) -> Self {
        Self::charted(seed, realm, center, radius, changes, Edition::Channel)
    }
    pub fn legacy(&self) -> bool {
        self.edition == Edition::Early
    }
    pub fn gate(&self) -> IVec3 {
        if self.legacy() {
            GATE
        } else {
            self.realm.bell()
        }
    }
    pub fn charted(
        seed: u32,
        realm: Realm,
        center: Key,
        radius: i32,
        changes: [Journal; 3],
        edition: Edition,
    ) -> Self {
        let mut world = Self::vacant(seed, realm, center, radius, changes, edition);
        world.fill(radius.min(5));
        world.requeue();
        world
    }
    fn vacant(
        seed: u32,
        realm: Realm,
        center: Key,
        radius: i32,
        changes: [Journal; 3],
        edition: Edition,
    ) -> Self {
        let (tx, rx) = channel();
        Self {
            seed,
            realm,
            radius,
            edition,
            chunks: HashMap::new(),
            devices: changes[realm as usize]
                .iter()
                .filter_map(|(&p, &k)| k.device().then_some((p, k)))
                .collect(),
            changes,
            swash: Default::default(),
            dirty: HashSet::new(),
            loading: HashSet::new(),
            tx,
            rx: std::sync::Mutex::new(rx),
            center,
            epoch: 0,
            stamp: 1,
            removed: vec![],
            urgent: HashSet::new(),
            pending: vec![],
        }
    }

    /// Borrow the already-validated landscape for the new-voyage transaction.
    /// No loading queues, changes, animals, or player state cross over. After
    /// the durable claim succeeds, the original world replaces this shadow.
    pub(crate) fn opening_shadow(&self, seed: u32, edition: Edition) -> Option<Self> {
        if self.seed != seed
            || self.edition != edition
            || self.realm != Realm::Sound
            || self.center != IVec2::ZERO
            || self.stamp != 1
            || self.changes.iter().any(|j| !j.is_empty())
            || !self.swash.empty()
            || !self.devices.is_empty()
            || !self.urgent.is_empty()
        {
            return None;
        }
        let mut draft = Self::vacant(
            seed,
            self.realm,
            self.center,
            self.radius,
            Default::default(),
            edition,
        );
        // Chunk contents are immutable Arc snapshots. Player actions always
        // copy on write, including while a worker is preparing a patch.
        draft.chunks.clone_from(&self.chunks);
        Some(draft)
    }
    pub fn cross(&mut self, realm: Realm, at: Key) {
        let e = self.epoch.wrapping_add(1);
        let s = self.stamp + 1;
        let swash = std::mem::take(&mut self.swash);
        *self = Self::charted(
            self.seed,
            realm,
            at,
            self.radius,
            std::mem::take(&mut self.changes),
            self.edition,
        );
        self.epoch = e;
        self.stamp = s;
        self.adopt_currents(swash);
    }
    pub fn fill(&mut self, radius: i32) {
        let keys = ring(self.center, radius);
        let chunks: Vec<Chunk> = keys
            .into_par_iter()
            .filter(|k| !self.chunks.contains_key(k))
            .map(|k| {
                if self.edition == Edition::Channel {
                    Chunk::generate(k, self.realm, self.seed)
                } else {
                    Chunk::for_chart(k, self.realm, self.seed, self.edition)
                }
            })
            .collect();
        for c in chunks {
            self.arrive(c);
        }
    }
    fn arrive(&mut self, mut chunk: Chunk) {
        let k = chunk.key;
        self.loading.remove(&k);
        if self.chunks.contains_key(&k)
            || k.as_i64vec2().distance_squared(self.center.as_i64vec2())
                > i64::from((self.radius + 2).pow(2))
        {
            return;
        }
        #[cfg(test)]
        crate::render::delivery::tag(k, "accepted");
        let mut modified = false;
        let lo = [k.x * SIDE, i32::MIN, i32::MIN];
        let hi = [(k.x + 1) * SIDE, i32::MIN, i32::MIN];
        for (&[x, y, z], &cell) in self.changes[self.realm as usize].range(lo..hi) {
            if key(x, z) == k {
                chunk.set(x, y, z, cell);
                if cell == Tide {
                    self.restore_current(&mut chunk, IVec3::new(x, y, z));
                }
                modified = true
            }
        }
        if modified {
            chunk.rebuild_roof();
        }
        self.chunks.insert(k, std::sync::Arc::new(chunk));
        self.dirty.insert(k);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let adj = k + IVec2::new(dx, dz);
                if self.chunks.contains_key(&adj) {
                    self.dirty.insert(adj);
                }
            }
        }
    }
    fn requeue(&mut self) {
        self.pending = ring(self.center, self.radius)
            .into_iter()
            .rev()
            .filter(|k| !self.chunks.contains_key(k) && !self.loading.contains(k))
            .collect();
    }
    pub fn set_radius(&mut self, r: i32) {
        self.radius = r.clamp(5, 24);
        self.cull();
        self.requeue();
    }
    fn cull(&mut self) {
        let max = (self.radius + 2).pow(2);
        self.chunks.retain(|&k, _| {
            if k.as_i64vec2().distance_squared(self.center.as_i64vec2()) > i64::from(max) {
                self.dirty.remove(&k);
                self.urgent.remove(&k);
                self.removed.push(k);
                false
            } else {
                true
            }
        });
    }
    #[cfg(test)]
    pub(crate) fn delivery_backlog(&self) -> (usize, usize) {
        (self.pending.len(), self.loading.len())
    }
    pub fn stream(&mut self, p: Vec3) {
        let center = key_at(p.floor().as_ivec3());
        if center != self.center {
            self.center = center;
            self.cull();
            self.requeue();
        }
        for _ in 0..ARRIVALS {
            if let Ok(chunk) = self.rx.get_mut().expect("chunk inbox").try_recv() {
                self.arrive(chunk)
            } else {
                break;
            }
        }
        while self.loading.len() < DATA_IN_FLIGHT && self.dirty.len() < STAGED {
            let Some(k) = self.pending.pop() else { break };
            if self.chunks.contains_key(&k) || !self.loading.insert(k) {
                continue;
            }
            let (send, realm, seed, edition) =
                (self.tx.clone(), self.realm, self.seed, self.edition);
            #[cfg(test)]
            crate::render::delivery::tag(k, "requested");
            rayon::spawn(move || {
                let _ = send.send(Chunk::for_chart(k, realm, seed, edition));
            });
        }
    }
    /// Budget the very first 37 meshes, not the physical terrain. Keep a
    /// complete walking disc and favour the first camera's line of sight
    /// and the sun-facing canopy that casts shadows into it. A nearby edit
    /// always wins. The normal queue resumes its radial order next frame.
    pub(crate) fn take_opening(&mut self, focus: glam::Vec2) -> Vec<Key> {
        if focus == glam::Vec2::ZERO || !focus.is_finite() {
            return self.take_dirty(37);
        }
        let mut order = self.dirty.iter().copied().collect::<Vec<_>>();
        order.sort_by_cached_key(|k| {
            let d = *k - self.center;
            let r = d.length_squared();
            // The first complete ring and the candidate pool are small.
            // Avoid an unsupported frontier even in a diagonal direction.
            let band = if r <= 5 {
                0
            } else if r <= 20 && self.settled(*k) {
                1
            } else {
                2
            };
            (
                !self.urgent.contains(k),
                band,
                ((d.as_vec2() - focus).length_squared() * 256.).round() as i32,
                k.y,
                k.x,
            )
        });
        self.commit_draw(order, 37)
    }
    #[cfg(test)]
    pub(crate) fn take_stable(&mut self, limit: usize) -> Vec<Key> {
        self.take_front(limit, |_| false)
    }
    pub(crate) fn take_front(
        &mut self,
        limit: usize,
        covered: impl Fn(Key) -> bool + Copy,
    ) -> Vec<Key> {
        let active = !self.pending.is_empty() || !self.loading.is_empty();
        self.take_in_order(limit, active, covered)
    }
    fn settled(&self, k: Key) -> bool {
        let d = k - self.center;
        if d.abs().max_element() <= 1 {
            return true;
        }
        let limit = self.radius * (self.radius + 1);
        for z in -1..=1 {
            for x in -1..=1 {
                let v = IVec2::new(x, z);
                if (d + v).length_squared() <= limit && !self.chunks.contains_key(&(k + v)) {
                    return false;
                }
            }
        }
        true
    }
    pub fn take_dirty(&mut self, limit: usize) -> Vec<Key> {
        self.take_in_order(limit, false, |_| false)
    }
    fn take_in_order(
        &mut self,
        limit: usize,
        stable: bool,
        covered: impl Fn(Key) -> bool + Copy,
    ) -> Vec<Key> {
        if self.dirty.is_empty() || (limit == 0 && self.urgent.is_empty()) {
            return vec![];
        }
        let mut order = self
            .dirty
            .iter()
            .copied()
            .filter(|k| !stable || self.urgent.contains(k) || self.settled(*k))
            .collect::<Vec<_>>();
        // A very fast turn or a large-radius resize can make *every*
        // waiting patch a frontier. Never deadlock generation against baking.
        if stable && order.is_empty() && self.dirty.len() >= STAGED {
            return self.take_in_order(limit, false, covered);
        }
        // A newly exposed patch has no usable detailed version yet. Put it
        // ahead of a far neighbour's second bake, but never ahead of local
        // shadow repairs or interaction. Capture occupancy once per key.
        order.sort_by_cached_key(|k| {
            let d2 = k.as_i64vec2().distance_squared(self.center.as_i64vec2());
            (
                !self.urgent.contains(k),
                d2 >= 30 && covered(*k),
                d2,
                k.y,
                k.x,
            )
        });
        self.commit_draw(order, limit)
    }
    fn commit_draw(&mut self, mut order: Vec<Key>, limit: usize) -> Vec<Key> {
        order.truncate(limit.max(self.urgent.len()));
        for k in &order {
            self.dirty.remove(k);
            self.urgent.remove(k);
        }
        order
    }
    #[inline]
    pub fn get(&self, p: IVec3) -> Kind {
        if p.y < BASE && self.realm == Realm::Orchard {
            return Air;
        }
        self.chunks
            .get(&key_at(p))
            .map_or(Bed, |c| c.at(p.x, p.y, p.z))
    }
    pub fn can_edit(&self, p: IVec3, k: Kind) -> bool {
        if p.y <= BASE
            || p.y >= TOP
            || !crate::meridian::on_chart(p.x, p.z)
            || self.reserve_sand(p)
            || crate::soundings::fixed(self.edition, self.realm, p)
            || k == Bed
            || k == Beacon
            || !k.placeable() && k != Air && k != Tide
        {
            return false;
        }
        let ck = key_at(p);
        let Some(c) = self.chunks.get(&ck) else {
            return false;
        };
        let old = c.at(p.x, p.y, p.z);
        old != Bed && old != Beacon && old != k
    }
    /// Simulate the full run before applying any cell. The tests in can_edit
    /// only read the addressed cell and fixed chart data. This exclusive
    /// borrow, distinct keys and no callbacks make a failed prefix impossible.
    pub fn lay_line(&mut self, line: &[IVec3], before: Kind, after: Kind) -> bool {
        if line.is_empty()
            || line.iter().enumerate().any(|(i, &p)| {
                line[..i].contains(&p) || self.get(p) != before || !self.can_edit(p, after)
            })
        {
            return false;
        }
        for &p in line {
            assert!(self.edit(p, after));
        }
        true
    }
    pub fn edit(&mut self, p: IVec3, k: Kind) -> bool {
        self.replace(p, k, 0)
    }
    fn replace(&mut self, p: IVec3, k: Kind, level: u8) -> bool {
        // A depth-only write must fork the chunk as well: otherwise an old
        // asynchronous mesh could legally arrive over a newer surface.
        let retune = level > 0
            && self.depth(p) > 0
            && self.get(p) == Tide
            && self.depth(p) != level
            && !self.reserve_sand(p);
        if !retune && !self.can_edit(p, k) {
            return false;
        }
        let ck = key_at(p);
        let c = self.chunks.get_mut(&ck).expect("checked chunk");
        let old = c.at(p.x, p.y, p.z);
        let c = std::sync::Arc::make_mut(c);
        c.set(p.x, p.y, p.z, k);
        if old == Tide || k == Tide {
            let at = Chunk::index(p.x, p.y, p.z);
            if level == 0 {
                c.runoff.remove(&at);
            } else {
                c.runoff.insert(at, level);
            }
        }
        if old != k {
            c.recalc(p.x, p.z);
        }
        self.disturb(p, old, k, level);
        self.changes[self.realm as usize].insert(p.to_array(), k);
        if k.device() {
            self.devices.insert(p.to_array(), k);
        } else if old.device() {
            self.devices.remove(&p.to_array());
        }
        self.stamp += 1;
        let lo = key(p.x - LIGHT_HALO, p.z - LIGHT_HALO);
        let hi = key(p.x + LIGHT_HALO, p.z + LIGHT_HALO);
        for x in lo.x..=hi.x {
            for z in lo.y..=hi.y {
                let ko = IVec2::new(x, z);
                if self.chunks.contains_key(&ko) {
                    self.dirty.insert(ko);
                    self.urgent.insert(ko);
                }
            }
        }
        true
    }
    /// Prefer the floor which the animal could actually have walked onto.
    /// The upper face of a cave roof or an overhanging bridge is not a floor
    /// just because it is the highest solid cell in this column.
    pub fn floor(&self, x: i32, z: i32, feet: f32) -> Option<i32> {
        let chunk = self.chunks.get(&key(x, z))?;
        let from = (feet.round() as i32 - 1).clamp(BASE + 1, TOP - 1);
        for offset in 0..=14 {
            for y in [from - offset, from + offset] {
                if !(BASE + 1..TOP).contains(&y) {
                    continue;
                }
                let k = chunk.at(x, y, z);
                if k.solid()
                    && !k.canopy()
                    && !chunk.at(x, y + 1, z).solid()
                    && !chunk.at(x, y + 2, z).solid()
                {
                    return Some(y);
                }
            }
        }
        None
    }
    pub fn near(&self, pos: Vec3, k: Kind, r: i32) -> bool {
        if k == Air {
            return true;
        }
        let p = pos.floor().as_ivec3();
        for z in -r..=r {
            for y in -r..=r {
                for x in -r..=r {
                    let d = IVec3::new(x, y, z);
                    if d.length_squared() <= r * r && self.get(p + d) == k {
                        return true;
                    }
                }
            }
        }
        false
    }
    /// Grid-plane DDA. A hit includes the face normal of the *entered* cell,
    /// so placement never relies on an imprecise rounded world coordinate.
    pub fn ray(&self, eye: Vec3, dir: Vec3, reach: f32) -> Option<Hit> {
        self.ray_split(eye, Vec3::ZERO, dir, reach)
    }
    pub fn ray_split(&self, eye: Vec3, carry: Vec3, dir: Vec3, reach: f32) -> Option<Hit> {
        self.ray_past(eye, carry, dir, reach, &[])
    }
    /// For dismantling, only the paid cells in this exact span may be
    /// transparent to the sightline. No other material loses collision.
    pub fn ray_past(
        &self,
        eye: Vec3,
        carry: Vec3,
        dir: Vec3,
        reach: f32,
        paid: &[IVec3],
    ) -> Option<Hit> {
        if !dir.is_finite() || dir.length_squared() < 1e-10 {
            return None;
        }
        let origin = crate::meridian::origin(eye).as_ivec3();
        let eye = (eye - origin.as_vec3()) + carry;
        let dir = dir.normalize();
        let mut cell = eye.floor().as_ivec3();
        let step = dir.signum().as_ivec3();
        let delta = 1. / dir.abs().max(Vec3::splat(1e-10));
        let next = cell.as_vec3() + dir.signum().max(Vec3::ZERO);
        let mut sides = (next - eye).abs() * delta;
        let mut t = 0.;
        let mut normal = IVec3::ZERO;
        for i in 0..3 {
            if dir[i].abs() < 1e-9 {
                sides[i] = f32::INFINITY;
            }
        }
        while t <= reach {
            let global = cell + origin;
            let k = if paid.contains(&global) {
                Air
            } else {
                self.get(global)
            };
            if k.sprig() || k == IrisOpen {
                // Both the foliage and the retracting gate leave real gaps.
                // Test its actual posts, not the empty inside of an open lift.
                let intersect = |(at, extent): (Vec3, Vec3)| {
                    let mut near = t;
                    let mut far = reach;
                    let mut face = normal;
                    for i in 0..3 {
                        if dir[i].abs() < 1e-9 {
                            if (eye[i] - at[i]).abs() > extent[i] {
                                far = -1.;
                                break;
                            }
                            continue;
                        }
                        let f = (at[i] - eye[i]) / dir[i];
                        let w = extent[i] / dir[i].abs();
                        if f - w > near {
                            near = f - w;
                            face = IVec3::ZERO;
                            face[i] = -step[i];
                        }
                        far = far.min(f + w);
                    }
                    (far >= near).then_some(Hit {
                        p: global,
                        normal: face,
                        dist: near,
                        k,
                    })
                };
                let hit = if k == IrisOpen {
                    gate_posts(cell)
                        .into_iter()
                        .filter_map(intersect)
                        .min_by(|a, b| a.dist.total_cmp(&b.dist))
                } else {
                    intersect(local_box(global, k, origin))
                };
                if hit.is_some() {
                    return hit;
                }
            } else if k != Air && k != Tide {
                return Some(Hit {
                    p: global,
                    normal,
                    dist: t,
                    k,
                });
            }
            let i = if sides.x <= sides.y && sides.x <= sides.z {
                0
            } else if sides.y <= sides.z {
                1
            } else {
                2
            };
            cell[i] += step[i];
            t = sides[i];
            sides[i] += delta[i];
            normal = IVec3::ZERO;
            normal[i] = -step[i];
        }
        None
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub p: IVec3,
    pub normal: IVec3,
    pub dist: f32,
    pub k: Kind,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_spends_the_same_budget_where_the_view_is_without_starving_edits() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 10, Default::default());
        let pool = w.dirty.clone();
        let core = ring(w.center, 3)
            .into_iter()
            .filter(|k| k.length_squared() <= 5)
            .collect::<Vec<_>>();
        for i in 0..32 {
            let (x, z) = (i as f32 * std::f32::consts::TAU / 32.).sin_cos();
            let forward = glam::vec2(x, z) * 1.5;
            w.dirty = pool.clone();
            let first = w.take_opening(forward);
            let bias = glam::vec2(x, z);
            assert_eq!(first.len(), 37);
            assert!(core.iter().all(|k| first.contains(k)));
            assert!(first.iter().all(|k| w.settled(*k)));
            // A diagonal can use (3, 2) but not (3, 3): the latter's
            // neighbour (4, 4) sits just outside the initial ring.
            let supported = pool
                .iter()
                .filter(|k| w.settled(**k))
                .map(|k| k.as_vec2().dot(bias))
                .fold(0., f32::max);
            assert!(first.iter().any(|k| k.as_vec2().dot(bias) == supported));
            let others = w.take_dirty(usize::MAX);
            assert_eq!(others.len() + first.len(), pool.len());
            assert!(others.iter().all(|k| !first.contains(k)));
        }
        w.dirty = pool;
        let behind = IVec2::Y * 5;
        w.urgent.insert(behind);
        assert_eq!(w.take_opening(glam::Vec2::NEG_Y * 1.5)[0], behind);
        assert!(w.urgent.is_empty());
    }
    #[test]
    fn young_plant_has_a_small_target_and_does_not_hide_the_coffer() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 2, Default::default());
        let p = IVec3::new(0, 20, 1);
        w.edit(p, Seedling);
        w.edit(p - IVec3::Z, Store);
        let (at, extent) = focus_box(p, Seedling);
        assert!(extent.y < 0.27);
        for (height, expected) in [(at.y, Seedling), (20.8, Store)] {
            let hit = w
                .ray(Vec3::new(at.x, height, 2.4), Vec3::NEG_Z, 3.)
                .unwrap();
            assert_eq!(hit.k, expected);
            assert_eq!(hit.normal, IVec3::Z);
        }
    }
    #[test]
    fn critters_stay_below_the_choir_roof() {
        let mut w = World::new(SEED, Realm::Hollow, IVec2::ZERO, 2, Default::default());
        let walk = IVec3::new(0, 15, 4);
        w.edit(walk + IVec3::Y * 8, Basalt);
        assert_eq!(w.floor(0, 4, 16.), Some(15));
        assert_eq!(w.floor(0, 4, 24.), Some(23));
    }
    #[test]
    fn edit_preserved_through_world_change() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 2, Default::default());
        let p = IVec3::new(-1, 18, 0);
        assert!(w.edit(p, Lamp));
        w.cross(Realm::Hollow, IVec2::ZERO);
        assert_ne!(w.get(p), Lamp);
        w.cross(Realm::Sound, IVec2::ZERO);
        assert_eq!(w.get(p), Lamp);
        let hit = w.ray(Vec3::new(0.5, 18.3, 0.), Vec3::NEG_X, 4.).unwrap();
        assert_eq!(hit.p, p);
        assert_eq!(hit.normal, IVec3::X);
        assert!((hit.dist - 0.5).abs() < 0.001);
        assert!(
            w.ray(Vec3::new(0.5, 18.3, 0.), Vec3::NEG_X, 0.499)
                .is_none()
        );
        assert!(!w.edit(IVec3::new(4, 17, -7), Air));
    }

    #[test]
    fn newly_visible_patch_beats_a_far_repair_but_local_edits_still_come_first() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 8, Default::default());
        w.fill(8);
        w.take_dirty(usize::MAX);
        let repair = IVec2::new(6, 0);
        let fresh = IVec2::new(8, 0);
        let near = IVec2::new(5, 0);
        let resident = |k| k != fresh;
        w.dirty.extend([repair, fresh, near]);
        assert_eq!(w.take_front(1, resident), vec![near]);
        assert_eq!(w.take_front(1, resident), vec![fresh]);
        assert_eq!(w.take_front(1, resident), vec![repair]);
        w.dirty.extend([repair, fresh, near]);
        w.urgent.insert(repair);
        assert_eq!(w.take_front(1, resident), vec![repair]);
    }
    #[test]
    fn frontier_waits_for_neighbours_but_never_for_the_player() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 10, Default::default());
        let frontier = IVec2::new(5, 0);
        let budget = ring(w.center, 10).len();
        assert!(w.dirty.contains(&frontier));
        assert!(!w.settled(frontier));
        let inside = w.take_stable(usize::MAX);
        assert!(inside.contains(&IVec2::ZERO));
        assert!(!inside.contains(&frontier));
        assert!(w.edit(IVec3::new(81, 81, 1), Boards));
        assert!(w.take_stable(0).contains(&frontier));
        w.fill(10);
        assert_eq!(w.chunks.len(), budget);
        assert!(w.take_stable(usize::MAX).contains(&frontier));
        assert!(w.dirty.is_empty());
    }
}
