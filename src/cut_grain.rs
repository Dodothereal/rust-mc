//! Small relief plates, not albedo emboss. Each class gets a different tool:
//! smooth sandstone ledges, long bark channels, beaten metal or glass inlay.
//! RG encodes a tangent slope, B a restrained highlight, A ridge exposure.
//! Use the authored mip-one cuts; four source texels share one physical tool.
use super::*;
const N: usize = 16;
const PLATE: usize = N * N;
const _: () = assert!(EDGE as usize == N * 2);
#[derive(Default, Copy, Clone)]
struct Press {
    height: i32,
    gloss: u8,
}
fn press(k: Kind, top: bool, x: i32, y: i32, [r, g, b, a]: [u8; 4]) -> Press {
    if a < 200 || k == Air || k == Tide || k.canopy() || k.sprig() {
        return Press::default();
    }
    let [r, g, b] = [r as i32, g as i32, b as i32];
    let ivory = (r * 3 + g * 6 + b) / 10;
    let (h, gloss) = match k {
        // Sawn ends are finer than bark; no edge around the whole tile.
        Cedar | Birch | Stalk if top => (ivory / 3, 22),
        Cedar | Birch | Stalk => (ivory * 2 / 3, 12),
        Boards | Ivory => (ivory / 3 - if y % 4 == 3 { 13 } else { 0 }, 31),
        Sward | Turf | Loam | Ochre | Velvet | Frost | Sand | Path | Shingle => (ivory / 5, 3),
        Basalt | Slate | Limestone | Fossil | Cloud | Bed => (ivory * 3 / 4, 13),
        // Cut metal has broad bright teeth and a harder shoulder than
        // the surrounding host; never turn the entire rock into metal.
        Vein if r > b + 14 || g > r + 44 => (48 + ivory / 3, 138),
        Amber | Glint | Pearl if r.max(g).max(b) > 127 => (45 + ivory / 4, 130),
        Vein | Amber | Glint | Pearl => (ivory / 2, 12),
        Indigo | Saffron | Sail => (ivory / 9 + ((x + 3 * y) % 4) * 2, 2),
        Lamp | Beacon | SeaGlass | MilkGlass | PearlShade | BlueShade => {
            let window = ivory > 136;
            (
                if window { 62 } else { ivory / 3 },
                if window { 44 } else { 92 },
            )
        }
        Bellglass => (0, 0),
        BrassPlate | RivetedIron | Celadon | LagoonScale | FiredScale | SlateScale => {
            (ivory / 3, 105)
        }
        _ if k.placeable() => (ivory / 3, 26),
        _ => (0, 0),
    };
    Press { height: h, gloss }
}
pub(super) fn relief(kind: Kind, top: bool, source: &[[u8; 4]], out: &mut Vec<[u8; 4]>) {
    debug_assert_eq!(source.len(), PLATE * 4);
    let mut surface = [Press::default(); PLATE];
    for y in 0..N {
        for x in 0..N {
            let i = y * N * 4 + x * 2;
            let col = std::array::from_fn(|ch| {
                [i, i + 1, i + N * 2, i + N * 2 + 1]
                    .iter()
                    .map(|&at| u16::from(source[at][ch]))
                    .sum::<u16>()
                    .div_ceil(4) as u8
            });
            surface[y * N + x] = press(kind, top, x as i32, y as i32, col);
        }
    }
    for y in 0..N {
        for x in 0..N {
            let p = surface[y * N + x];
            let h = |u: usize, v: usize| surface[(v % N) * N + u % N].height;
            let (left, right) = (h(x + N - 1, y), h(x + 1, y));
            let (above, below) = (h(x, y + N - 1), h(x, y + 1));
            let slope = |v: i32| (128 + v.clamp(-90, 90)) as u8;
            let relief = (p.height * 4 - left - right - above - below) / 3;
            out.push([
                slope(left - right),
                slope(above - below),
                p.gloss,
                slope(relief),
            ]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tools(kind: Kind, top: bool) -> Vec<[u8; 4]> {
        let mut pixels = vec![];
        for y in 0..32 {
            for x in 0..32 {
                pixels.push(pixel(kind, top, x, y));
            }
        }
        let mut result = vec![];
        relief(kind, top, &pixels, &mut result);
        result
    }
    #[test]
    fn relief_is_balanced_material_specific_and_never_etched_through_foliage() {
        for &k in ALL {
            for top in [true, false] {
                let p = tools(k, top);
                assert_eq!(p.len(), 256);
                assert!(
                    p.iter()
                        .all(|px| (38..=218).contains(&px[0]) && (38..=218).contains(&px[1]))
                );
                if k.canopy() || k.sprig() || matches!(k, Air | Tide | Bellglass) {
                    assert!(p.iter().all(|&x| x == [128, 128, 0, 128]), "{k:?}");
                }
            }
        }
        let copper = tools(Vein, false);
        assert!(copper.iter().any(|c| c[2] >= 120));
        assert!(copper.iter().any(|c| c[2] <= 14));
        assert!(tools(Loam, false).iter().all(|c| c[2] < 6));
        for k in [Cedar, Birch, Boards, Limestone, Vein] {
            let light = tools(k, false);
            assert!(light.iter().any(|c| c[0] < 122));
            assert!(light.iter().any(|c| c[0] > 134));
        }
    }
}
