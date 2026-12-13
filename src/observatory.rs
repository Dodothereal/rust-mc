//! The only new terrain in this edition is local to the selected sector.
//! Columns, beds and landmarks all derive from the same **integer** frame.
//! The seam of the two axes runs straight through the pier and north sight.
use super::*;
use crate::soundings::{ARCHES, LENSES, SITES};

pub(super) fn coast(x: i32, z: i32, seed: u32) -> i32 {
    let a = x as f32;
    let b = z as f32;
    let chisel = noise(a * 0.113, b * 0.117, seed ^ 291);
    let wave = noise(a * 0.043, b * 0.036, seed ^ 37);
    let sea = -5. + chisel * 4.5 + wave * 2.7;
    // Basalt needles and pink flowering shelves around the basin.
    let mut land = sea;
    for (cx, cz, r, h) in [
        (-33., 41., 14., 21.),
        (34., 50., 19., 24.),
        (25., 22., 11., 18.),
        (-24., 18., 11., 16.),
        (-36., 1., 14., 22.),
        (36., 0., 16., 24.),
        (-57., -34., 17., 31.),
        (57., -35., 17., 29.),
        (-19., -62., 19., 32.),
        (16., -59., 12., 24.),
        (0., -71., 19., 35.),
        (-65., 42., 24., 34.),
        (72., -2., 22., 38.),
        (70., 48., 18., 30.),
        (-67., -3., 24., 32.),
        (0., 86., 27., 21.),
        (-44., 83., 20., 28.),
    ] {
        let d = ((a - cx) * (a - cx) + (b - cz) * (b - cz)).sqrt() / r;
        let f = smooth((1.1 + (wave - 0.5) * 0.43 + (chisel - 0.5) * 0.16 - d) * 1.87);
        land = land.max(sea + f * (h + chisel * 4. + wave * 3. - d * 8.));
    }
    for p in LENSES {
        let dx = a - p.x as f32;
        let dz = b - p.z as f32;
        let d = (dx * dx + dz * dz).sqrt();
        land = land.max(7. - d * 0.45 + wave * 2.1 - smooth((d - 6.) * 0.31) * 12.);
    }
    // A broad island underneath the two elevated observation terraces.
    let outside = ((a.abs() - 21.).max(0.).powi(2) + ((b + 11.).abs() - 4.).max(0.).powi(2)).sqrt();
    land = land.max(6. + chisel * 1.6 - outside * 0.6 - smooth((outside - 4.) * 0.25) * 8.);
    // The safe approach is tidal, not sand. A channel never depends on seed.
    if x.abs() <= 13 && (5..=72).contains(&z) {
        land = sea;
    }
    land.round() as i32
}
fn steps(z: i32) -> i32 {
    match z {
        5..=10 => 4,
        -3..=4 => 5,
        -5..=-4 => 6,
        -7..=-6 => 7,
        _ => 8,
    }
}
/// Returns the dressed surface, if this cell belongs to the built terrace.
pub fn paving(x: i32, z: i32) -> Option<(i32, Kind)> {
    let ax = x.abs();
    let pier = (-9..=10).contains(&z) && ax <= if z > 3 { 3 } else { 4 };
    let terrace = (-14..=-8).contains(&z) && ax <= 21 && ax + (z + 11).abs() <= 23;
    if !pier && !terrace {
        return None;
    }
    let y = steps(z);
    let mut k = if z > 4 {
        Boards
    } else if (x == 0 && z >= -12) || z == -11 {
        Ivory
    } else if z == -14 || (z == -8 && ax > 4) || ax == 21 {
        Green
    } else if (x + z).rem_euclid(5) == 0 {
        Masonry
    } else {
        Limestone
    };
    if ax == 3 && z > 4 {
        k = Green;
    }
    if ax == 4 && (-7..=4).contains(&z) {
        k = Tile;
    }
    for (i, p) in SITES.iter().enumerate() {
        let dx = (x - p.x).abs();
        let dz = (z - p.z).abs();
        if y != p.y {
            continue;
        }
        k = match (dx, dz) {
            (0, 0) => [Amber, Glint, Pearl][i],
            (1, 0) | (0, 1) | (1, 1) => Green,
            (2, 1) | (1, 2) => Tile,
            (2, 0) | (0, 2) => MilkGlass,
            _ => k,
        };
    }
    Some((y, k))
}
fn made(x: i32, z: i32) -> bool {
    LENSES
        .iter()
        .any(|p| (x - p.x).abs() <= 6 && (z - p.z).abs() <= 6)
        || ARCHES
            .iter()
            .any(|&(u, v)| (x - u).abs() <= 12 && (z - v).abs() <= 6)
        || x.abs() < 26 && (-19..=12).contains(&z)
}
impl Chunk {
    pub(super) fn far_isle(&mut self, origin: IVec3, seed: u32) {
        let x0 = self.key.x * SIDE - origin.x;
        let z0 = self.key.y * SIDE - origin.z;
        if x0 > 131 || x0 + SIDE < -131 || z0 > 131 || z0 + SIDE < -131 {
            return;
        }
        for z in z0..z0 + SIDE {
            for x in x0..x0 + SIDE {
                let r = ((x * x + z * z) as f32).sqrt();
                if r > 130. {
                    continue;
                }
                let (u, v) = (origin.x + x, origin.z + z);
                let salt = bits(x, z, seed ^ 83);
                let h = coast(x, z, seed);
                let hill = if r > 90. {
                    let old = sample(u, v, Realm::Sound, seed).h;
                    mix(h as f32, old as f32, smooth((r - 90.) / 40.)).round() as i32
                } else {
                    h
                };
                let finish = paving(x, z);
                let y = finish.map_or(hill, |a| a.0);
                let rock = if y < 6 {
                    if salt.is_multiple_of(11) {
                        Shingle
                    } else {
                        Sand
                    }
                } else if y > 27 {
                    Frost
                } else if salt % 8 < 3 {
                    Turf
                } else {
                    Sward
                };
                let col = Self::index(u, BASE, v);
                let column = &mut self.cells[col..col + (TOP - BASE) as usize];
                for h in -11..TOP {
                    column[(h - BASE) as usize] = if h > y {
                        if h <= WATER { Tide } else { Air }
                    } else if h == y {
                        finish.map_or(rock, |a| a.1)
                    } else if finish.is_some() && h >= 0 {
                        if h == y - 1 || h == WATER {
                            Green
                        } else if (x + z).rem_euclid(3) == 0 {
                            Masonry
                        } else {
                            Tile
                        }
                    } else if h == y - 1 && y >= 6 {
                        Loam
                    } else if (h + z.div_euclid(6)).rem_euclid(7) <= 1 {
                        Slate
                    } else if h > 11 {
                        Ochre
                    } else if h % 3 == 0 {
                        Basalt
                    } else {
                        Limestone
                    };
                }
                if (6..32).contains(&y) && !made(x, z) {
                    let sprig = match salt % 16 {
                        0..=2 => Flax,
                        3..=5 => Poppy,
                        6..=8 => Fern,
                        9..=10 => Rush,
                        11 => Bush,
                        _ => Air,
                    };
                    self.set(u, y + 1, v, sprig);
                }
            }
        }
        // Every chunk repeats just its narrow tree halo, not the whole wood.
        for wz in (z0 - 5).div_euclid(7)..=(z0 + SIDE + 4).div_euclid(7) {
            for wx in (x0 - 5).div_euclid(7)..=(x0 + SIDE + 4).div_euclid(7) {
                let s = bits(wx, wz, seed ^ 991);
                let x = wx * 7 + (s % 6) as i32;
                let z = wz * 7 + ((s >> 7) % 6) as i32;
                if x * x + z * z > 84 * 84 || made(x, z) {
                    continue;
                }
                let h = coast(x, z, seed);
                if !(7..=30).contains(&h) {
                    continue;
                }
                let bloom = match s % 7 {
                    0..=2 => Blossom,
                    3..=4 => Starleaf,
                    5 => Leaves,
                    _ => Needles,
                };
                self.plant(
                    origin.x + x,
                    h + 1,
                    origin.z + z,
                    5 + ((s >> 15) % 6) as i32,
                    bloom,
                    s,
                );
            }
        }
        if x0 > 48 || x0 + SIDE < -48 || z0 > 52 || z0 + SIDE < -48 {
            return;
        }
        let mut set = |x: i32, y: i32, z: i32, k: Kind| self.set(origin.x + x, y, origin.z + z, k);
        // Two aquamarine arches. The gaps are real: insufficient mast
        // clearance bumps the stone rather than teleporting the hull.
        for (i, (cx, z)) in ARCHES.into_iter().enumerate() {
            let enamel = if i == 0 { Indigo } else { Tile };
            for d in -9i32..=9 {
                let a = d.abs();
                let h = 17 - (a * a) / 13;
                for layer in -1i32..=1 {
                    if a >= 7 {
                        for y in -6..=h {
                            set(
                                cx + d,
                                y,
                                z + layer,
                                match y {
                                    4 | 6 | 10 => Green,
                                    7 | 8 if d.abs() == 8 => enamel,
                                    9 if a == 8 => Lamp,
                                    _ => Masonry,
                                },
                            );
                        }
                    }
                    set(
                        cx + d,
                        h,
                        z + layer,
                        if layer == 0 { enamel } else { Ivory },
                    );
                    set(cx + d, h + 1, z + layer, Green);
                    if a <= 6 && a % 3 == 0 && layer == 0 {
                        set(cx + d, h - 1, z, Lamp);
                    }
                }
                if d % 3 == 0 {
                    set(cx + d, h + 2, z, Amber);
                }
            }
            for side in [-1, 1] {
                for j in 0..5 {
                    set(cx + side * 9, 13 + j, z, Cedar);
                    for i in 1..=3 - j / 2 {
                        set(
                            cx + side * (9 + i),
                            13 + j,
                            z,
                            if j == 2 { Sail } else { enamel },
                        );
                    }
                }
            }
        }
        for d in [-1, 1] {
            for z in [10, 6, 3, -2, -6] {
                let x = if z > 4 { 3 } else { 4 };
                let h = steps(z);
                set(x * d, h + 1, z, Green);
                set(x * d, h + 2, z, Lamp);
            }
            for x in [5, 10, 14, 21] {
                for z in [-8, -14] {
                    set(x * d, 9, z, Green);
                    set(x * d, 10, z, Lamp);
                }
            }
            for x in [7, 12, 16, 19] {
                for z in [-7, -15] {
                    set(x * d, 8, z, Sward);
                    set(x * d, 9, z, if x == 16 { Flax } else { Poppy });
                }
            }
            // Short galleries of saffron silk and dark structural spars.
            for x in [22, 26] {
                for z in [-14, -8] {
                    // Cantilever the inner corner over the optical track.
                    if x == 22 && z == -14 {
                        continue;
                    }
                    for y in 1..=15 {
                        set(x * d, y, z, if y % 4 == 0 { Green } else { Ivory });
                    }
                    set(x * d, 13, z + d, Lamp);
                }
            }
            for x in 21..=27 {
                let h = 16 - (x - 24i32).abs() / 2;
                for z in -15..=-7 {
                    set(x * d, h, z, if (z + 15) % 3 == 1 { Sail } else { Saffron });
                }
            }
        }
        // Three survey towers support freestanding, sightable prisms.
        for (i, lens) in LENSES.iter().enumerate() {
            let trim = [Tile, Indigo, Brick][i];
            for dy in 0..lens.y - 5 {
                let r: i32 = if dy < 8 {
                    3
                } else if dy < lens.y - 8 {
                    2
                } else {
                    1
                };
                for dx in -r..=r {
                    for dz in -r..=r {
                        if dx.abs() + dz.abs() > r * 2 - 1 {
                            continue;
                        }
                        let k = if dy % 5 == 1 {
                            Green
                        } else if dx == 0 || dz == 0 {
                            trim
                        } else {
                            Ivory
                        };
                        set(lens.x + dx, dy, lens.z + dz, k);
                    }
                }
            }
            let y = lens.y - 5;
            for x in -2..=2 {
                for z in -2..=2 {
                    set(lens.x + x, y, lens.z + z, Green);
                }
            }
            for side in [-1, 1] {
                for dx in [-2, 2] {
                    set(lens.x + dx, y + 1, lens.z + side * 2, Lamp);
                }
            }
            set(lens.x, y + 1, lens.z, trim);
            set(lens.x, y + 2, lens.z, MilkGlass);
            set(lens.x, lens.y, lens.z, [Amber, Glint, Pearl][i]);
        }
    }
}
