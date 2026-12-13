//! A paused inventory is a live UI, not a second animated copy of the shore.
//! Compare every render input that is not already invalidated by an explicit
//! resource swap. Hold *no* user-facing image, disk data, hash or time budget:
//! the prior water, depth and shaft textures remain in the renderer itself.
use super::{Frame, Geometry, World};
use bytemuck::{bytes_of, cast_slice};

const MAX_DYNAMIC: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Still {
    frame: Option<Frame>,
    epoch: u32,
    edit: u64,
    native: [u32; 2],
    lengths: [usize; 6],
    bytes: Vec<u8>,
}
impl Still {
    pub fn invalidate(&mut self) {
        self.frame = None;
    }

    /// The caller still consumes finished mesh jobs, rebuilds rain geometry,
    /// updates interface textures and grades/submits a fresh target every draw.
    /// Never spend time retaining vertices during ordinary play. Limit retained
    /// CPU data even for a fantastically crowded workshop.
    pub fn matches_or_replace(
        &mut self,
        frame: &Frame,
        world: &World,
        native: [u32; 2],
        [actors, hand, rain]: [&Geometry; 3],
    ) -> bool {
        let slices: [&[u8]; 6] = [
            cast_slice(&actors.vertices),
            cast_slice(&actors.indices),
            cast_slice(&hand.vertices),
            cast_slice(&hand.indices),
            cast_slice(&rain.vertices),
            cast_slice(&rain.indices),
        ];
        let sizes = slices.map(<[u8]>::len);
        let count = sizes.iter().sum::<usize>();
        if count > MAX_DYNAMIC {
            self.invalidate();
            return false;
        }
        // Test the whole UBO byte-for-byte, including signed zeros. Check the
        // boundaries of the six byte strings as well as their concatenation.
        if self.epoch == world.epoch
            && self.edit == world.stamp
            && self.native == native
            && self
                .frame
                .as_ref()
                .is_some_and(|old| bytes_of(old) == bytes_of(frame))
            && self.lengths == sizes
            && self.bytes.len() == count
        {
            let mut cursor = self.bytes.as_slice();
            let matches = slices.iter().all(|chunk| {
                let (old, rest) = cursor.split_at(chunk.len());
                cursor = rest;
                *chunk == old
            });
            if matches {
                return true;
            }
        }
        self.frame = Some(*frame);
        self.epoch = world.epoch;
        self.edit = world.stamp;
        self.native = native;
        self.lengths = sizes;
        self.bytes.clear();
        self.bytes.reserve_exact(count);
        for chunk in slices {
            self.bytes.extend_from_slice(chunk);
        }
        false
    }
}
