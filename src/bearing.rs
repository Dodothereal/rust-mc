//! Cull complete one-sided runs before vertex fetch. Never sort primitives by
//! normal: cutout leaves and relief can tie at equal depth. The compact stream
//! preserves every surviving index and its original order, including AO flips.
//! Each patch keeps *one* immutable vertex buffer and one index buffer.
//! Its view is the conservative union of the eye and the light. The
//! one-byte-per-quad code can restore either AO diagonal without loss.
use super::*;

const REVERSE: u8 = 64;
pub(super) struct Bearing {
    faces: Vec<u8>,
    counts: [u32; 6],
    rejected: u8,
}
impl Bearing {
    pub fn from(m: &Geometry) -> Self {
        let mut b = Self {
            faces: Vec::new(),
            counts: [0; 6],
            rejected: 0,
        };
        if m.vertices.len() < 512
            || m.vertices.len() > 65536
            || m.indices.len() * 2 != m.vertices.len() * 3
            || !m.vertices.len().is_multiple_of(4)
        {
            return b;
        }
        let mut faces = Vec::with_capacity(m.vertices.len() / 4);
        for (i, (v, tri)) in m
            .vertices
            .as_chunks::<4>()
            .0
            .iter()
            .zip(m.indices.as_chunks::<6>().0)
            .enumerate()
        {
            let at = i as u32 * 4;
            let turn = if *tri == [at, at + 1, at + 2, at, at + 2, at + 3] {
                0
            } else if *tri == [at, at + 1, at + 3, at + 1, at + 2, at + 3] {
                REVERSE
            } else {
                return b;
            };
            let mut mask = turn;
            if let Some(ix) = v[0].sided() {
                mask |= 1u8 << ix;
                b.counts[ix] += 6;
            }
            faces.push(mask);
        }
        b.faces = faces;
        b
    }
    pub(super) fn hidden(p: Vec3, extent: Vec3, margin: f32) -> u8 {
        // A swaying unit leaf translates by (1,.06,.47)*u. At full
        // storm |u| <= .101; |du/dx| <= .044; |du/dz| <= .042.
        // Leave extra slack beyond that normal cone and the padded patch.
        let reach = p.abs() + extent;
        let guard = extent
            + Vec3::splat(margin)
            + Vec3::new(0.07 * reach.z, 0.007 * (reach.x + reach.z), 0.04 * reach.x);
        let side = |d: f32, e: f32| {
            if d < -e {
                1
            } else if d > e {
                2
            } else {
                0u8
            }
        };
        side(p.x, guard.x) | (side(p.y, guard.y) << 2) | (side(p.z, guard.z) << 4)
    }
    pub(super) fn update(&mut self, queue: &Queue, m: &mut GpuMesh, mask: u8, keep: &mut Vec<u16>) {
        if self.rewrite(mask, keep) {
            debug_assert_eq!(m.format, IndexFormat::Uint16);
            m.count = keep.len() as u32;
            if !keep.is_empty() {
                queue.write_buffer(&m.i, 0, bytemuck::cast_slice(keep));
            }
        }
    }
    fn rewrite(&mut self, mut mask: u8, keep: &mut Vec<u16>) -> bool {
        if self.faces.is_empty() || self.rejected == mask {
            return false;
        }
        let total = self.faces.len() as u32 * 6;
        let mut omit = 0;
        for (i, &count) in self.counts.iter().enumerate() {
            if mask & (1 << i) != 0 {
                omit += count;
            }
        }
        if omit < total / 7 {
            mask = 0;
            omit = 0;
            if self.rejected == 0 {
                return false;
            }
        }
        self.rejected = mask;
        keep.clear();
        keep.reserve_exact((total - omit) as usize);
        for (i, &word) in self.faces.iter().enumerate() {
            if (mask & word) != 0 {
                continue;
            }
            let a = i as u16 * 4;
            if word & REVERSE == 0 {
                keep.extend_from_slice(&[a, a + 1, a + 2, a, a + 2, a + 3]);
            } else {
                keep.extend_from_slice(&[a, a + 1, a + 3, a + 1, a + 2, a + 3]);
            }
        }
        debug_assert_eq!(keep.len() as u32, total - omit);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dummy(i: usize) -> [Vertex; 4] {
        let n = mesh::DIR[i % 6].as_vec3();
        let kind = if i.is_multiple_of(17) {
            mesh::GRASS
        } else {
            mesh::WIND
        };
        [Vertex::new(Vec3::ZERO, n, [0, 0], 1, kind, [0; 3], 0., 0); 4]
    }
    #[test]
    fn both_diagonals_reverse_exactly_at_the_u16_boundary() {
        let mut m = Geometry::default();
        for i in 0..16384 {
            m.emit(dummy(i), i % 7 < 3);
        }
        let mut b = Bearing::from(&m);
        assert_eq!(b.faces.len(), 16384);
        let mut stream = Vec::new();
        let mut prev = 0;
        for mask in [1, 2, 4, 8, 16, 32, 1 | 4 | 16, 2 | 8 | 32, 63, 0] {
            assert_ne!(mask, prev);
            assert!(b.rewrite(mask, &mut stream));
            assert_eq!(b.rejected, mask);
            let mut expected = Vec::new();
            for (i, face) in m.indices.as_chunks::<6>().0.iter().enumerate() {
                if i % 17 == 0 || (1 << (i % 6)) & mask == 0 {
                    expected.extend(face.iter().map(|&ix| u16::try_from(ix).unwrap()));
                }
            }
            assert_eq!(stream, expected);
            assert!(!b.rewrite(mask, &mut stream));
            prev = mask;
        }
        assert_eq!(stream.last().copied(), Some(u16::MAX));
        m.indices[2] = 0;
        assert!(Bearing::from(&m).faces.is_empty());
        m.indices[2] = 3;
        assert!(!Bearing::from(&m).faces.is_empty());
        m.emit(dummy(0), false);
        assert!(Bearing::from(&m).faces.is_empty());
    }
    #[test]
    fn never_skip_a_visible_normal_or_translate_weather_into_cutouts() {
        let e = Vec3::new(8.5, 23., 8.5);
        assert_eq!(Bearing::hidden(Vec3::ZERO, e, 0.25), 0);
        assert_eq!(Bearing::hidden(e, e, 0.25), 0);
        for (i, ax) in mesh::DIR.into_iter().enumerate() {
            assert_eq!(Bearing::hidden(-ax.as_vec3() * 130., e, 0.25), 1 << i);
            let oblique = mesh::DIR[(i + 2) % 6].as_vec3() * 245.;
            let shallow = -ax.as_vec3() * e + oblique;
            assert_eq!(Bearing::hidden(shallow, e, 0.25) & (1 << i), 0);
        }
        let mut m = Geometry::default();
        for i in 0..256 {
            m.emit(dummy(if i == 0 { 1 } else { 6 }), false);
        }
        let mut b = Bearing::from(&m);
        // Fewer than one seventh rejected leaves all indices on the GPU.
        let mut stream = Vec::new();
        assert!(!b.rewrite(2, &mut stream));
        assert!(b.rewrite(1, &mut stream));
        assert_eq!(stream.len(), 6);
        assert!(b.rewrite(2, &mut stream));
        assert_eq!(stream.len(), 256 * 6);
    }
}
