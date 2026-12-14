//! Hand-programmed stamp vocabulary. The same array provides field material
//! mips and inventory surfaces. No externally loaded art.
use crate::{
    catalogue::{
        ALL,
        Kind::{self, *},
    },
    terrain::{bits, unit},
};

#[cfg(test)]
#[path = "brush_proof.rs"]
mod brush_proof;
#[path = "cut_grain.rs"]
mod grain;
#[path = "workshop_tiles.rs"]
mod workshop;

// A limited set of second cuts for frequent materials. Alternate by *world*
// cell rather than by chunk; rebuilding a streamed border must never flicker.
// The second plate for a changeable face may also serve its identical lid.
const SUPPLEMENTS: &[(Kind, bool)] = &[
    (Sward, false),
    (Sward, true),
    (Turf, false),
    (Turf, true),
    (Velvet, false),
    (Velvet, true),
    (Frost, false),
    (Frost, true),
    (Loam, false),
    (Ochre, false),
    (Sand, false),
    (Shingle, false),
    (Path, true),
    (Limestone, false),
    (Slate, false),
    (Basalt, false),
    (Basalt, true),
    (Cloud, false),
    (Fossil, false),
    (Cedar, false),
    (Birch, false),
    (Stalk, false),
    (Leaves, false),
    (Leaves, true),
    (Needles, false),
    (Needles, true),
    (Starleaf, false),
    (Blossom, false),
    // Alternate mineral pockets reset at the cell, not at a chunk edge.
    (Amber, false),
    (Amber, true),
    (Glint, false),
    (Glint, true),
    (Pearl, false),
    (Pearl, true),
    (Vein, false),
    (Vein, true),
];
// Only terrain has a distinct lid. Flat air, clothing and supply swatches
// are deliberately identical on all faces, and the mesh carries just a byte.
// Keep the original kind indices on sides for CPU rig and effect palettes.
const fn has_lid(k: Kind) -> bool {
    use crate::catalogue::Class;
    !matches!(
        k.class(),
        Class::Empty | Class::Instrument | Class::Food | Class::Supply
    )
}
const CAPS: ([u8; ALL.len()], usize) = {
    let mut list = [0; ALL.len()];
    let mut count = ALL.len();
    let mut i = 0;
    while i < ALL.len() {
        list[i] = if has_lid(ALL[i]) {
            count += 1;
            (count - 1) as u8
        } else {
            i as u8
        };
        i += 1;
    }
    (list, count)
};
const BASE_LAYERS: usize = CAPS.1;
const QUARTETS: [Kind; 2] = [Slate, Limestone];
const MORE: usize = BASE_LAYERS + SUPPLEMENTS.len();
pub const LAYERS: u32 = (MORE + 2 * QUARTETS.len()) as u32;
const _: () = assert!(LAYERS <= 256);
const TWINS: [u8; BASE_LAYERS] = {
    let mut list = [0; BASE_LAYERS];
    let mut p = 0;
    while p < SUPPLEMENTS.len() {
        let (k, lid) = SUPPLEMENTS[p];
        let index = tile(k, lid) as usize;
        let slot = (BASE_LAYERS + p) as u8;
        list[index] = slot;
        if matches!(
            k,
            Loam | Sand | Shingle | Limestone | Slate | Cloud | Fossil
        ) {
            list[tile(k, true) as usize] = slot;
        }
        p += 1;
    }
    list
};
#[inline]
pub fn facet(k: Kind, top: bool, p: glam::IVec3, seed: u32) -> u8 {
    let original = tile(k, top);
    let sibling = TWINS[original as usize];
    if sibling == 0 {
        return original;
    }
    let r = bits(p.x, p.z, seed ^ (p.y as u32).wrapping_mul(0x6929ac55));
    if matches!(k, Slate | Limestone) {
        // Adjacent cells always get a different interior, even at negative
        // boundaries. A random bit prevents a visible checkerboard.
        let face = ((p.x ^ p.y ^ p.z) as u32 & 1) | (r & 2);
        return match face {
            0 => original,
            1 => sibling,
            _ => (MORE + 2 * usize::from(k == Limestone) + (face - 2) as usize) as u8,
        };
    }
    if r & 1 != 0 { sibling } else { original }
}

/// Humidity moves from a brackish blue green in sheltered gullies to warm
/// ochre green on the downs. Keep absolute coordinates integer until after
/// the lattice split; a distant province is no lower resolution than Home.
#[derive(Clone, Copy)]
pub struct Wash {
    neutral: u8,
    grass: [u8; 3],
    rock: [u8; 3],
}
impl Wash {
    pub fn column(x: i32, z: i32, seed: u32) -> Self {
        let sx = x.div_euclid(28);
        let sz = z.div_euclid(28);
        let q = |x: i32| {
            let v = x.rem_euclid(28) as f32 / 28.;
            v * v * (3. - 2. * v)
        };
        let t = q(x);
        let line = |rz| {
            let a = unit(sx, rz, seed ^ 0xe691);
            a + t * (unit(sx + 1, rz, seed ^ 0xe691) - a)
        };
        let w = line(sz);
        let wet = (w + q(z) * (line(sz + 1) - w)).clamp(0., 1.);
        let dry = 1. - wet;
        let grain = unit(x, z, seed);
        let level = 247. + grain * 8.;
        Self {
            neutral: level as u8,
            grass: [
                (level - 38. * wet) as u8,
                (level - 12. * dry) as u8,
                (level - 52. * dry) as u8,
            ],
            rock: [
                (level - 10. * wet) as u8,
                (level - 4.) as u8,
                (level - 11. * dry) as u8,
            ],
        }
    }
    #[inline]
    pub fn colour(self, k: Kind, cap: bool) -> [u8; 3] {
        match k {
            Sward | Turf if cap => self.grass,
            Needles | Leaves | Fern | Rush | Bush | Seedling => self.grass,
            Sward | Turf | Loam | Ochre | Sand | Shingle | Limestone | Basalt | Slate | Path
            | Cedar | Birch | Vein => self.rock,
            _ => [self.neutral; 3],
        }
    }
}

pub const EDGE: u32 = 32;
pub const MIPS: u32 = 6;

pub const fn tile(k: Kind, top: bool) -> u8 {
    if top { CAPS.0[k as usize] } else { k as u8 }
}
pub fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
fn shade(c: u32, l: f32) -> [u8; 4] {
    let [r, g, b] = rgb(c);
    let scale = |v: u8| (v as f32 * l).round().clamp(0., 255.) as u8;
    [scale(r), scale(g), scale(b), 255]
}
#[path = "shore_inks.rs"]
mod inks;
/// A cabinetmaker's vocabulary: lap-jointed frames, reflected screw heads,
/// cloisonné dials, folded copper, a pearwood footboard and cut glass.
fn instrument(k: Kind, top: bool, x: i32, y: i32) -> [u8; 4] {
    const INK: u32 = 0x20343a;
    const COPPER: u32 = 0xd27d49;
    const BRASS: u32 = 0xf5c679;
    const FIELD: u32 = 0x286364;
    const BLACK: u32 = 0x191f2c;
    let u = x.min(31 - x);
    let v = y.min(31 - y);
    let d = u.min(v);
    let a = 15 - u;
    let b = 15 - v;
    let radius = a * a + b * b;
    let grain = unit(x, y, k.article() as u32 * 37) - 0.5;
    let wood = if (y + x / 9) % 5 == 0 {
        0x713925
    } else if y % 4 == 0 {
        0xa85c37
    } else {
        0x935039
    };
    let rim = if x + y < 31 { BRASS } else { 0xa96742 };
    let mut c = if d == 0 {
        INK
    } else if d == 1 {
        rim
    } else if d == 2 {
        0x784736
    } else if d == 3 {
        BLACK
    } else {
        FIELD
    };
    if d >= 4 {
        c = match k {
            Coil => {
                let bands = (a + b) % 5;
                if a < 3 || b < 3 {
                    if a.min(b) == 0 {
                        BRASS
                    } else if a.min(b) == 2 {
                        INK
                    } else {
                        COPPER
                    }
                } else if a + b <= 15 {
                    match bands {
                        0 => INK,
                        1 => 0x814337,
                        2 => 0xffba70,
                        _ => COPPER,
                    }
                } else {
                    0x174349
                }
            }
            Tap => {
                if a < 3 && b < 8 {
                    BLACK
                } else if a < 5 && b < 10 {
                    rim
                } else if top && a < 9 && b <= 2 {
                    0x99392a
                } else if a > 6 && b < 8 {
                    if y < 16 { 0xfbd87a } else { 0xf2f9d1 }
                } else {
                    wood
                }
            }
            Tread => {
                if top {
                    if a > 9 || b > 9 {
                        INK
                    } else if ((a + b) % 4) < 2 {
                        0xcf9150
                    } else {
                        0x995233
                    }
                } else if y < 8 {
                    rim
                } else if (y - 7) % 5 == 0 {
                    BLACK
                } else if a < 9 {
                    0x567b68
                } else {
                    wood
                }
            }
            Rotor => {
                if radius > 117 {
                    INK
                } else if radius > 92 {
                    rim
                } else if (a == 0 || b == 0 || a == b) && radius >= 46 {
                    0x3e463f
                } else if radius < 8 {
                    COPPER
                } else if !top && ((x == 15 || x == 16) && y < 16 || y - 16 == x - 16 && x > 15) {
                    INK
                } else if radius >= 77 {
                    0xd4a15e
                } else {
                    0xffe7b5
                }
            }
            Pipe => {
                if top {
                    let r = ((x - 8).rem_euclid(8) - 4).pow(2) + ((y - 8).rem_euclid(8) - 4).pow(2);
                    if r < 6 {
                        BLACK
                    } else if r < 13 {
                        rim
                    } else {
                        0x344c49
                    }
                } else if b == 9 {
                    0x31535a
                } else if y > 11 - (x / 4) % 4 * 2 {
                    match x % 6 {
                        0 => INK,
                        1 => 0x87513d,
                        2 => COPPER,
                        3 => 0xffdc98,
                        _ => 0xbe753b,
                    }
                } else {
                    0x174349
                }
            }
            Lens | LensOn => {
                let lit = k == LensOn;
                if radius > 122 {
                    INK
                } else if radius > 94 {
                    rim
                } else if radius > 81 {
                    INK
                } else if radius < 12 || x + y == 24 {
                    if lit { 0xfffce4 } else { 0x9fe0ca }
                } else if radius <= 55 {
                    if lit { 0xffcf5a } else { 0x408889 }
                } else if lit {
                    0xff8238
                } else {
                    0x245564
                }
            }
            Iris | IrisOpen => {
                if a == 10 || a == 7 {
                    rim
                } else if a == 9 {
                    INK
                } else if ((x + y) % 8 == 0) || ((x - y) % 8 == 0) {
                    0x80a890
                } else if a + b == 6 || a + b == 5 {
                    BRASS
                } else if a + b < 5 {
                    0x973b35
                } else {
                    FIELD
                }
            }
            Chute => {
                if top {
                    if a > 9 || b > 9 {
                        wood
                    } else if (x + y) % 5 == 0 {
                        0x456668
                    } else {
                        INK
                    }
                } else if b == 8 || b == 9 {
                    rim
                } else if b >= 10 {
                    wood
                } else if a + b <= 3 {
                    BRASS
                } else if a + b < 7 {
                    COPPER
                } else if a + b == 7 {
                    BLACK
                } else if a == 9 || a == 10 {
                    BRASS
                } else if b == 0 {
                    INK
                } else if (x + 2 * y) % 7 < 2 {
                    0x28606a
                } else {
                    FIELD
                }
            }
            Picker => {
                let leaf = (a - 4).pow(2) + (y - 12).pow(2);
                let berry = (a - 3).pow(2) + (y - 19).pow(2);
                if berry < 12 {
                    if x % 6 == 1 && y < 19 {
                        0xffd697
                    } else {
                        0xf7544b
                    }
                } else if leaf < 10 && (a + y) % 8 != 0 {
                    0x98c95d
                } else if a == 0 && b < 7 {
                    BRASS
                } else if radius < 84 {
                    INK
                } else if radius < 107 {
                    rim
                } else {
                    wood
                }
            }
            _ => INK,
        };
    }
    if u == 3 && v == 3 {
        c = 0xffe5a5;
    }
    if k == Coil && a.min(b) < 2 {
        c = if a.min(b) == 0 { BRASS } else { COPPER };
    }
    if k == Coil && radius <= 14 {
        c = if radius > 6 { 0xed8647 } else { 0x4c9692 };
    }
    let shade_face = if top { 1. } else { 1.04 - y as f32 * 0.0037 };
    shade(c, shade_face + grain * 0.061)
}

pub fn pixel(k: Kind, top: bool, x: i32, y: i32) -> [u8; 4] {
    inks::carve(k, top, x, y, false)
}
fn joinery(k: Kind, top: bool, x: i32, y: i32) -> [u8; 4] {
    let c;
    let mut b = 1.;
    match k {
        Bench => {
            // End-grain jig, marine enamel legs and three brass dog holes.
            let d = x.min(31 - x);
            let e = y.min(31 - y);
            c = if top {
                if d.min(e) < 2 {
                    0x4b3329
                } else if d.min(e) < 4 {
                    0xc98d52
                } else if d < 6 && (y - 7).rem_euclid(8) < 2 {
                    0xffd06a
                } else if y == 9 || y == 21 || x == 10 || x == 20 {
                    0x5b3931
                } else if y == 10 || y == 22 || x == 11 || x == 21 {
                    0xffcd86
                } else if d == 8 && e == 7 {
                    0x71322b
                } else {
                    0xc88b53
                }
            } else if y < 2 || y == 6 || y == 29 {
                0x442d28
            } else if y < 6 {
                if x % 9 == 0 { 0x995834 } else { 0xd19457 }
            } else if d < 6 {
                if d < 1 || d == 5 {
                    0x233d40
                } else if (9..12).contains(&y) || y > 25 {
                    0xb97f42
                } else {
                    0x357672
                }
            } else if y < 15 {
                if (13..=18).contains(&x) && (9..=11).contains(&y) {
                    0xf7bd53
                } else {
                    0x8e4a31
                }
            } else if !(18..25).contains(&y) {
                0x985e3b
            } else if (x + 2 * y) % 13 < 5 {
                0xa1684a
            } else {
                0x3e2d29
            };
        }
        Bunk => {
            // Alternating twill blanket; ecru bolster and a hand-pieced sun
            // over the crossed lashings of the travelling chest.
            let (dx, dy) = ((x - 16).abs(), (y - 19).abs());
            let edge = x.min(31 - x);
            c = if top {
                if edge < 2 || !(1..31).contains(&y) {
                    0x573136
                } else if y <= 8 {
                    if edge < 4 || y == 8 || y == 2 {
                        0xe7bd85
                    } else if matches!(x, 6 | 25) {
                        0xc28454
                    } else {
                        0xffe6bc
                    }
                } else if (10..=12).contains(&y) || y == 28 {
                    if (x + y) % 4 == 0 { 0xfbd476 } else { 0xd47e40 }
                } else if dx + dy < 6 {
                    0xffd686
                } else if (dx + dy == 7 || y == 19 || x == 16) && dx.max(dy) <= 8 {
                    0xf09f51
                } else if edge < 5 || y > 28 {
                    0x903737
                } else if (x + y) % 4 < 2 {
                    0xb64838
                } else {
                    0xcd5b41
                }
            } else if edge < 2 || y == 31 {
                0x482b32
            } else if y <= 8 {
                if matches!(x, 6 | 24) || y == 5 {
                    0xe7a352
                } else if y == 7 || (x + y) % 5 == 0 {
                    0x9c3732
                } else {
                    0xc7573a
                }
            } else if (5..=7).contains(&x) || (24..=26).contains(&x) {
                if matches!(y, 11 | 25) {
                    0xf7c66c
                } else {
                    0x31535a
                }
            } else if dx + dy < 4 {
                0xe9a64a
            } else if dx + dy == 4 || y % 5 == 4 {
                0x523534
            } else if y % 5 == 0 {
                0x9c5839
            } else {
                0x724033
            };
            if (x + y) % 2 == 0 {
                b *= 0.96;
            }
        }
        _ => unreachable!("no joinery for this material"),
    }
    shade(c, b)
}

pub fn create_array(
    gpu: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::TextureView, wgpu::TextureView) {
    let mut level = Vec::<[u8; 4]>::with_capacity((EDGE * EDGE * LAYERS) as usize);
    for top in [false, true] {
        for &k in ALL {
            if top && !has_lid(k) {
                continue;
            }
            for y in 0..EDGE as i32 {
                for x in 0..EDGE as i32 {
                    level.push(pixel(k, top, x, y));
                }
            }
        }
    }
    for &(k, top) in SUPPLEMENTS {
        for y in 0..EDGE as i32 {
            for x in 0..EDGE as i32 {
                level.push(inks::carve(k, top, x, y, true))
            }
        }
    }
    for k in QUARTETS {
        for plate in 2..4 {
            for y in 0..EDGE as i32 {
                for x in 0..EDGE as i32 {
                    level.push(shade(inks::shelf(k, x / 2, y / 2, plate), 1.));
                }
            }
        }
    }
    debug_assert_eq!(level.len(), (EDGE * EDGE * LAYERS) as usize);

    let mut pressed = Vec::with_capacity(level.len() / 4);
    let design = ALL
        .iter()
        .copied()
        .map(|k| (k, false))
        .chain(
            ALL.iter()
                .copied()
                .filter(|&k| has_lid(k))
                .map(|k| (k, true)),
        )
        .chain(SUPPLEMENTS.iter().copied())
        .chain(QUARTETS.into_iter().flat_map(|k| [(k, false); 2]));
    for ((k, top), layer) in design.zip(level.as_chunks::<{ (EDGE * EDGE) as usize }>().0) {
        grain::relief(k, top, layer, &mut pressed);
    }
    assert_eq!(pressed.len(), level.len() / 4);
    (
        publish(gpu, queue, level, false),
        publish(gpu, queue, pressed, true),
    )
}

fn publish(
    gpu: &wgpu::Device,
    queue: &wgpu::Queue,
    mut level: Vec<[u8; 4]>,
    pressed: bool,
) -> wgpu::TextureView {
    use wgpu::*;
    let (edge, mips) = if pressed {
        (EDGE / 2, MIPS - 1)
    } else {
        (EDGE, MIPS)
    };
    let tex = gpu.create_texture(&TextureDescriptor {
        label: Some(if pressed {
            "Pressed material slopes"
        } else {
            "Cairncurrent hand-cut material library"
        }),
        size: Extent3d {
            width: edge,
            height: edge,
            depth_or_array_layers: LAYERS,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for mip in 0..mips {
        let d = edge >> mip;
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &tex,
                mip_level: mip,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            bytemuck::cast_slice(&level),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * d),
                rows_per_image: Some(d),
            },
            Extent3d {
                width: d,
                height: d,
                depth_or_array_layers: LAYERS,
            },
        );
        if d == 1 {
            break;
        }
        let mut next = Vec::with_capacity(level.len() / 4);
        for l in 0..LAYERS {
            for y in 0..d / 2 {
                for x in 0..d / 2 {
                    let at = |u: u32, v: u32| level[((l * d + y * 2 + v) * d + x * 2 + u) as usize];
                    if pressed {
                        // Direction, polish and rim are independent channels.
                        let four = [at(0, 0), at(1, 0), at(1, 1), at(0, 1)];
                        next.push(std::array::from_fn(|i| {
                            ((four.iter().map(|p| u16::from(p[i])).sum::<u16>() + 2) / 4) as u8
                        }));
                        continue;
                    }
                    let mut c = [0u32; 4];
                    for px in [at(0, 0), at(1, 0), at(1, 1), at(0, 1)] {
                        for i in 0..3 {
                            c[i] += px[i] as u32 * px[3] as u32;
                        }
                        c[3] += px[3] as u32;
                    }
                    next.push([
                        (c[0] / c[3].max(1)) as u8,
                        (c[1] / c[3].max(1)) as u8,
                        (c[2] / c[3].max(1)) as u8,
                        (c[3] / 4) as u8,
                    ]);
                }
            }
        }
        level = next;
    }
    tex.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}
