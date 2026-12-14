//! Only immutable, nine-column-group views enter this queue. Generation and
//! mesh jobs share the game's bounded Rayon pool; GPU work stays on the client.
//! An edit wins against any older job touching its lighting halo.
use crate::{
    mesh::{self, Land, Neighbourhood},
    terrain::Key,
    world::World,
};
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};

// Budget work in bytes, not just patches. A valley with a dozen clear
// patches should not take the same gate as a dozen dense, built-up patches.
// Keep the original eight-completion floor. The byte limit is soft: the
// last accepted patch may cross it, and immediate edits never queue behind it.
const BACKLOG: usize = 32;
const UPLOADS: usize = 24;
const GUARANTEED: usize = 8;
const BYTES: usize = 8 * 1024 * 1024;
#[derive(Default)]
struct Freight {
    count: usize,
    bytes: usize,
}
impl Freight {
    fn accepted(&mut self, land: &Land) {
        self.count += 1;
        self.bytes += [&land.ground, &land.water, &land.glass]
            .iter()
            .map(|mesh| {
                mesh.vertices.len() * std::mem::size_of::<mesh::Vertex>()
                    + mesh.indices.len() * if mesh.vertices.len() <= 65_536 { 2 } else { 4 }
            })
            .sum::<usize>();
    }
    fn full(&self) -> bool {
        self.count >= UPLOADS || (self.count >= GUARANTEED && self.bytes >= BYTES)
    }
}
type Ready = (Neighbourhood, Land);
pub(crate) struct Horizon {
    pending: HashSet<Key>,
    tx: Sender<Ready>,
    rx: Receiver<Ready>,
}
impl Default for Horizon {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            pending: HashSet::with_capacity(BACKLOG),
            tx,
            rx,
        }
    }
}
impl Horizon {
    /// On a forced redraw the caller drains all dirty keys synchronously.
    /// Dropping the receiver retires pre-transition jobs permanently.
    pub(crate) fn flush(&mut self, w: &mut World, changed_world: bool) {
        if !self.pending.is_empty() {
            if !changed_world {
                w.dirty.extend(
                    self.pending
                        .iter()
                        .filter(|k| w.chunks.contains_key(k))
                        .copied(),
                );
            }
            *self = Self::default();
        }
    }
    pub(crate) fn outstanding(&self) -> usize {
        self.pending.len()
    }
    fn accept(&mut self, world: &mut World, (view, land): Ready) -> Option<Land> {
        let k = land.ck;
        self.pending.remove(&k);
        if view.current(world) {
            Some(land)
        } else {
            #[cfg(test)]
            crate::render::delivery::tag(k, "stale");
            if world.chunks.contains_key(&k) {
                world.dirty.insert(k);
            }
            None
        }
    }
    fn begin(&mut self, w: &mut World, k: Key) {
        if !w.chunks.contains_key(&k) {
            return;
        }
        if self.pending.len() >= BACKLOG || !self.pending.insert(k) {
            w.dirty.insert(k);
            return;
        }
        #[cfg(test)]
        crate::render::delivery::tag(k, "scheduled");
        let view = Neighbourhood::capture(w, k);
        let tx = self.tx.clone();
        rayon::spawn_fifo(move || {
            let land = view.draw();
            let _ = tx.send((view, land));
        });
    }
    #[cfg(test)]
    pub(crate) fn stream(&mut self, w: &mut World, first: bool, focus: glam::Vec2) -> Vec<Land> {
        self.stream_nearest(w, first, focus, |_| false)
    }
    pub(crate) fn stream_nearest(
        &mut self,
        w: &mut World,
        first: bool,
        focus: glam::Vec2,
        covered: impl Fn(Key) -> bool + Copy,
    ) -> Vec<Land> {
        let mut complete = Vec::with_capacity(UPLOADS + 4);
        let mut freight = Freight::default();
        for _ in 0..BACKLOG {
            let Ok(reply) = self.rx.try_recv() else { break };
            if let Some(land) = self.accept(w, reply) {
                freight.accepted(&land);
                complete.push(land);
                if freight.full() {
                    break;
                }
            }
        }
        // Dirty cells caused by player actions are applied this frame. Bake a
        // small core synchronously at entry to avoid an empty first view.
        let urgent = if first {
            w.take_opening(focus)
        } else {
            w.take_dirty(0)
        };
        if !urgent.is_empty() {
            complete.extend(mesh::bake_many(w, &urgent));
        }
        let room = BACKLOG.saturating_sub(self.pending.len());
        if room != 0 && !w.dirty.is_empty() {
            for k in w.take_front(room, covered) {
                self.begin(w, k);
            }
        }
        complete
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalogue::Kind::Lamp,
        terrain::{Realm, SEED},
    };
    use glam::{IVec2, ivec3};
    use std::time::Duration;
    #[test]
    fn plain_and_dense_transfer_limits_are_independent() {
        for (count, bytes) in [(7, BYTES * 5), (8, BYTES - 1), (23, 1)] {
            assert!(!Freight { count, bytes }.full());
        }
        for (count, bytes) in [(8, BYTES), (23, BYTES + 1), (24, 0)] {
            assert!(Freight { count, bytes }.full());
        }
        let mut w = world();
        let k = IVec2::ZERO;
        let mut m = Neighbourhood::capture(&w, k).draw();
        let mut freight = Freight::default();
        m.ground.indices = vec![0; 6];
        m.ground.vertices.truncate(1);
        m.water = Default::default();
        m.glass = Default::default();
        freight.accepted(&m);
        assert_eq!(freight.bytes, std::mem::size_of::<mesh::Vertex>() + 6 * 2);
        let full = m.ground.vertices[0];
        m.ground.vertices.resize(65_536, full);
        freight.accepted(&m);
        assert_eq!(
            freight.bytes,
            65_537 * std::mem::size_of::<mesh::Vertex>() + 12 * 2
        );
        m.ground.vertices.push(full);
        freight.accepted(&m);
        assert_eq!(
            freight.bytes,
            131_074 * std::mem::size_of::<mesh::Vertex>() + 12 * 2 + 6 * 4
        );
        // The large mesh above never enters the GPU. An actual urgent
        // rebuild must bypass the asynchronous budget.
        w.take_dirty(usize::MAX);
        assert!(w.edit(ivec3(8, 79, 8), Lamp));
        assert!(
            Horizon::default()
                .stream(&mut w, false, glam::Vec2::ZERO)
                .iter()
                .any(|m| m.ck == k)
        );
    }
    fn world() -> World {
        World::new(SEED, Realm::Sound, IVec2::ZERO, 4, Default::default())
    }
    #[test]
    fn edit_while_meshing_and_generation_changes_cannot_roll_back_a_patch() {
        let mut w = world();
        let mut h = Horizon::default();
        w.take_dirty(usize::MAX);
        let boundary = -IVec2::ONE;
        h.begin(&mut w, boundary);
        assert!(w.edit(ivec3(0, 79, 0), Lamp));
        let reply =
            h.rx.recv_timeout(Duration::from_secs(8))
                .expect("Bounded mesh queue stalled");
        assert!(h.accept(&mut w, reply).is_none());
        let installed = h.stream(&mut w, false, glam::Vec2::ZERO);
        assert_eq!(installed.len(), 4);
        assert!(installed.iter().any(|patch| patch.ck == boundary));
        assert_eq!(h.outstanding(), 0);
        h.begin(&mut w, boundary);
        let reply =
            h.rx.recv_timeout(Duration::from_secs(8))
                .expect("Reply was lost");
        w.cross(Realm::Orchard, IVec2::ZERO);
        assert!(h.accept(&mut w, reply).is_none());
        assert_eq!(h.outstanding(), 0);
    }
    #[test]
    fn pending_work_is_bounded_and_forced_flush_keeps_every_patch() {
        let mut w = world();
        let original = w.dirty.clone();
        let mut h = Horizon::default();
        assert!(h.stream(&mut w, false, glam::Vec2::ZERO).is_empty());
        assert_eq!(h.outstanding(), BACKLOG);
        assert_eq!(w.dirty.len(), original.len() - BACKLOG);
        h.flush(&mut w, false);
        assert_eq!(w.dirty, original);
        assert_eq!(h.outstanding(), 0);
        let first = h.stream(&mut w, true, glam::Vec2::ZERO);
        assert_eq!(first.len(), 37);
        h.flush(&mut w, true);
        assert_eq!(h.outstanding(), 0);
        assert_eq!(w.dirty.len(), original.len() - 37 - BACKLOG);
    }
}
