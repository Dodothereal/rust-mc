//! Hand-laid public rooms of the Outer Ports. Coordinates are measured
//! from the walking surface; +v is the traveller's approach. No loot
//! grants, fake actors or geometry that exists only in a renderer.
use super::*;
use std::ops::RangeInclusive as Span;

impl Draft {
    fn post(&mut self, u: i32, v: i32, ys: Span<i32>, k: Kind) {
        for y in ys {
            self.set(u, y, v, k);
        }
    }
    fn bar(&mut self, xs: Span<i32>, y: i32, v: i32, k: Kind) {
        for u in xs {
            self.set(u, y, v, k);
        }
    }
    fn run(&mut self, u: i32, y: i32, zs: Span<i32>, k: Kind) {
        for v in zs {
            self.set(u, y, v, k);
        }
    }
    fn floor(&mut self, xs: Span<i32>, zs: Span<i32>, y: i32, k: Kind) {
        for v in zs {
            self.bar(xs.clone(), y, v, k);
        }
    }
    fn stripe(&self, palette: [Kind; 4]) -> Kind {
        palette[self.style as usize]
    }
    fn lantern(&mut self, u: i32, v: i32, h: i32, post: Kind, glass: Kind) {
        self.post(u, v, 1..=h - 1, post);
        self.set(u, h, v, glass);
        self.set(u, h + 1, v, BrassPlate);
    }
    fn bunting(&mut self, u: i32, v: i32, h: i32, sign: i32, cloth: Kind) {
        self.post(u, v, h..=h + 5, Juniper);
        self.set(u, h + 6, v, BrassPlate);
        for x in 1..=5 {
            let at = u + sign * x;
            let col = if x == 1 || x == 4 { Sail } else { cloth };
            let tip = h + 5 - (x + 1) / 4;
            self.post(at, v, tip - 1..=tip, col);
            if x < 4 {
                self.set(at, tip - 2, v, if x == 2 { Ikat } else { col });
            }
        }
    }
    fn planter(&mut self, u: i32, v: i32, pot: Kind, leaf: Kind) {
        self.set(u, 1, v, pot);
        self.set(u, 2, v, leaf);
    }
    /// Two-wide open-riser stairs. Cut through the top deck as well as
    /// any bracing, leaving three cells overhead for active jumping.
    fn stair(&mut self, x: i32, start: i32, deck: i32, plank: Kind) {
        for h in 1..=deck {
            for u in x..=x + 1 {
                let v = start - h + 1;
                self.post(u, v, h + 1..=h + 3, Air);
                self.set(u, h, v, plank);
                self.set(u, h - 1, v, Juniper);
            }
        }
    }
    fn gable(&mut self, u: i32, zs: Span<i32>, radius: i32, eave: i32, roof: Kind, stucco: Kind) {
        let front = *zs.end();
        let back = *zs.start();
        for x in -radius..=radius {
            let rise = radius - x.abs();
            let y = eave + rise;
            for v in [front, back] {
                if rise > 0 {
                    self.post(u + x, v, eave..=y - 1, stucco);
                    self.set(u + x, y - 1, v, Juniper);
                }
                // Each house has an attic light, with a much larger
                // wind rose and a pair of pierced louvers at the works.
                if x == 0 {
                    self.set(u, eave + 1, v, CobaltRose);
                    self.set(u, eave + 2, v, PearlShade);
                    self.set(u, eave, v, Juniper);
                }
                if radius >= 8 {
                    if x.abs() == 4 {
                        self.post(u + x, v, eave..=eave + 2, Juniper);
                        self.set(u + x, eave + 1, v, TimberFrame);
                    }
                    if x.abs() <= 2 {
                        for i in -2..=2_i32 {
                            let d = x.abs() + i.abs();
                            if d <= 2 {
                                let motif = match d {
                                    0 => CompassInlay,
                                    1 => PearlShade,
                                    _ if x == 0 || i == 0 => BrassPlate,
                                    _ => Juniper,
                                };
                                self.set(u + x, eave + 3 + i, v, motif);
                            }
                        }
                    }
                } else if x.abs() == 2 {
                    self.set(u + x, eave, v, TimberFrame);
                    self.set(u + x, eave + 1, v, Juniper);
                }
            }
            self.run(
                u + x,
                y,
                back - 1..=front + 1,
                if x == 0 { BrassPlate } else { roof },
            );
            for v in [front + 1, back - 1] {
                self.set(u + x, y, v, if x == 0 { PearlShade } else { Decking });
            }
        }
    }
    fn hydrant(&mut self, u: i32, v: i32, fill: Kind, surround: Kind) {
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.set(
                    u + dx,
                    1,
                    v + dz,
                    if dx == 0 && dz == 0 { fill } else { surround },
                );
            }
        }
    }
    pub(super) fn house(&mut self, port: Port) {
        let pavement = match port {
            Mill => SaltAshlar,
            Row => RoseBond,
            Foundry => HarborStone,
            Baths => Celadon,
            Archive => BlackBrick,
            Loft => Decking,
        };
        let trim = match port {
            Mill => LagoonScale,
            Row => Madder,
            Foundry => BrassPlate,
            Baths => CobaltRose,
            Archive => Ikat,
            Loft => JadeLoom,
        };
        // The middle island is hand-laid; the graded apron beyond this
        // footprint is generated from the local geology of each chart.
        for u in -16..=16_i32 {
            for v in -16..=EXTENT {
                let (x, z) = (u.abs(), v.abs());
                let border = match port {
                    Mill => x <= 14 && z <= 13,
                    Row => x <= 13 && z <= 13 && x + z <= 24,
                    Foundry => x + z <= 22 && x <= 14 && z <= 13,
                    Baths => u * u + (v + 1) * (v + 1) <= 14 * 14,
                    Archive => x.max(z) <= 13 && x + z <= 20,
                    Loft => x <= 13 && z <= 12 && x + z <= 21,
                };
                if !border && !(x <= 3 && v >= 3) {
                    continue;
                }
                let shore = if x == 0 && (v == 13 || v == 20) {
                    CompassInlay
                } else if x == 3 && v >= 10 {
                    trim
                } else if port == Row && x <= 1 {
                    Herringbone
                } else if port == Baths && (x + z) % 6 == 0 {
                    CobaltRose
                } else if port == Archive && (x == 8 || z == 9) {
                    BrassPlate
                } else if port == Loft && (v % 4 == 0 || x == 3) {
                    Juniper
                } else if x >= 4 && bits(u, v, 77 + self.style as u32).is_multiple_of(31) {
                    match port {
                        Mill => ShellRender,
                        Row => DuneRender,
                        Foundry => BlackBrick,
                        Baths => SaltAshlar,
                        Archive => HarborStone,
                        Loft => Ivory,
                    }
                } else {
                    pavement
                };
                self.set(u, -1, v, if port == Loft { Birch } else { Masonry });
                self.set(u, 0, v, shore);
                self.set(u, 1, v, Air);
            }
        }
        // A shared civic mark, with the colour of the trade along the kerb.
        for side in [-1, 1] {
            self.lantern(
                side * 3,
                16,
                3,
                if port == Loft { Birch } else { HarborStone },
                if matches!(port, Archive | Baths) {
                    BlueShade
                } else {
                    PearlShade
                },
            );
            self.set(side * 3, 2, 16, trim);
        }
        match port {
            Mill => self.tideworks(),
            Row => self.dyers(),
            Foundry => self.foundry(),
            Baths => self.baths(),
            Archive => self.archive(),
            Loft => self.loft(),
        }
    }

    /// Saltworks. The wheel is a double hooped timber cage on an axle over
    /// a real brine race. The sea-facing mill has a stair into the drying
    /// loft, and the press room provides a working kiln, not a painted icon.
    fn tideworks(&mut self) {
        let roof = self.stripe([LagoonScale, LagoonScale, SlateScale, FiredScale]);
        let canvas = self.stripe([JadeLoom, Madder, Indigo, Saffron]);
        for x in 5..=12 {
            for z in -13..=13 {
                let rim = x == 5 || x == 12 || z == -13 || z == 13;
                self.set(x, -2, z, HarborStone);
                self.set(
                    x,
                    -1,
                    z,
                    if rim || (x + z) % 6 != 0 {
                        Celadon
                    } else {
                        BlueShade
                    },
                );
                self.set(x, 0, z, if rim { HarborStone } else { Tide });
            }
        }
        for z in [10, 11, -9, -10] {
            self.bar(4..=13, 1, z, Decking);
        }
        for x in [5, 12] {
            for z in [11, -10] {
                self.post(x, z, 1..=2, Juniper);
                self.set(x, 3, z, PearlShade);
            }
        }
        self.floor(-9..=4, -10..=3, 0, Herringbone);
        for x in -9..=4_i32 {
            for z in -10..=3 {
                if x != -9 && x != 4 && z != -10 && z != 3 {
                    continue;
                }
                let post = matches!(x, -9 | -6 | -2 | 2 | 4) && (z == 3 || z == -10)
                    || matches!(z, -10 | -7 | -3 | 0 | 3) && (x == -9 || x == 4);
                for y in 1..=8 {
                    if x.abs() <= 1 && (z == 3 || z == -10) && y <= 4 {
                        continue;
                    }
                    let face = if post || y == 5 || y == 8 {
                        Juniper
                    } else if y == 1 {
                        HarborStone
                    } else if y == 2 || y == 3 || y == 7 {
                        Bellglass
                    } else if y == 6 {
                        TimberFrame
                    } else {
                        ShellRender
                    };
                    self.set(x, y, z, face);
                }
            }
        }
        self.gable(-2, -10..=3, 8, 9, roof, ShellRender);
        for z in [-9, -5, 0, 3] {
            self.bar(-9..=4, 8, z, Juniper);
            self.set(-2, 7, z, PearlShade);
        }
        self.floor(-8..=3, -9..=-4, 5, Decking);
        self.stair(-7, 1, 5, Decking);
        for x in -4..=3 {
            self.set(x, 6, -4, Juniper);
        }
        for (x, z) in [(-7, -8), (-1, -6), (1, -7), (3, -7)] {
            self.set(x, 6, z, RopeBale);
            if z == -7 {
                self.set(x, 7, z, RushMat);
            }
        }
        self.set(-3, 6, -8, Store);
        self.set(-3, 6, -9, Lamp);
        self.set(2, 1, -1, Hearth);
        self.set(3, 1, -1, RivetedIron);
        self.post(3, -1, 2..=10, BlackBrick);
        self.set(-3, 1, 0, Store);
        self.set(3, 1, 1, BrassPlate);
        for x in -3..=3 {
            self.run(x, 5, 4..=5, if x % 2 == 0 { canvas } else { Sail });
            self.set(x, 4, 6, if x % 2 == 0 { canvas } else { Sail });
        }
        for x in [-3, 3] {
            self.post(x, 6, 1..=4, Juniper);
            self.set(x, 3, 6, PearlShade);
        }
        // A square watch lantern with corbelled ledges, corner muntins,
        // reflecting belt courses, a hipped cap and a wind pennant.
        let h = 14 + self.style;
        for y in 1..=h + 8 {
            let width = if y <= h - 2 {
                2
            } else if y <= h {
                3
            } else if y <= h + 3 {
                2
            } else {
                h + 8 - y
            };
            for a in -width..=width {
                for b in -width..=width {
                    if a.abs().max(b.abs()) != width && y < h + 4 {
                        continue;
                    }
                    let k = if y > h + 3 {
                        roof
                    } else if y > h {
                        if a.abs() == 2 && b.abs() == 2 {
                            Juniper
                        } else {
                            PearlShade
                        }
                    } else if y == h || y == h - 1 || y % 5 == 1 {
                        HarborStone
                    } else if a.abs() == 2 && b.abs() == 2 {
                        SaltAshlar
                    } else if a == 0 && y % 5 == 3 {
                        CobaltRose
                    } else {
                        ShellRender
                    };
                    self.set(-10 + a, y, -5 + b, k);
                }
            }
        }
        // The watch room is reached from the drying loft, not by
        // punching through the tower. A turn has eight treads so each
        // riser leaves headroom both up and down the winding stair.
        self.floor(-11..=-8, -6..=-4, 5, Decking);
        self.post(-8, -5, 6..=8, Air);
        self.post(-10, -5, 6..=h, Juniper);
        for x in -1..=1 {
            for z in -1..=1 {
                if x != 0 || z != 0 {
                    self.post(-10 + x, -5 + z, 6..=h + 3, Air);
                }
            }
        }
        let turn = [
            (1, 0),
            (1, -1),
            (0, -1),
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ];
        for y in 6..=h {
            let (dx, dz) = turn[((y - 5) % 8) as usize];
            self.set(-10 + dx, y, -5 + dz, Decking);
            self.set(-10 + dx, y - 1, -5 + dz, TimberFrame);
        }
        self.set(-10, h, -5, CompassInlay);
        for side in [-1, 1] {
            for n in -1..=1 {
                for (u, v) in [(2 * side, n), (n, 2 * side)] {
                    self.set(-10 + u, h, -5 + v, BrassPlate);
                    for y in h + 1..=h + 2 {
                        self.set(-10 + u, y, -5 + v, Bellglass);
                    }
                }
            }
            for y in (8..h - 2).step_by(4) {
                self.set(-10, y, -5 + 2 * side, PearlShade);
                self.set(-10 + 2 * side, y + 1, -5, BlueShade);
            }
        }
        self.bunting(-10, -5, h + 8, 1, canvas);
        // Curved paddle assembly. Slats attach both hoops to the central
        // spindle. Bracing is independent of the on-foot canal crossings.
        for z in [2, 6] {
            for x in [6, 11] {
                self.post(x, z, 0..=6, HarborStone);
            }
            self.bar(6..=11, 6, z, Juniper);
            self.set(8, 6, z, BrassPlate);
        }
        for x in -5..=5_i32 {
            for y in -5..=5_i32 {
                let r = x * x + y * y;
                let arm = x == 0 || y == 0 || x.abs() == y.abs();
                if (19..=29).contains(&r) {
                    self.run(
                        x + 8,
                        y + 6,
                        3..=5,
                        if arm || r >= 26 { BrassPlate } else { Juniper },
                    );
                } else if arm && r < 19 {
                    for z in [3, 5] {
                        self.set(x + 8, y + 6, z, Decking);
                    }
                }
            }
        }
        self.run(8, 6, -4..=7, RivetedIron);
        self.set(8, 6, 7, CompassInlay);
        self.post(8, -4, 1..=5, Juniper);
        self.bar(4..=8, 6, -4, BrassPlate);
        for z in [7, 10] {
            self.hydrant(-8, z, SaltAshlar, Celadon);
        }
        for (x, z) in [(-11, 5), (-12, 6), (-6, 11), (-5, 11)] {
            self.set(x, 1, z, RopeBale);
        }
        for x in [-4, 4] {
            self.planter(x, 9, CobaltRose, Flax);
        }
        // The small eastern table holds a sample tray from each salt pan.
        for u in [-9, -7] {
            self.set(u, 2, 7, RushMat);
            self.set(u, 2, 10, ShellRender);
        }
        for u in -12..=-10 {
            self.set(u, 1, 1, Decking);
            self.set(u, 2, 1, if u == -11 { Celadon } else { RopeBale });
        }
        self.set(-11, 3, 1, Fern);
    }

    /// Dyer's Row. A pair of independently entered timber houses leave an
    /// open, sunlit lane. The arcade is a workshop; both upper floors are
    /// accessible behind the stalls without digging through a side wall.
    fn dyers(&mut self) {
        for side in [-1, 1] {
            let cx = side * 8;
            let dye = if side < 0 {
                self.stripe([Madder, Saffron, Ikat, Indigo])
            } else {
                self.stripe([JadeLoom, Indigo, JadeLoom, Madder])
            };
            let plaster = if side < 0 { ShellRender } else { DuneRender };
            let roof = if side < 0 { FiredScale } else { SlateScale };
            let end = if side < 0 { 8 } else { 6 + self.style };
            let eave = if side < 0 { 11 } else { 10 + self.style % 2 };
            self.floor(cx - 3..=cx + 3, -9..=end, 0, Herringbone);
            self.floor(cx - 4..=cx + 4, -10..=end + 1, 5, Juniper);
            self.floor(cx - 3..=cx + 3, -9..=end, 5, Decking);
            for z in -9..=end {
                for x in cx - 3..=cx + 3 {
                    let outer = x == cx + 3 * side;
                    let face = z == end || z == -9;
                    let corner = (x - cx).abs() == 3;
                    let stud = corner && (face || (z + 9) % 4 == 0) || face && x == cx;
                    if !face && !corner {
                        continue;
                    }
                    for y in 1..eave {
                        if y == 5 || (y < 5 && !outer && !face && !stud) {
                            continue;
                        }
                        if y <= 3 && face && x == cx - side {
                            continue;
                        }
                        let k = if stud || y == eave - 1 {
                            Juniper
                        } else if y == 6 {
                            TimberFrame
                        } else if matches!(y, 2 | 3 | 7 | 8) {
                            Bellglass
                        } else if y == 1 {
                            HarborStone
                        } else {
                            plaster
                        };
                        self.set(x, y, z, k);
                    }
                }
            }
            self.gable(cx, -9..=end, 5, eave, roof, plaster);
            self.stair(cx - 1, 4, 5, Decking);
            // Real balcony access from the upper room. Flowerboxes
            // and dye shutters leave the central sightline open.
            self.floor(cx - 2..=cx + 2, end + 1..=end + 2, 5, Decking);
            self.post(cx - side, end, 6..=8, Air);
            self.set(cx - side, 9, end, Juniper);
            for edge in [-2, 2] {
                self.set(cx + edge, 4, end + 1, TimberFrame);
                self.set(cx + edge, 6, end + 2, Marquetry);
                self.set(cx + edge, 7, end + 2, if edge == 2 { Poppy } else { Flax });
                self.set(cx + edge, 6, end + 1, Juniper);
                self.post(cx + edge, end, 7..=8, dye);
            }
            self.bar(cx - 1..=cx + 1, 6, end + 2, Juniper);
            self.set(cx, 6, end + 2, if side == 1 { CobaltRose } else { Ikat });
            self.bar(cx - 3..=cx + 3, 9, end + 1, Juniper);
            self.set(cx, 9, end + 1, PearlShade);
            for z in [-7, -4, 0, 4, end] {
                self.set(cx + 2 * side, 9, z, PearlShade);
                self.set(cx + 2 * side, 1, z, if z < 0 { RopeBale } else { RushMat });
            }
            self.set(cx, 6, -7, Store);
            self.set(cx + side, 6, -7, Bookcase);
            for z in -8..=end - 1 {
                let flap = if (z + 8) % 4 <= 1 { dye } else { Sail };
                self.set(4 * side, 5, z, flap);
                self.set(3 * side, 4, z, flap);
                self.set(2 * side, 4, z, flap);
                if (z + 8) % 4 == 0 {
                    self.post(2 * side, z, 1..=3, Juniper);
                    self.set(2 * side, 3, z, PearlShade);
                } else if (z + 8) % 4 == 1 {
                    self.set(2 * side, 3, z, flap);
                }
            }
            for z in [-6, -5, -3, -2, 1, 2, 5] {
                self.set(3 * side, 1, z, if z % 2 == 0 { dye } else { Ikat });
                if z % 3 == 0 {
                    self.set(3 * side, 2, z, RushMat);
                }
            }
            self.set(3 * side, 1, 3, if side == 1 { Loom } else { Store });
            self.hydrant(7 * side, 11, dye, Juniper);
            self.hydrant(11 * side, 10, Tide, Celadon);
            self.planter(4 * side, 10, Marquetry, Poppy);
            self.post(11 * side, -4, eave..=eave + 4, BlackBrick);
            self.set(11 * side, eave + 5, -4, BrassPlate);
        }
        // Drying sails cross the lane, but never block the eye line.
        for z in [-6, 0, 6] {
            for x in -5..=5_i32 {
                let sag = (x.abs() + 1) / 3;
                let k = if x % 2 == 0 {
                    Sail
                } else {
                    [Madder, Ikat, JadeLoom][((z + 6) / 6) as usize]
                };
                self.set(x, 7 + sag, z, k);
                if x % 2 != 0 {
                    self.set(x, 6 + sag, z, k);
                }
            }
        }
        for side in [-1, 1] {
            self.post(3 * side, -10, 1..=7, Juniper);
            self.set(3 * side, 5, -10, PearlShade);
            self.set(2 * side, 6, -10, TimberFrame);
        }
        self.bar(-3..=3, 7, -10, BrassPlate);
        self.bar(-4..=4, 8, -10, RushThatch);
        self.set(0, 6, -10, Ikat);
        self.set(0, 5, -10, PearlShade);
    }

    /// A bell foundry with two clinker stacks, arched chimneys, sawtooth
    /// northlights and a lifted bell. Its clapper is well above head height.
    fn foundry(&mut self) {
        self.floor(-10..=10, -10..=1, 0, BlackBrick);
        for x in -10..=10_i32 {
            for z in -10..=2 {
                if x.abs() != 10 && z != -10 {
                    continue;
                }
                for y in 1..=8 {
                    let k = if y == 1
                        || y == 8
                        || x % 5 == 0 && z == -10
                        || (z + 10) % 4 == 0 && x.abs() == 10
                    {
                        RivetedIron
                    } else if (4..=6).contains(&y) {
                        Bellglass
                    } else {
                        RoseBond
                    };
                    self.set(x, y, z, k);
                }
            }
            for z in -10..=1 {
                let offset = (z + 10) % 4;
                let y = 9 + offset;
                self.set(x, y, z, if offset == 3 { BrassPlate } else { FiredScale });
                if offset == 3 {
                    self.post(x, z, 9..=11, if x % 5 == 0 { Juniper } else { Bellglass });
                } else if x.abs() == 10 {
                    self.post(x, z, 8..=y - 1, BlackBrick);
                }
            }
        }
        for side in [-1, 1] {
            let cx = side * 9;
            let height = if side == 1 {
                19 + self.style
            } else {
                16 + (3 - self.style)
            };
            for y in 1..=height {
                let w: i32 = if y < 6 {
                    3
                } else if y < 13 || y >= height - 1 {
                    2
                } else {
                    1
                };
                for dx in -w..=w {
                    for dz in -w..=w {
                        let cross = dx.abs().max(dz.abs());
                        if cross != w || (w > 1 && dx.abs() + dz.abs() == 2 * w) {
                            continue;
                        }
                        let k = if y == height || y % 6 == 0 {
                            BlackBrick
                        } else if y == height - 1 || y == 5 || y == 11 {
                            BrassPlate
                        } else if y % 6 == 1 {
                            RivetedIron
                        } else {
                            Brick
                        };
                        self.set(cx + dx, y, -6 + dz, k);
                    }
                }
            }
            self.set(cx, 4, -3, Hearth);
            for (x, z) in [(6, 4), (6, 7), (9, 2)] {
                self.post(x * side, z, 1..=12, RivetedIron);
                for h in [1, 6, 11] {
                    self.set(x * side, h, z, BrassPlate);
                }
                self.set(x * side, 3, z, PearlShade);
            }
            self.run(6 * side, 12, 2..=7, BlackBrick);
            for n in 0..5 {
                self.set(side * (6 - n), 8 + n, 7, RivetedIron);
                self.set(side * (6 - n), 8 + n, 4, RivetedIron);
            }
            self.stair(if side < 0 { -7 } else { 6 }, 3, 6, Decking);
            self.floor(if side < 0 { -9..=-5 } else { 5..=9 }, -4..=-3, 6, Juniper);
            self.set(5 * side, 7, -4, Lamp);
            self.hydrant(9 * side, 9, PearlShade, BlackBrick);
            self.floor(
                if side < 0 { -5..=-3 } else { 3..=5 },
                -1..=0,
                1,
                RivetedIron,
            );
            self.set(3 * side, 1, 1, if side == 1 { Hearth } else { Store });
            self.set(4 * side, 2, 0, BrassPlate);
            self.set(5 * side, 2, 0, BlackBrick);
        }
        self.floor(-5..=5, -4..=-3, 6, Juniper);
        for x in -6..=6 {
            for z in [4, 7] {
                self.set(x, 12, z, Juniper);
                self.set(x, 13, z, if x % 3 == 0 { BrassPlate } else { RivetedIron });
            }
        }
        self.floor(-2..=2, 5..=6, 12, Juniper);
        self.run(0, 11, 5..=6, BlackBrick);
        // A rolled, hollow bell, hung from the front truss. The dark
        // throat and brass clapper read from the footpath below too.
        let glaze = self.stripe([LagoonScale, Tile, CobaltRose, Green]);
        for h in 5..=10 {
            let radius: i32 = match h {
                5 => 4,
                6 => 3,
                10 => 1,
                _ => 2,
            };
            for x in -radius..=radius {
                for z in -radius..=radius {
                    let d = x * x + z * z;
                    let limit = radius * radius + radius / 2;
                    if d <= limit && (h >= 9 || d > (radius - 1) * (radius - 1)) {
                        let k = if h == 7 {
                            glaze
                        } else if h == 9 && (x == 0 || z == 0) {
                            RivetedIron
                        } else {
                            BrassPlate
                        };
                        self.set(x, h, 5 + z, k);
                    }
                }
            }
            self.set(0, h, 5, BlackBrick);
        }
        self.set(0, 4, 5, PearlShade);
        self.set(0, 3, 5, BrassPlate);
        for side in [-1, 1] {
            // Flywheels flanking the casting pit; enamel belts carry
            // the colour through to the taller ventilator courses.
            for x in -2..=2_i32 {
                for y in -2..=2_i32 {
                    let d = x * x + y * y;
                    if (4..=5).contains(&d) || x == 0 || y == 0 {
                        let k = if d == 0 {
                            CompassInlay
                        } else if d >= 4 {
                            Juniper
                        } else {
                            glaze
                        };
                        self.set(7 * side + x, 8 + y, 8, k);
                    }
                }
            }
            self.bar(if side > 0 { 6..=9 } else { -9..=-6 }, 5, 8, HarborStone);
            self.post(9 * side, 8, 1..=4, RivetedIron);
            self.set(9 * side, 3, 8, PearlShade);
            self.set(7 * side, 8, 7, BrassPlate);
            self.set(6 * side, 9, 7, Juniper);
            self.set(side * 9, 11, -4, glaze);
            self.set(side * 9, 10, -4, PearlShade);
            self.set(side * 9, 9, -4, glaze);
        }
        for x in [-2, 2] {
            self.run(x, 0, -10..=10, BrassPlate);
        }
    }
}

impl Draft {
    /// An open oculus, four real portals and a shoulder-deep mineral pool.
    /// The stepping shelves are actual voxels, including the return steps.
    fn baths(&mut self) {
        let roof = self.stripe([LagoonScale, SlateScale, LagoonScale, CobaltRose]);
        let stone = self.stripe([SaltAshlar, ShellRender, Celadon, SaltAshlar]);
        let cz = -2;
        for x in -12..=12_i32 {
            for z in -12..=12_i32 {
                let r = x * x + z * z;
                let v = cz + z;
                let (small, large) = (x.abs().min(z.abs()), x.abs().max(z.abs()));
                if r <= 34 {
                    let shallows = if r > 24 {
                        1
                    } else if r > 12 {
                        2
                    } else {
                        3
                    };
                    self.set(
                        x,
                        -shallows,
                        v,
                        if small == 0 || large == small {
                            BlueShade
                        } else {
                            CobaltRose
                        },
                    );
                    self.post(x, v, 1 - shallows..=0, Tide);
                } else if r <= 48 {
                    self.set(x, 0, v, if small == 0 { CompassInlay } else { SaltAshlar });
                }
                if r > 145 {
                    continue;
                }
                let radius = (r as f32).sqrt();
                // Eight curved apertures on a common spring line.
                if (9.5..11.35).contains(&radius) {
                    let opening = if small <= 2 {
                        7 - small
                    } else if large - small <= 2 {
                        6 - (large - small) / 2
                    } else {
                        0
                    };
                    for y in opening + 1..=9 {
                        let k = if opening != 0 && y == opening + 1 {
                            CobaltRose
                        } else if y == 1 || y == 8 {
                            LagoonScale
                        } else if y == 7 {
                            BrassPlate
                        } else if y == 9 || small == 3 {
                            stone
                        } else if y == 4 && small == 4 {
                            BlueShade
                        } else {
                            Celadon
                        };
                        self.set(x, y, v, k);
                    }
                }
                if (2.8..=12.).contains(&radius) {
                    let dome = (144 - r).max(0) as f32;
                    let cap = 9 + (dome.sqrt() * 0.72).round() as i32;
                    let k = if radius < 3.8 {
                        BrassPlate
                    } else if small <= 1 || large - small == 0 {
                        Bellglass
                    } else if radius > 10.9 {
                        stone
                    } else if cap == 15 {
                        CobaltRose
                    } else {
                        roof
                    };
                    self.set(x, cap, v, k);
                    // The final rows of the sphere drop two or three
                    // blocks per step. Give the inner ribs a real return:
                    // a vertical slit is not the oculus.
                    if radius >= 9. {
                        let drop = (144. - (radius + 1.).powi(2)).max(0.).sqrt();
                        let sill = 9 + (drop * 0.72).round() as i32;
                        self.post(x, v, sill + 1..=cap - 1, k);
                    }
                    if radius > 10.4 {
                        self.post(
                            x,
                            v,
                            9..=cap - 1,
                            if small % 3 == 0 { BrassPlate } else { stone },
                        );
                    }
                }
                if (2.5..3.55).contains(&radius) {
                    self.set(x, 18, v, BrassPlate);
                    if small == 0 {
                        self.set(x, 19, v, PearlShade);
                    }
                }
            }
        }
        // Open bathing alcoves. A dry coffer and kiln flank the central
        // entrance; people can carry a tile from one side to the other.
        for sign in [-1, 1] {
            let u = sign * 9;
            self.floor(u - 2..=u + 2, 7..=11, 0, SaltAshlar);
            for dx in [-2, 2] {
                for z in [7, 11] {
                    self.post(u + dx, z, 1..=6, Celadon);
                    self.set(u + dx, 4, z, BlueShade);
                }
            }
            for i in 0..=3 {
                let r = 3 - i;
                self.floor(
                    u - r..=u + r,
                    9 - r..=9 + r,
                    6 + i,
                    if i == 0 { CobaltRose } else { roof },
                );
            }
            self.set(u, 10, 9, BrassPlate);
            self.set(u, 11, 9, BlueShade);
            for f in -1..=1 {
                self.set(u + f, 1, 8, RushMat);
                self.set(u + f, 1, 9, if f == 0 { Ikat } else { Sail });
            }
            self.set(3 * sign, 1, 5, if sign == 1 { Store } else { Hearth });
            self.planter(
                4 * sign,
                10,
                CobaltRose,
                if sign == 1 { Glowcap } else { Flax },
            );
            for z in [-6, -2, 2] {
                self.set(8 * sign, 0, z, BlueShade);
            }
            for z in [-9, 5] {
                self.post(4 * sign, z, 1..=5, HarborStone);
                self.set(4 * sign, 5, z, PearlShade);
                self.set(4 * sign, 6, z, BrassPlate);
            }
        }
        for u in [-3, 3] {
            self.run(u, 0, 9..=14, CobaltRose);
        }
        // Each submerged step has a riser, bearing and tread. No
        // unsupported surface floating above an inaccessible pocket.
        for n in 0..=2 {
            let at = cz + 5 - n;
            for x in -1..=1 {
                self.post(x, at, -3..=-n, if x == 0 { BlueShade } else { Celadon });
                self.post(x, at, 1 - n..=0, Tide);
            }
        }
        for side in [-1, 1] {
            for z in [-6, -2, 2] {
                self.set(
                    side * 7,
                    0,
                    z,
                    if z == -2 { CompassInlay } else { CobaltRose },
                );
            }
            // Low flower ledges along the colonnade soften the hard
            // pavement-to-dome edge at the side doors.
            for x in 6..=11 {
                let v = if x >= 10 { 13 } else { 14 };
                let x = x * side;
                self.set(x, -1, v, HarborStone);
                self.set(x, 0, v, Celadon);
                self.set(
                    x,
                    1,
                    v,
                    if x.abs() % 3 == 0 {
                        CobaltRose
                    } else {
                        SaltAshlar
                    },
                );
                if x.abs() % 3 == 0 {
                    self.set(x, 2, v, if x.abs() == 9 { Glowcap } else { Fern });
                }
            }
        }
    }

    /// The archive is a walk-in star atlas. Climb past the chart drawers
    /// into its open-ended reading gallery for a level view of the orrery.
    fn archive(&mut self) {
        let trim = self.stripe([LagoonScale, Marquetry, Celadon, Indigo]);
        self.floor(-9..=9, -9..=9, 0, Herringbone);
        for x in -10..=10_i32 {
            for z in -10..=8_i32 {
                if x.abs() != 10 && z != -10 {
                    continue;
                }
                for y in 1..=15 {
                    let rib = x.abs() == 10 && (z + 10) % 3 == 0 || z == -10 && (x + 10) % 4 == 0;
                    let k = if y == 1 || y == 7 || y == 14 {
                        BrassPlate
                    } else if rib {
                        HarborStone
                    } else if z == -10 && y > 5 {
                        SlateScale
                    } else if y == 6 || y == 13 {
                        Bellglass
                    } else {
                        Bookcase
                    };
                    self.set(x, y, z, k);
                }
            }
        }
        for side in [-1, 1] {
            let band = if side == 1 { 6..=9 } else { -9..=-6 };
            self.floor(band.clone(), -8..=8, 7, Marquetry);
            for z in [-7, -2, 3, 8] {
                let x = 6 * side;
                self.post(x, z, 1..=15, Juniper);
                for y in [2, 6, 9, 14] {
                    self.set(x, y, z, BrassPlate);
                }
                self.set(x - side, 5, z, BlueShade);
                self.set(x - side, 13, z, PearlShade);
                self.set(x - side, 6, z, trim);
                self.set(x - side, 14, z, trim);
            }
            for z in -7..=8 {
                self.set(
                    6 * side,
                    8,
                    z,
                    if z % 3 == 0 { BrassPlate } else { Juniper },
                );
            }
            self.stair(if side > 0 { 7 } else { -8 }, 6, 7, Decking);
            for x in [3, 4, 5] {
                self.set(side * x, 1, 4, Marquetry);
                self.set(side * x, 1, -2, Bookcase);
                self.set(side * x, 1, -5, RushMat);
            }
            self.set(3 * side, 1, 4, if side == 1 { Loom } else { Store });
            self.planter(3 * side, 10, Celadon, Glowcap);
            self.lantern(5 * side, 8, 7, HarborStone, PearlShade);
        }
        self.floor(-6..=6, 7..=8, 7, Marquetry);
        self.bar(-5..=5, 8, 7, Juniper);
        for x in [-5, -2, 2, 5] {
            self.set(x, 9, 7, PearlShade);
        }
        // A barrel of copper ribs and clear panes over the reading hall.
        for x in -11..=11_i32 {
            let height = 15 + ((121 - x * x) as f32).sqrt().round() as i32 / 2;
            for z in -11..=9 {
                let rib = (z + 11) % 5 == 0 || x.abs() == 11 || x == 0;
                self.set(
                    x,
                    height,
                    z,
                    if rib {
                        RivetedIron
                    } else if x.abs() >= 7 {
                        trim
                    } else {
                        Bellglass
                    },
                );
                if rib && z == 9 {
                    self.set(x, height - 1, z, BrassPlate);
                }
            }
        }
        // Seven fixed planets, diagonal inlay and a bright central disc.
        for u in -8..=8_i32 {
            for y in -8..=8_i32 {
                let r = u * u + y * y;
                let slit = (2 * y + u).abs();
                let tile = if (49..=65).contains(&r) {
                    Some(BrassPlate)
                } else if (20..=27).contains(&r) {
                    Some(trim)
                } else if r <= 5 {
                    Some(PearlShade)
                } else if r <= 64 && slit <= 1 {
                    Some(MilkGlass)
                } else if r < 49 && (u.abs() + y.abs()) % 5 == 1 && bits(u, y, 53) % 4 == 1 {
                    Some(BlueShade)
                } else {
                    None
                };
                if let Some(k) = tile {
                    self.set(u, 9 + y, -9, k);
                }
            }
        }
        for (u, y) in [
            (-7, 12),
            (-5, 4),
            (-4, 15),
            (3, 13),
            (6, 7),
            (4, 3),
            (1, 16),
        ] {
            self.set(u, y, -8, BlueShade);
        }
        self.bar(-9..=9, 17, -10, HarborStone);
        self.bar(-8..=8, 16, -10, SlateScale);
        // Rings continue onto the walked map. Smaller sighting mats
        // are intentionally off the centreline of the main hall.
        self.set(0, 0, 0, CompassInlay);
        for u in -4..=4_i32 {
            for v in -4..=4_i32 {
                let d = u * u + v * v;
                if (13..=18).contains(&d) {
                    self.set(
                        u,
                        0,
                        v,
                        if u == 0 || v == 0 {
                            BlueShade
                        } else {
                            BrassPlate
                        },
                    );
                } else if (1..=3).contains(&d) {
                    self.set(u, 0, v, if u == 0 || v == 0 { Marquetry } else { Juniper });
                }
            }
        }
        for sign in [-1, 1] {
            for (v, k) in [(-8, PearlShade), (-3, BlueShade), (2, PearlShade)] {
                let x = 4 * sign;
                self.post(x, v, 14..=19, RopeBale);
                self.set(x, 14, v, k);
                self.set(x, 13, v, BrassPlate);
            }
            self.set(5 * sign, 2, -2, Marquetry);
            self.set(5 * sign, 3, -2, PearlShade);
            self.set(3 * sign, 2, -2, CompassInlay);
            self.set(4 * sign, 1, -1, RushMat);
            self.set(4 * sign, 1, -3, RushMat);
        }
        for v in -7..=6 {
            for u in [-2, 2] {
                self.set(u, 0, v, Ikat);
            }
        }
    }

    /// The kite loft. A slender lamellar roof straddles the orchard rather
    /// than sealing it. Open bays bring light to the two berry rows;
    /// each has a nearby real water trough. The kites are block-built.
    fn loft(&mut self) {
        let fabric = self.stripe([Madder, Ikat, JadeLoom, Indigo]);
        let bark = self.stripe([Ivory, Decking, Birch, Decking]);
        for side in [-1, 1] {
            let flower = if side == 1 { Blossom } else { Starleaf };
            for v in [-10, -6, -2, 2, 6, 10] {
                self.post(9 * side, v, 1..=7, bark);
                self.set(9 * side, 1, v, Celadon);
                self.set(9 * side, 6, v, BrassPlate);
                self.set(8 * side, 6, v, PearlShade);
                for n in 0..=9 {
                    let h = 7 + (n * 2 / 3).min(5);
                    self.set(
                        (9 - n) * side,
                        h,
                        v,
                        if n == 0 || n == 9 { BrassPlate } else { bark },
                    );
                    if n < 4 {
                        self.set((9 - n) * side, h - 1, v, JadeLoom);
                    } else if n > 4 && n % 3 != 1 {
                        self.set((9 - n) * side, h - 1, v, bark);
                    }
                }
            }
            for u in 1..=9 {
                let y = 7 + ((9 - u) * 2 / 3).min(5);
                for v in -10..=10 {
                    if (v + 10) % 4 == 0 {
                        continue;
                    }
                    if matches!(u, 3 | 4) {
                        continue;
                    }
                    self.set(
                        u * side,
                        y,
                        v,
                        if u == 9 || u == 5 {
                            LagoonScale
                        } else {
                            Bellglass
                        },
                    );
                }
            }
            // Two soil beds with the correct substrate for subsequent
            // real harvest and growth actions.
            for v in -7..=7 {
                let x = 3 * side;
                self.set(x, 0, v, Loam);
                self.set(x + side, -1, v, Celadon);
                self.set(
                    x + side,
                    0,
                    v,
                    if v.abs() % 4 == 0 { Celadon } else { Tide },
                );
                self.set(
                    x,
                    1,
                    v,
                    match (v + 7) % 5 {
                        0 | 2 => Bush,
                        1 => Flax,
                        3 => Fern,
                        _ => Poppy,
                    },
                );
            }
            for v in [-8, 0, 8] {
                self.set(11 * side, 0, v, Turf);
                let top = 6 + (v + 8) / 8;
                self.post(11 * side, v, 1..=top, Birch);
                for h in -2..=2_i32 {
                    for u in -3..=3_i32 {
                        for z in -3..=3_i32 {
                            if u * u + z * z + h * h * 2 > 10 || u < -1 {
                                continue;
                            }
                            let at = (11 + u) * side;
                            let k = if bits(u, z, (v + h + 20) as u32).is_multiple_of(4) {
                                Leaves
                            } else {
                                flower
                            };
                            self.set(at, top + h, v + z, k);
                        }
                    }
                }
                self.set(11 * side, top + 2, v, PearlShade);
            }
            // Hanging planters hang from the real timber ties. Avoid
            // covering the two water channels and the climbing stair.
            for v in [-6, 2, 10] {
                let u = 4 * side;
                self.post(u, v, 8..=10, RopeBale);
                self.set(u, 7, v, if v == 2 { BlueShade } else { PearlShade });
                self.set(u, 6, v, Celadon);
                for dx in [-1, 1] {
                    self.set(u + dx, 6, v, flower);
                    self.set(u + dx, 7, v, if dx == 1 { Flax } else { Poppy });
                }
                self.set(u, 5, v, Leaves);
                self.set(u, 4, v + side, flower);
                self.set(u, 5, v + side, Leaves);
            }
            for v in [-7, -2, 3] {
                self.set(5 * side, 1, v, RushMat);
                self.set(5 * side, 1, v + 1, Decking);
            }
            self.floor(if side == 1 { 6..=8 } else { -8..=-6 }, -9..=7, 5, Decking);
            self.stair(if side == 1 { 6 } else { -7 }, 6, 5, Herringbone);
            self.set(6 * side, 1, 8, if side == 1 { Loom } else { Store });
            self.planter(4 * side, 10, Marquetry, Poppy);
            self.bunting(9 * side, -10, 7, side, fabric);
            let x = side * 6;
            let y = if side == 1 { 21 + self.style } else { 18 };
            let z = if side == 1 { -7 } else { 4 };
            for n in 0..=4 {
                self.set(x, 10 + n, z, if n % 2 == 0 { RopeBale } else { BrassPlate });
            }
            for h in 14..y - 3 {
                self.set(x, h, z, if h % 3 == 0 { fabric } else { Sail });
            }
            for u in -4..=4_i32 {
                for h in -4..=4_i32 {
                    let d = u.abs() + h.abs();
                    if d > 4 {
                        continue;
                    }
                    let k = if d == 4 {
                        Juniper
                    } else if h == 0 || u == 0 {
                        MilkGlass
                    } else if (u > 0) == (h > 0) {
                        fabric
                    } else {
                        Sail
                    };
                    self.set(x + u, y + h, z, k);
                }
            }
            self.set(x, y, z + 1, CompassInlay);
            // Slipped knots and forked ribbon tails, separate from the
            // centre tether. The tails never enter the growing beds.
            for i in 0..=5 {
                let u = x + side * (1 + i / 2);
                let h = y - 3 - i;
                self.set(u, h, z, if i % 2 == 0 { fabric } else { Sail });
                if i % 2 == 1 {
                    self.set(u + side, h, z, fabric);
                }
            }
        }
        self.run(0, 12, -11..=11, BrassPlate);
        self.floor(-6..=6, -10..=-9, 5, Marquetry);
        self.bar(-5..=5, 6, -9, JadeLoom);
        self.post(0, 10, 9..=11, PearlShade);
        self.set(0, 0, -6, CompassInlay);
        self.set(0, 0, 6, CompassInlay);
    }
}
