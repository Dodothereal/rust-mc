//! The expedition's hand-built landmarks. Every write is clipped to the
//! receiving chunk: loading neighboring chunks in the opposite order never
//! changes a bridge, an aqueduct or a single mineral.
use crate::{
    catalogue::Kind::{self, *},
    terrain::{BASE, Chunk, GATE, Realm, SIDE, bits, unit},
};
use glam::{IVec3, ivec3};

impl Realm {
    pub const fn bell(self) -> IVec3 {
        match self {
            Self::Sound => GATE,
            Self::Hollow => ivec3(-23, 10, -33),
            Self::Orchard => ivec3(26, 22, -33),
        }
    }
    pub const fn landmark(self) -> &'static str {
        match self {
            Self::Sound => "The castaway's yard",
            Self::Hollow => "The sunken choir",
            Self::Orchard => "The windmill garden",
        }
    }
}
impl Chunk {
    // Do not turn the launch decorations into free ore. Decorative light
    // remains mineable as a building material. Genuine deposits still occur
    // out in the wild, not only along the authored routes.
    fn trim_landing_gems(&mut self, realm: Realm) {
        if realm == Realm::Sound {
            return;
        }
        let (raw, cut) = if realm == Realm::Hollow {
            (Glint, SeaGlass)
        } else {
            (Pearl, MilkGlass)
        };
        for x in self.key.x * SIDE..(self.key.x + 1) * SIDE {
            for z in self.key.y * SIDE..(self.key.y + 1) * SIDE {
                if !(-43..=43).contains(&x) || !(-43..=43).contains(&z) || x * x + z * z >= 44 * 44
                {
                    continue;
                }
                for y in 0..=70 {
                    if self.at(x, y, z) == raw {
                        self.set(x, y, z, cut)
                    }
                }
            }
        }
    }
    pub(super) fn surveyed_landmarks(&mut self, realm: Realm, seed: u32) {
        match realm {
            Realm::Sound => self.castaway(seed),
            Realm::Hollow => self.choir(seed),
            Realm::Orchard => self.orchard(seed),
        }
    }
    fn castaway(&mut self, seed: u32) {
        self.anchors(Realm::Sound, seed);
        // Keep the salvage yard out of the crowns of the old landing trees.
        for x in -8..=-3 {
            for z in 0..=5 {
                for y in 18..=25 {
                    self.set(x, y, z, Air);
                }
            }
        }
        self.set(1, 15, 1, Loam);
        self.set(1, 16, 1, Air);
        self.set(2, 15, 0, Turf);
        self.set(2, 16, 0, Bush);
        // A storm-torn skiff, ribs still visible in the chalk margin. This
        // is the timber for an empty-handed start, not a prepared tool kit.
        for x in -7..=-2 {
            for z in 0..=4 {
                for y in 16..=17 {
                    self.set(x, y, z, Air);
                }
                if z >= 3 && x <= -4 {
                    self.set(x, 15, z, Shingle);
                }
            }
        }
        for x in -7..=-4 {
            self.set(x, 16, 2, Cedar);
            self.set(x, 16, 4, Cedar);
            self.set(x, 16, 3, Boards);
            if x % 2 == 0 {
                self.set(x, 17, 4, Green);
            }
        }
        self.set(-7, 17, 3, Cedar);
        for y in 18..=21 {
            self.set(-7, y, 3, Cedar);
        }
        for dx in 1..=3 {
            self.set(-7 + dx, 21, 3, if dx == 1 { Indigo } else { Sail });
        }
        self.set(-6, 20, 3, Sail);
        self.set(-6, 19, 3, Sail);
        self.set(-5, 20, 3, Indigo);
        self.set(-3, 16, 2, Rush);
        self.set(-3, 16, 3, Rush);
        self.set(-3, 16, 4, Rush);
        self.set(-6, 16, 1, Poppy);
        self.set(-5, 16, 0, Fern);
        // Low limestone face, two accessible courses and a drift of scree.
        for x in -9..=-2 {
            for z in -5..=-1 {
                for y in 16..=18 {
                    self.set(x, y, z, Air);
                }
                if z <= -4 && x <= -3 {
                    self.set(x, 16, z, Limestone);
                    if x <= -4 || z == -5 {
                        self.set(x, 17, z, Limestone);
                    }
                    if z == -5 && x < -5 {
                        self.set(x, 18, z, Shingle);
                    }
                }
            }
        }
        for x in -7..=-4 {
            self.set(x, 18, -4, if x % 2 == 0 { Flax } else { Fern });
        }
        // Four amber seams cut across the dune, enough to light camp, fire
        // a kiln, tune the bell and still bring a voice back to the spindle.
        for z in -3..=1 {
            for x in 3..=7 {
                for y in 16..=17 {
                    self.set(x, y, z, Air);
                }
            }
            self.set(6, 16, z, if z == 1 { Ochre } else { Amber });
            self.set(7, 16, z, if z % 2 == 0 { Ochre } else { Limestone });
        }
        self.set(5, 16, -1, Rush);
        self.set(6, 17, -3, Flax);
    }
    fn aisle(&mut self, x: i32, y: i32, z: i32, k: Kind, base: Kind, clear: i32) {
        for h in y + 1..=y + clear {
            self.set(x, h, z, Air);
        }
        for h in y - 2..y {
            self.set(x, h, z, base);
        }
        self.set(x, y, z, k);
    }
    fn choir(&mut self, seed: u32) {
        // A flooded nave cut through the rock. A striped stair descends the
        // near bank, crosses a cut and emerges beneath the broken vault.
        for x in self.key.x * SIDE..(self.key.x + 1) * SIDE {
            for z in self.key.y * SIDE..(self.key.y + 1) * SIDE {
                let east = (x + 12) as f32 / 23.;
                let north = (z + 17) as f32 / 32.;
                let d = east * east + north * north;
                if d >= 1.13 {
                    continue;
                }
                let f = unit(x.div_euclid(3), z.div_euclid(3), seed ^ 123);
                let limit = if d > 0.88 {
                    (28. - (d - 0.88) * 73. + f * 5.) as i32
                } else {
                    (33. + f * 6.) as i32
                };
                let shelf = if d < 0.7 {
                    2
                } else {
                    (2. + (d - 0.7) * 31. + f * 4.) as i32
                };
                for y in shelf + 1..=limit {
                    self.set(x, y, z, if y <= 4 { Tide } else { Air });
                }
                for y in shelf - 3..shelf {
                    self.set(x, y, z, Basalt);
                }
                self.set(x, shelf, z, if f < 0.18 { Fossil } else { Velvet });
                if f > 0.72 && shelf > 4 && limit > shelf + 1 {
                    self.set(x, shelf + 1, z, Glowcap);
                }
                if d < 0.88 {
                    for y in limit + 1..=43 {
                        self.set(x, y, z, Basalt);
                    }
                    if bits(x, z, seed ^ 43).is_multiple_of(9) {
                        for dy in 0..(2 + (f * 7.) as i32) {
                            self.set(x, limit - dy, z, if dy == 0 { Fossil } else { Basalt });
                        }
                    }
                }
            }
        }
        for (x, z, h) in [(0, 4, 15), (-14, -9, 11), (-14, -29, 9), (-23, -30, 9)] {
            let r = if x == -23 { 8 } else { 5 };
            for dx in -r..=r {
                for dz in -r..=r {
                    let d = dx * dx + dz * dz;
                    if d <= r * r {
                        let cap = if d >= (r - 1) * (r - 1) {
                            Fossil
                        } else if (dx + dz) % 5 == 0 {
                            Basalt
                        } else {
                            Velvet
                        };
                        self.aisle(x + dx, h, z + dz, cap, Basalt, 11);
                    }
                }
            }
        }
        // The seven masonry ribs are independently visible through the lake.
        for (i, &z) in [5, 0, -6, -12, -18, -24, -30, -36, -42].iter().enumerate() {
            let crown = 24 + (i % 3) as i32;
            for x in -29..=2 {
                let d = (x + 13i32).abs();
                let a = crown - (d * d / 27);
                for dz in [0, -1] {
                    if d >= 14 {
                        for y in 2..=a + 3 {
                            let cap = if y % 6 == 0 {
                                Fossil
                            } else if y == 7 || y == 16 {
                                Green
                            } else {
                                Basalt
                            };
                            self.set(x, y, z + dz, cap);
                        }
                    }
                    if d < 16 {
                        for y in a..=a + 1 {
                            self.set(x, y, z + dz, if d % 4 == 0 { Fossil } else { Basalt });
                        }
                        if d == 0 || d == 9 {
                            let drop = 1 + ((i * 3) % 4) as i32;
                            for n in 1..=drop {
                                self.set(
                                    x,
                                    a - n,
                                    z + dz,
                                    if n == drop { SeaGlass } else { Green },
                                );
                            }
                        }
                    }
                }
            }
        }
        // Landing and bridge: three changes of bearing, six metres of fall.
        for z in -9..=7i32 {
            let y = 15 - (((-z).max(0) + 1) / 4).min(2);
            for x in -2..=2i32 {
                self.aisle(
                    x,
                    y,
                    z,
                    if x.abs() == 2 { Basalt } else { Fossil },
                    Basalt,
                    6,
                );
                if x == 2 && z % 4 == 0 {
                    self.set(x, y + 1, z, Green);
                    self.set(x, y + 2, z, SeaGlass);
                }
            }
        }
        for x in -14..=0i32 {
            let y = 13 - (((-x - 1).max(0)) / 5).min(2);
            for z in -11..=-7 {
                self.aisle(x, y, z, if z == -9 { Slate } else { Fossil }, Basalt, 6);
                if !(-16..=-12).contains(&x) && x <= -3 && (z == -11 || z == -7) {
                    self.set(x, y + 1, z, if x % 4 == 0 { SeaGlass } else { Green });
                }
            }
        }
        for z in -29..=-9i32 {
            let y = 11 - ((-z - 9) / 7).min(2);
            for x in -16..=-12 {
                self.aisle(x, y, z, if x == -14 { Slate } else { Fossil }, Basalt, 7);
                if x != -14 && x % 2 == 0 && (-26..=-12).contains(&z) {
                    self.set(x, y + 1, z, if z % 3 == 0 { SeaGlass } else { Green });
                    if z % 3 == 0 {
                        for h in 4..y - 2 {
                            self.set(x, h, z, Basalt);
                        }
                    }
                }
            }
        }
        for x in -23..=-14i32 {
            for z in -30..=-28 {
                self.aisle(x, 9, z, if z == -29 { Slate } else { Fossil }, Basalt, 7);
            }
        }
        for (x, z, y, h) in [
            (-5, 1, 6, 9),
            (-7, -5, 7, 10),
            (-23, -15, 6, 10),
            (-21, -22, 5, 8),
            (-7, -18, 6, 7),
            (-8, -28, 5, 10),
            (-3, -34, 5, 13),
            (-22, -42, 7, 10),
        ] {
            for j in 3..y {
                self.set(x, j, z, Fossil);
            }
            self.plant(
                x,
                y,
                z,
                h,
                if x % 2 == 0 { Coral } else { Cap },
                bits(x, z, seed),
            );
        }
        // Three bronze organ pipes surround a low fork-shaped resonator.
        let IVec3 { x, y, z } = Realm::Hollow.bell();
        for n in -5..=5i32 {
            let i = n.abs();
            let top = if i < 2 { 2 } else { 12 - (i - 2) * 2 };
            for h in 0..=top {
                self.set(
                    x + n,
                    y + h,
                    z - 1,
                    if h == top || h == 2 || h == 5 {
                        Green
                    } else if i % 2 == 0 {
                        Basalt
                    } else {
                        Fossil
                    },
                );
            }
            if i >= 2 {
                self.set(x + n, y + top, z, SeaGlass);
                self.set(x + n, y + 1, z, Glowcap);
            }
        }
        for n in -2..=2 {
            self.set(x + n, y, z, Slate);
        }
        self.set(x, y + 1, z, Beacon);
        for (u, v) in [(-26, -29), (-27, -29), (-26, -30), (-27, -30)] {
            for h in 10..=10 + (bits(u, v, seed) % 3) as i32 {
                self.set(u, h, v, Glint);
            }
        }
        for u in [-21, -20] {
            self.set(u, 10, -31, Vein);
            self.set(u, 11, -31, Vein);
        }
        for (u, v) in [
            (-20, -28),
            (-24, -27),
            (-25, -26),
            (-19, -34),
            (-1, 6),
            (-2, 3),
            (-1, -6),
        ] {
            self.set(u, if u < -5 { 10 } else { 16 }, v, Glowcap);
        }
        self.trim_landing_gems(Realm::Hollow);
        self.set(-26, 10, -29, Glint);
        self.set(-26, 11, -29, Glint);
        self.set(-26, 10, -30, Glint);
        self.set(-26, 11, -30, Glint);
        self.set(-27, 12, -30, Glint);
    }
    /// A six-cell tear is wider than a running jump. In the first survey
    /// the "net" was just one step below the walk; keep that version intact
    /// only when importing those actual saves. The lower deck is soft cloth.
    pub(super) fn repair_span(&mut self) {
        for x in 18..=23i32 {
            for z in -21..=-13 {
                for y in 13..=35 {
                    self.set(x, y, z, Air);
                }
                if (-18..=-16).contains(&z) {
                    self.set(x, 17, z, Sail);
                    if z != -17 && x % 2 == 0 {
                        self.set(x, 16, z, Indigo);
                    }
                }
            }
        }
        // A visible zig-zag on the *departure* side only. A fallen player
        // does not need to dismantle scenery or call Recall to climb out.
        for (x, z, h) in [(18, -15, 18), (17, -15, 19), (17, -14, 20), (16, -14, 20)] {
            for y in h + 1..=h + 5 {
                self.set(x, y, z, Air);
            }
            self.set(x, h, z, Saffron);
            self.set(x, h - 1, z, Cedar);
        }
        // A coarse stitch marks both ends; there is no invisible collision.
        for x in [17, 24] {
            for y in 17..=20 {
                self.set(x, y, -17, if y % 2 == 0 { Boards } else { Cedar });
            }
            for z in [-16, -18] {
                self.set(x, 22, z, Green);
                self.set(x, 23, z, MilkGlass);
                for y in 17..=20 {
                    self.set(x, y, z, if y == 17 { Saffron } else { Cedar });
                }
            }
        }
    }
    fn orchard(&mut self, seed: u32) {
        // Three pear-shaped islands, with hand-cut undercuts so dawn is
        // visible between the roots. A stair climbs east, a broken sail
        // bridge swings north, then the path reaches the clock garden.
        for x in self.key.x * SIDE..(self.key.x + 1) * SIDE {
            for z in self.key.y * SIDE..(self.key.y + 1) * SIDE {
                if !(-12..=41).contains(&x) || !(-47..=14).contains(&z) {
                    continue;
                }
                let f = unit(x.div_euclid(2), z.div_euclid(2), seed ^ 309);
                let mut patch = None;
                for (u, v, r, h) in [
                    (0, 2, 10, 15),
                    (14, -11, 6, 19),
                    (26, -31, 10, 21),
                    (-5, -28, 5, 24),
                    (36, -9, 4, 19),
                ] {
                    let dx = (x - u) as f32;
                    let dz = (z - v) as f32;
                    let shore = r as f32 - (dx * dx + dz * dz * 0.79).sqrt() + f * 1.6;
                    if shore > 0. {
                        patch = Some((h, shore));
                    }
                }
                for y in BASE..=52 {
                    self.set(x, y, z, Air);
                }
                if let Some((h, depth)) = patch {
                    let base = h - (2. + depth * 0.93 + f * 3.1) as i32;
                    for y in base..h {
                        self.set(
                            x,
                            y,
                            z,
                            if y < h - 3 && (x + y + z) % 8 == 0 {
                                Fossil
                            } else if y == h - 1 {
                                Loam
                            } else {
                                Cloud
                            },
                        );
                    }
                    self.set(x, h, z, if f < 0.24 { Turf } else { Frost });
                    if depth < 2.5 && f > 0.71 {
                        for i in 1..=4 + (bits(x, z, seed) % 7) as i32 {
                            self.set(
                                x,
                                base - i,
                                z,
                                if i % 3 == 0 { MilkGlass } else { Starleaf },
                            );
                        }
                    }
                    let sprig = match bits(x, z, seed ^ 506) % 10 {
                        1 => Flax,
                        2 => Poppy,
                        3 => Fern,
                        4 => Rush,
                        5 => Bush,
                        _ => Air,
                    };
                    self.set(x, h + 1, z, sprig);
                }
            }
        }
        // Cascades of flowers and spectral pears; multiple heights expose
        // the islands rather than filling the horizon with a wall of leaves.
        for (x, z, h, t, leaf) in [
            (-6, 3, 16, 8, Blossom),
            (-7, -3, 16, 10, Starleaf),
            (7, 5, 16, 7, Starleaf),
            (3, -8, 16, 6, Blossom),
            (11, -13, 20, 7, Blossom),
            (18, -10, 20, 6, Starleaf),
            (21, -25, 22, 10, Blossom),
            (31, -27, 22, 7, Starleaf),
            (19, -33, 22, 10, Blossom),
            (33, -35, 22, 11, Starleaf),
            (-5, -28, 25, 11, Blossom),
            (36, -9, 20, 7, Starleaf),
        ] {
            self.plant(x, h, z, t, leaf, bits(x, z, seed ^ 603));
        }
        // The circular face of the old star clock. Insets are glass,
        // concentric hoops are chalk and patinated copper.
        for dx in -11..=11i32 {
            for dy in -11..=11i32 {
                let d = dx * dx + dy * dy;
                let tick = (dx == 0 || dy == 0 || dx.abs() == dy.abs()) && (52..=116).contains(&d);
                let k = if tick {
                    MilkGlass
                } else if (88..=111).contains(&d) {
                    Green
                } else if (66..=78).contains(&d) {
                    Cloud
                } else {
                    continue;
                };
                self.set(26 + dx, 31 + dy, -38, k);
                self.set(26 + dx, 31 + dy, -39, k);
            }
        }
        for n in -6..=5i32 {
            self.set(26 + n, 31 + n / 2, -38, Tile);
            self.set(26 - n / 3, 31 + n, -39, Green);
        }
        self.set(26, 31, -37, MilkGlass);
        // Each landing is an explicit column slice. The tests walk uphill
        // using the same Space jumps available to a player.
        for z in -4..=6 {
            for x in -1..=1 {
                self.aisle(x, 15, z, if x == 0 { Ivory } else { Frost }, Cloud, 5);
            }
        }
        for x in 0..=14i32 {
            let y = 15 + (x / 4).min(3);
            for z in -5..=-3 {
                self.aisle(x, y, z, if z == -4 { Ivory } else { Cloud }, Ivory, 6);
            }
            if x % 4 == 2 {
                for z in [-6, -2] {
                    self.set(x, y, z, Green);
                    self.set(x, y + 1, z, MilkGlass);
                }
            }
        }
        for z in -17..=-4i32 {
            let y = 18 + ((-z - 4) / 4).min(3);
            for x in 13..=15 {
                self.aisle(x, y, z, if x == 14 { Ivory } else { Cloud }, Ivory, 6);
            }
            if z % 3 == 0 {
                for x in [12, 16] {
                    self.set(x, y, z, Green);
                    self.set(x, y + 1, z, Saffron);
                }
            }
        }
        for x in 14..=26i32 {
            for z in -18..=-16 {
                let holes = x == 18 || x == 19;
                let top = if holes { 20 } else { 21 };
                for y in 8..=34 {
                    self.set(x, y, z, Air);
                }
                if !holes {
                    self.set(x, top, z, if z == -17 { Ivory } else { Boards });
                } else if z == -17 {
                    self.set(x, top, z, Sail);
                }
                if !holes && z != -17 {
                    self.set(x, top - 1, z, Cedar);
                }
                if z != -17 && x >= 16 && !holes {
                    self.set(x, 22, z, if x % 3 != 0 { Green } else { MilkGlass });
                }
            }
        }
        for z in -33..=-17i32 {
            for x in 25..=27 {
                self.aisle(x, 21, z, if x == 26 { Ivory } else { Cloud }, Cloud, 5);
            }
        }
        for x in [-2, 2, 8, 12, 16, 22, 31] {
            let (z, y) = if x <= 8 {
                (1, 16)
            } else if x <= 16 {
                (-15, 20)
            } else {
                (-29, 22)
            };
            for h in y..y + 8 {
                self.set(x, h, z, Birch);
            }
            self.set(x, y + 8, z, MilkGlass);
            for (dx, h, k) in [
                (1, 7, Saffron),
                (2, 7, Saffron),
                (3, 7, Sail),
                (1, 6, Saffron),
                (2, 6, Sail),
                (1, 5, Sail),
            ] {
                self.set(x + dx, y + h, z, k);
            }
        }
        // Raised orchard pavilion: four chalk feet, forked eaves and one
        // free-hanging brass resonator. No reused stone gateway silhouette.
        let IVec3 { x, y, z } = Realm::Orchard.bell();
        for dx in [-3, 3] {
            for dz in [-2, 1] {
                for h in 0..=4 {
                    self.set(
                        x + dx,
                        y + h,
                        z + dz,
                        if h % 4 == 0 { Green } else { Birch },
                    );
                }
                self.set(x + dx, y + 5, z + dz, MilkGlass);
            }
        }
        for i in -5..=5i32 {
            for j in -3..=2i32 {
                let height = 5 + ((i.abs() - 1).max(0) / 2);
                self.set(
                    x + i,
                    y + height,
                    z + j,
                    if i.abs() == 5 || j == -3 || j == 2 {
                        Green
                    } else if i.abs() % 2 == 1 {
                        Saffron
                    } else {
                        Sail
                    },
                );
            }
        }
        for h in 2..=4 {
            self.set(x, y + h, z, Green);
        }
        self.set(x, y + 1, z, Beacon);
        for u in 28..=29 {
            for v in -31..=-29 {
                self.set(u, 22, v, MilkGlass);
            }
        }
        self.trim_landing_gems(Realm::Orchard);
        for (u, v, h) in [(28, -30, 22), (28, -30, 23), (29, -31, 22), (28, -29, 22)] {
            self.set(u, h, v, Pearl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{SEED, key, key_at};
    use crate::{catalogue::Kind::Boards, pack::Stack, sim::Game, terrain::Edition};
    use glam::{IVec2, Vec3, vec3};
    use winit::keyboard::KeyCode::*;
    fn crossing(x: f32) -> Game {
        let mut g = Game::new(SEED, false);
        g.world.cross(Realm::Orchard, IVec2::ZERO);
        g.player.p = vec3(x, 22.001, -16.5);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.floor = true;
        g
    }
    #[test]
    fn lower_sail_is_not_a_free_walk_or_a_running_jump() {
        let mut g = crossing(17.42);
        for sprint in [false, true] {
            for jump in [0, 5, 10, 14, 18, 24, 80] {
                g.player = Default::default();
                g.player.p = vec3(15.15, 22.001, -16.5);
                g.player.floor = true;
                g.player.yaw = std::f32::consts::FRAC_PI_2;
                g.keys = Default::default();
                g.press(KeyW, true);
                if sprint {
                    g.press(ControlLeft, true)
                }
                for frame in 0..103 {
                    if frame == jump {
                        g.press(Space, true);
                    }
                    g.tick(1. / 30.);
                    assert!(g.player.p.x < 24., "{sprint} {jump} {:?}", g.player.p);
                }
                assert!(
                    g.player.p.y >= 17.99 && g.player.p.y < 20.,
                    "{sprint} {jump} {:?}",
                    g.player.p
                );
                assert_eq!(g.player.health, 20.);
                assert!(g.pack.slots.iter().all(|s| s.empty()));
            }
        }
    }
    #[test]
    fn repair_is_possible_from_the_edge_with_only_six_planks() {
        let mut g = crossing(17.5);
        g.player.yaw = -std::f32::consts::FRAC_PI_2;
        g.pack.add(Stack::new(Boards, 6));
        g.press(ShiftLeft, true);
        for x in 18..=23i32 {
            g.press(KeyS, true);
            for _ in 0..25 {
                g.tick(1. / 30.);
            }
            g.press(KeyS, false);
            for _ in 0..8 {
                g.tick(1. / 30.);
            }
            let at = x as f32;
            assert!(
                g.player.p.y >= 21.995 && g.player.p.x > at && g.player.p.x < at + 0.3,
                "{:?}",
                g.player.p
            );
            g.player.face(Vec3::new(at - 0.01, 21.5, -16.5));
            g.tick(1. / 30.);
            g.click(false, true);
            g.click(false, false);
            assert_eq!(g.world.get(ivec3(x, 21, -17)), Boards, "{x} {:?}", g.focus);
        }
        assert_eq!(g.pack.count(Boards), 0);
        g.press(ShiftLeft, false);
        g.press(KeyS, true);
        for _ in 0..20 {
            g.tick(1. / 30.);
        }
        assert!(g.player.p.x > 24. && g.player.p.y >= 21.995);
    }
    #[test]
    fn a_missed_jump_has_a_walkable_escape_to_the_near_bank() {
        let mut g = crossing(18.5);
        g.player.p.y = 18.001;
        g.tick(1.0 / 30.);
        for (x, z, h) in [
            (18, -15, 19),
            (17, -15, 20),
            (17, -14, 21),
            (16, -14, 21),
            (15, -14, 21),
            (15, -16, 22),
            (15, -17, 22),
        ] {
            let at = vec3(x as f32 + 0.5, h as f32, z as f32 + 0.5);
            g.player.face(at);
            g.press(KeyW, true);
            if g.player.p.y < at.y - 0.1 {
                g.press(Space, true);
            }
            for _ in 0..31 {
                let v = at - g.player.p;
                if v.x * v.x + v.z * v.z < 0.19 * 0.19
                    || g.player.vel.dot(v * vec3(1., 0., 1.)) < -0.01
                {
                    g.press(KeyW, false);
                }
                g.tick(1. / 30.);
                g.press(Space, false);
            }
            g.press(KeyW, false);
            assert!(g.player.p.distance(at) < 0.5, "{at:?} {:?}", g.player.p);
        }
        assert_eq!(g.player.health, 20.);
        assert!(g.pack.slots.iter().all(|s| s.empty()));
    }
    #[test]
    fn previous_survey_keeps_its_original_deck_and_net() {
        let k = key(18, -17);
        let past = Chunk::for_chart(k, Realm::Orchard, SEED, Edition::Survey);
        let present = Chunk::generate(k, Realm::Orchard, SEED);
        assert_eq!(past.at(18, 20, -17), Sail);
        assert_eq!(past.at(22, 21, -17), Ivory);
        assert_eq!(present.at(18, 20, -17), Air);
        assert_eq!(present.at(22, 21, -17), Air);
        assert_eq!(present.at(22, 17, -17), Sail);
    }
    #[test]
    fn three_landings_have_distinct_routes_and_natural_targets() {
        for seed in [SEED, 1, u32::MAX] {
            for realm in Realm::all() {
                let gate = realm.bell();
                assert_eq!(
                    Chunk::generate(key_at(gate), realm, seed).at(gate.x, gate.y + 1, gate.z),
                    Beacon
                );
                if realm != Realm::Sound {
                    assert!(gate.as_vec3().length() > 35.);
                    assert_ne!(
                        Chunk::generate(key_at(GATE), realm, seed).at(GATE.x, GATE.y + 1, GATE.z),
                        Beacon
                    );
                    let c = Chunk::generate(key(6, -1), realm, seed);
                    assert_ne!(c.at(6, 16, -1), realm.gem());
                }
            }
            for (realm, x, y, z, k) in [
                (Realm::Sound, -4, 16, 2, Cedar),
                (Realm::Sound, -5, 16, -4, Limestone),
                (Realm::Hollow, -26, 10, -29, Glint),
                (Realm::Hollow, -21, 10, -31, Vein),
                (Realm::Orchard, 28, 22, -30, Pearl),
                (Realm::Orchard, 18, 17, -17, Sail),
                (Realm::Orchard, 23, 21, -17, Air),
                (Realm::Orchard, 19, 21, -17, Air),
            ] {
                assert_eq!(Chunk::generate(key(x, z), realm, seed).at(x, y, z), k)
            }
        }
    }
}
