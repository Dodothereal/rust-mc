//! A 16 × 16 patch is exactly 128 cells tall. Classify each immutable
//! column at the same time as its roof. A neighbourhood then knows whether
//! a column can contain emitters or faces without rescanning all 128 cells.
//! No mask changes the journal or collision data.
use super::{BASE, Kind, TOP};
const _: () = assert!(TOP - BASE == 128);
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub(super) struct Cuts {
    pub wall: u128,
    pub stock: u128,
    pub light: u128,
}
// Four interleaved byte lanes: opaque, occupied, light, rainfall blocker.
// Each eight-cell group ORs eight shifted lookups into 32 disjoint bits.
const BOOK: [u32; 256] = {
    let mut tab = [0; 256];
    let mut i = 0;
    while i < crate::catalogue::ALL.len() {
        let k = crate::catalogue::ALL[i];
        tab[k as usize] = (k.opaque() as u32)
            | (((k as u8 != 0) as u32) << 8)
            | (((k.glow() >= 7) as u32) << 16)
            | ((k.sheds_rain() as u32) << 24);
        i += 1;
    }
    tab
};
impl Cuts {
    pub(super) fn read(col: &[Kind]) -> (Self, i16, i16) {
        debug_assert_eq!(col.len(), 128);
        let mut bytes = [[0u8; 16]; 4];
        for (i, word) in col.as_chunks::<8>().0.iter().enumerate() {
            let mut word_bits = 0;
            for (shift, k) in word.iter().enumerate() {
                word_bits |= BOOK[*k as usize] << shift;
            }
            for (lane, b) in word_bits.to_le_bytes().iter().enumerate() {
                bytes[lane][i] = *b;
            }
        }
        let [wall, stock, light, rain] = bytes.map(u128::from_le_bytes);
        let height = |m: u128| (TOP - 1 - m.leading_zeros() as i32) as i16;
        (Self { wall, stock, light }, height(wall), height(rain))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalogue::{ALL, Kind::*},
        chart_house,
        terrain::{Chunk, Realm, SEED},
    };
    fn exact(col: &[Kind], cut: Cuts, roof: i16, rain: i16) {
        let mut r = BASE - 1;
        let mut h = BASE - 1;
        for (i, &k) in col.iter().enumerate() {
            let b = 1u128 << i;
            assert_eq!(cut.wall & b != 0, k.opaque());
            assert_eq!(cut.stock & b != 0, k != Air);
            assert_eq!(cut.light & b != 0, k.glow() >= 7);
            if k.opaque() {
                r = BASE + i as i32;
            }
            if k.sheds_rain() {
                h = BASE + i as i32;
            }
        }
        assert_eq!((r, h), (roof as i32, rain as i32));
    }
    #[test]
    fn four_lanes_cover_all_materials_top_bottom_and_empty() {
        for j in 0..ALL.len() {
            let mut col = [Air; 128];
            let (m, r, h) = Cuts::read(&col);
            exact(&col, m, r, h);
            for (i, k) in col.iter_mut().enumerate() {
                *k = ALL[(i + j) % ALL.len()];
            }
            let (m, r, h) = Cuts::read(&col);
            exact(&col, m, r, h);
            col.fill(ALL[j]);
            let (m, r, h) = Cuts::read(&col);
            exact(&col, m, r, h);
        }
    }
    #[test]
    fn all_shores_and_replaced_columns_obey_the_same_index() {
        for realm in [Realm::Sound, Realm::Orchard, Realm::Hollow] {
            for key in [glam::ivec2(0, 0), glam::ivec2(-1, 4), glam::ivec2(9, 0)] {
                let mut patch = Chunk::for_chart(key, realm, SEED, chart_house::generation(SEED));
                for z in 0..16 {
                    for x in 0..16 {
                        let (x, z) = (x + 16 * key.x, z + 16 * key.y);
                        let i = Chunk::id(x, z);
                        exact(
                            patch.column(x, z),
                            patch.cuts[i],
                            patch.roof[i],
                            patch.eaves[i],
                        );
                        patch.set(x, BASE, z, BlueShade);
                        patch.set(x, TOP - 1, z, if x % 2 == 0 { Bellglass } else { Air });
                        patch.set(x, -1, z, if z % 2 == 0 { Lamp } else { Tide });
                        patch.recalc(x, z);
                        exact(
                            patch.column(x, z),
                            patch.cuts[i],
                            patch.roof[i],
                            patch.eaves[i],
                        );
                    }
                }
            }
        }
    }
}
