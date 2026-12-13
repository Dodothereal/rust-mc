//! New charts add one of three southern approaches. All geometry is in
//! world space, including plants and roofs that cross chunk seams. The
//! old generator remains the exact source for every pre-8 terrain edition.
//! A narrow signed trail gives even a bare-foot landing a way in and out;
//! it does not change mining rules or populate the inventory.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District {
    Marsh,
    Cut,
    Run,
}
use District::*;
impl District {
    pub fn name(self) -> &'static str {
        match self {
            Marsh => "Saltmarsh Steps",
            Cut => "The Copper Cut",
            Run => "Silver Birch Run",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Marsh => "South  /  Reeds on the stilt walk",
            Cut => "South  /  A seam beneath the lifting frame",
            Run => "South  /  Berries by the birch bridge",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Trail {
    pub district: District,
    pub hand: i32,
    pub reach: i32,
    seed: u32,
}
impl Trail {
    pub fn new(seed: u32) -> Self {
        let variant = hash(seed ^ 0x7d7a_1772);
        Self {
            district: match seed % 3 {
                0 => Marsh,
                1 => Cut,
                _ => Run,
            },
            hand: if variant & 1 == 0 { 1 } else { -1 },
            reach: 6 + ((variant >> 8) % 3) as i32,
            seed,
        }
    }
    /// Grid path whose adjacent rows differ by at most one unit per axis.
    pub fn track(self, z: i32) -> (i32, i32) {
        let t = (z - 13).max(0);
        let a = self.reach;
        let (x, h) = match self.district {
            Cut => {
                let bend = (t - a - 5).clamp(0, 2 * a);
                let straight = (t - a * 3 - 5).clamp(0, 7);
                (
                    t.min(a) - bend,
                    15 - (t.min(a) * 3 / a + (bend * 7 / (2 * a)) + straight / 5),
                )
            }
            Marsh => (
                (t.min(10) / 2) - ((t - 11).clamp(0, 16) / 2) + (t - 28).clamp(0, 10) / 2,
                15 - (t + 2).min(20) / 2,
            ),
            Run => (
                -(t.min(8) / 2) + (t - 9).clamp(0, 16) / 2 - (t - 27).clamp(0, 10) / 2,
                15 - t.min(18) / 3,
            ),
        };
        (x * self.hand, if z <= 12 { 15 } else { h })
    }
    fn near(x: i32, z: i32) -> bool {
        x.abs() < 46 && (8..75).contains(&z)
    }
    pub fn dresses(x: i32, z: i32) -> bool {
        x.abs() <= 34 && (14..=62).contains(&z)
    }
    fn column(self, x: i32, z: i32, mut base: Column) -> Column {
        if !Self::near(x, z) {
            return base;
        }
        let (mid, level) = self.track(z);
        let lateral = (x - mid) * self.hand;
        let d = lateral.abs();
        let lane = d <= 1 && z <= 53;
        // Leave the salvage yard, cave mouth and hand-planted wharf intact.
        if z <= 12 && d >= 3 {
            return base;
        }
        let rim = smooth((46 - x.abs()) as f32 / 14.)
            * smooth((75 - z) as f32 / 15.)
            * smooth((z - 12) as f32 / 9.);
        let u = x as f32;
        let v = z as f32;
        let s = self.seed;
        let broad = noise(u / 11.2, v / 12.3, s ^ 0xa1d8);
        let salt = noise(u / 3.7, v / 4.9, s ^ 0x3c7c);
        let grey = unit(x, z, s ^ 0x13ba);
        let dist = d as f32;
        let (shape, ink) = match self.district {
            Marsh => {
                let cut = 6.2 * ((broad - 0.42) * 2.1).abs().min(1.) + 3.4 * (salt - 0.6);
                let channel =
                    (1. - ((lateral as f32 + 8. + (v * 0.23).sin() * 3.) * 0.16).abs()).max(0.);
                let h = 2. + cut - 3.5 * channel + grey * 0.8;
                let k = if h < 4.8 {
                    if salt > 0.72 { Shingle } else { Sand }
                } else if salt > 0.6 {
                    Sward
                } else {
                    Turf
                };
                (h, k)
            }
            Cut => {
                let grow = smooth((dist - 1.) / 8.);
                let wall = 11. + broad * 16. + salt * 5.;
                let pit = if z > 30 && lateral > 0 {
                    smooth((v - 30.) / 10.) * smooth((dist - 2.) / 5.) * smooth((21. - dist) / 10.)
                } else {
                    0.
                };
                let h = mix(level as f32, wall, grow) - pit * 25.;
                let step = if dist > 4. && h >= 8. {
                    (h / 2.5).floor() * 2.5 + salt
                } else {
                    h
                };
                let k = if step <= 4. {
                    Shingle
                } else if grey < 0.042 && dist > 5. {
                    Vein
                } else if broad + salt * 0.48 > 0.92 {
                    Ochre
                } else if step > 18. {
                    Limestone
                } else {
                    Loam
                };
                (step, k)
            }
            Run => {
                let cross = (v - 34.5 - 2. * (u * 0.19).sin()).abs();
                let notch = (cross - 1.6).max(0.);
                let creek = smooth(notch / 6.5);
                let banks = level as f32
                    + broad * 4.
                    + (dist - 1.5).max(0.) * (0.68 + salt * 0.8)
                    + grey * 0.85;
                let land = 2. + (banks.min(29.) - 2.) * creek;
                let k = if land < 5.5 {
                    Shingle
                } else if banks > 25. && salt > 0.44 {
                    Limestone
                } else if broad > 0.28 {
                    Turf
                } else {
                    Sward
                };
                (land, k)
            }
        };
        base.h = mix(base.h as f32, shape, rim).round().clamp(-4., 58.) as i32;
        if rim > 0.45 {
            base.surface = ink;
        }
        if lane {
            base.h = level;
            base.surface = match self.district {
                Marsh if z >= 27 => Boards,
                Run if (29..=41).contains(&z) => Ivory,
                Cut if z > 17 && grey > 0.72 => Shingle,
                _ if d == 0 || grey > 0.58 => Path,
                Cut => Ochre,
                Run => Turf,
                Marsh => Sand,
            }
        } else if d == 2 && (13..=53).contains(&z) {
            match self.district {
                Cut => {
                    base.h = level + 1;
                    base.surface = if grey > 0.45 { Ochre } else { Limestone };
                }
                Run if !(29..=41).contains(&z) => {
                    base.h = level;
                    base.surface = Turf;
                }
                Marsh if z >= 27 => {
                    base.h = if z % 6 == 0 { 5 } else { 3 };
                    base.surface = Sand;
                }
                _ => {}
            }
        }
        base
    }
    /// Apply only finishes which cannot be expressed as a height field:
    /// mineral bands, wet gaps under bridges, deck rails, and timberwork.
    fn finish(self, c: &mut Chunk, x: i32, z: i32) {
        if !Self::near(x, z) {
            return;
        }
        let (mid, level) = self.track(z);
        let offset = (x - mid) * self.hand;
        let d = offset.abs();
        if z < 13 && d > 2 {
            return;
        }
        let seed = self.seed;
        let roll = bits(x, z, seed ^ 809);
        let bare = sample(x, z, Realm::Sound, seed);
        let profile = self.column(x, z, bare);
        let y = profile.h;
        if Self::dresses(x, z) {
            match self.district {
                Cut => {
                    for h in (5..=y - 1).rev().take(17) {
                        if c.at(x, h, z) == Air {
                            continue;
                        }
                        let seam = (h + x.div_euclid(5) + z.div_euclid(11)).rem_euclid(9);
                        let k = match seam {
                            0 if roll % 9 < 3 => Vein,
                            0 | 1 => Slate,
                            2 | 3 => Limestone,
                            4..=6 => Ochre,
                            _ => Loam,
                        };
                        c.set(x, h, z, k);
                    }
                    if d > 4 && y > 5 && roll.is_multiple_of(63) {
                        c.set(x, y + 1, z, Poppy);
                    }
                }
                Marsh if d > 2 && y > WATER && y <= WATER + 4 => {
                    let herb = match roll % 100 {
                        0..=45 => Rush,
                        46..=57 => Flax,
                        58..=60 => Poppy,
                        61..=64 => Bush,
                        _ => Air,
                    };
                    c.set(x, y + 1, z, herb);
                }
                Run if d > 1 && y > WATER && y <= 26 => {
                    let herb = match roll % 100 {
                        0..=21 => Fern,
                        22..=33 => Bush,
                        34..=39 => Flax,
                        40..=44 => Poppy,
                        _ => Air,
                    };
                    if !c.at(x, y + 1, z).solid() {
                        c.set(x, y + 1, z, herb);
                    }
                }
                _ => {}
            }
        }
        if z > 53 {
            return;
        }
        if d <= 1 {
            for h in level + 1..=level + 5 {
                c.set(x, h, z, Air);
            }
            c.set(x, level, z, profile.surface);
            let span = match self.district {
                Marsh => (28..=49).contains(&z),
                Run => (30..=40).contains(&z),
                _ => false,
            };
            if span {
                for h in 2..level {
                    c.set(x, h, z, if h <= WATER { Tide } else { Air });
                }
                c.set(
                    x,
                    1,
                    z,
                    if self.district == Marsh {
                        Sand
                    } else {
                        Shingle
                    },
                );
                if z % 5 == 0 {
                    c.set(x, level - 1, z, Cedar);
                }
            }
        }
        if d == 2 {
            match self.district {
                Cut if z >= 13 => {
                    c.set(x, level + 1, z, if z % 7 == 0 { Slate } else { Limestone });
                    c.set(x, level + 2, z, if z % 6 == 2 { Poppy } else { Air });
                }
                Marsh if z >= 27 => {
                    if z % 5 == 0 {
                        for h in 2..=level + 1 {
                            c.set(x, h, z, Cedar)
                        }
                        c.set(
                            x,
                            level + 2,
                            z,
                            if offset > 0 && z % 10 == 0 {
                                Lamp
                            } else {
                                Green
                            },
                        );
                    } else if z % 6 == 0 {
                        c.set(x, level, z, Turf);
                        c.set(x, level + 1, z, Rush);
                    }
                }
                Run if (30..=40).contains(&z) => {
                    if z % 5 == 0 {
                        for h in 1..=level + 1 {
                            c.set(x, h, z, Birch)
                        }
                    }
                    c.set(x, level, z, Ivory);
                    if z % 5 == 0 {
                        c.set(x, level + 2, z, if z == 35 { Lamp } else { Green });
                    }
                }
                Run if (16..=27).contains(&z) && z % 4 == 0 => {
                    c.set(x, level, z, Turf);
                    c.set(x, level + 1, z, if offset > 0 { Bush } else { Fern });
                }
                _ => {}
            }
        }
    }
    fn frame(self, c: &mut Chunk, z: i32, w: i32, h: i32, timber: Kind) {
        let (mid, y) = self.track(z);
        for side in [-1, 1] {
            let x = mid + side * w;
            for dy in -1..h {
                c.set(x, y + dy, z, if dy == 0 { Masonry } else { timber });
            }
            c.set(x - side, y + h - 1, z, timber);
            c.set(
                x - side,
                y + h - 2,
                z,
                if side == self.hand { Lamp } else { Green },
            );
        }
        for u in -w - 1..=w + 1 {
            c.set(
                mid + u,
                y + h,
                z,
                if u.abs() == w + 1 { Green } else { timber },
            );
        }
    }
    pub fn dress(self, c: &mut Chunk) {
        let u = c.key.x * SIDE;
        let v = c.key.y * SIDE;
        if !(-3..=2).contains(&c.key.x) || !(0..=4).contains(&c.key.y) {
            return;
        }
        for z in v..v + SIDE {
            for x in u..u + SIDE {
                self.finish(c, x, z);
            }
        }
        if self.district == Run {
            // The same whole grove candidates in every receiving chunk,
            // including the crown's four-cell halo. No load-order seams.
            for gz in (v - 4).div_euclid(5)..=(v + SIDE + 3).div_euclid(5) {
                for gx in (u - 4).div_euclid(5)..=(u + SIDE + 3).div_euclid(5) {
                    let dice = bits(gx, gz, self.seed ^ 501);
                    let x = gx * 5 + (dice % 4) as i32;
                    let z = gz * 5 + ((dice >> 8) % 4) as i32;
                    let (mid, _) = self.track(z);
                    if !Self::dresses(x, z)
                        || (x - mid).abs() < 6
                        || (30..=39).contains(&z)
                        || dice.is_multiple_of(6)
                    {
                        continue;
                    }
                    let h = self.column(x, z, sample(x, z, Realm::Sound, self.seed)).h;
                    if h <= WATER + 1 {
                        continue;
                    }
                    let height = 8 + ((dice >> 16) % 6) as i32;
                    let leaf = if dice.is_multiple_of(4) {
                        Blossom
                    } else {
                        Leaves
                    };
                    c.plant(x, h + 1, z, height, leaf, dice);
                    for i in 1..=height {
                        c.set(x, h + i, z, Birch);
                    }
                }
            }
        }
        let sign = self.hand;
        match self.district {
            Cut => {
                // Abandoned windlass. A split timber, a chalk ledge and
                // the last open seam are all tangible, removable cells.
                for (z, h) in [(16, 6), (26, 8), (37, 6), (45, 10)] {
                    self.frame(c, z, 3, h, Cedar);
                }
                for z in [11, 12] {
                    c.set(2 * sign, 15, z, Shingle);
                    c.set(2 * sign, 16, z, Cedar);
                    for y in 17..=20 {
                        c.set(2 * sign, y, z, Air);
                    }
                }
                for z in 20..=25 {
                    let (x, y) = self.track(z);
                    for h in y + 2..=y + 5 {
                        c.set(x + 2 * sign, h, z, Air);
                    }
                    c.set(x + 2 * sign, y + 1, z, Limestone);
                }
                let (x, y) = self.track(44);
                for j in -2..=2_i32 {
                    for dy in 0..=3 {
                        c.set(
                            x - sign * 2,
                            y + dy,
                            44 + j,
                            if dy > 0 && dy + j.abs() <= 3 {
                                Vein
                            } else {
                                Slate
                            },
                        );
                    }
                }
                // The abandoned assayer's hearth reduces the ore here. It
                // still requires actual ingredients from the player.
                for j in -1..=1 {
                    c.set(x + 2 * sign, y, 43 + j, Masonry);
                    c.set(
                        x + 2 * sign,
                        y + 1,
                        43 + j,
                        if j == 0 { Hearth } else { Brick },
                    );
                    for dy in 2..=4 {
                        c.set(x + 2 * sign, y + dy, 43 + j, Air);
                    }
                }
                for dy in 1..=5 {
                    c.set(
                        x + 3 * sign,
                        y + dy,
                        43,
                        if dy == 5 { Green } else { Brick },
                    );
                }
                // A suspended bucket above the seam and a copper-rimmed
                // wheel, built in a vertical plane alongside the headgear.
                for u in -6..=5 {
                    c.set(x + u, y + 10, 45, Boards);
                    if u % 2 == 0 {
                        c.set(x + u, y + 11, 45, Green);
                    }
                }
                for h in 4..=9 {
                    c.set(x - sign * 5, y + h, 45, Indigo);
                }
                for a in -3..=3 {
                    for b in -3..=3 {
                        let r = a * a + b * b;
                        if (6..=11).contains(&r) || a == 0 || b == 0 {
                            c.set(
                                x + sign * 5,
                                y + 7 + a,
                                45 + b,
                                if r >= 6 {
                                    Tile
                                } else if r == 0 {
                                    Green
                                } else {
                                    Cedar
                                },
                            );
                        }
                    }
                }
                for z in 44..=46 {
                    for q in 4..=6 {
                        c.set(
                            x - sign * q,
                            y + 3,
                            z,
                            if z == 45 || q == 5 { Boards } else { Green },
                        );
                    }
                }
            }
            Marsh => {
                self.frame(c, 30, 2, 6, Cedar);
                let (x, y) = self.track(43);
                // Open sail-drying loft, two staggered cloth panels, wide
                // deck under them and piers descending into the salt water.
                for a in 2..=12 {
                    for b in 40..=47 {
                        let col = x + sign * a;
                        for h in y + 1..=y + 8 {
                            c.set(col, h, b, Air);
                        }
                        c.set(col, y, b, if a % 4 == 2 { Cedar } else { Boards });
                        if [4, 12].contains(&a) && [40, 47].contains(&b) {
                            for h in 1..=y + 7 {
                                c.set(col, h, b, Cedar);
                            }
                            c.set(col, y + 8, b, Green);
                        }
                        if [40, 47].contains(&b) {
                            c.set(col, y + 7, b, Cedar);
                            if (5..=11).contains(&a) {
                                for n in 3 + (a % 2)..=6 {
                                    c.set(
                                        col,
                                        y + n,
                                        b,
                                        if n == 6 || a == 8 { Indigo } else { Sail },
                                    );
                                }
                            }
                        }
                    }
                }
                // A loom and low baling rack. Make actual sailcloth here
                // from the rush beds reached on the way down.
                for i in 3..=4 {
                    c.set(x + sign * i, y + 1, 45, if i == 3 { Loom } else { Boards });
                }
                for (u, z) in [(3, 41), (9, 46)] {
                    c.set(x + sign * u, y + 1, z, Lamp);
                }
                for z in [16, 17, 18] {
                    let (mx, h) = self.track(z);
                    c.set(mx - 2 * sign, h, z, Turf);
                    c.set(mx - 2 * sign, h + 1, z, Rush);
                    for dy in 2..=6 {
                        c.set(mx - 2 * sign, h + dy, z, Air);
                    }
                }
                for z in 21..=24 {
                    let (mx, h) = self.track(z);
                    c.set(mx + 2 * sign, h, z, Shingle);
                    c.set(mx + 2 * sign, h + 1, z, Cedar);
                }
            }
            Run => {
                self.frame(c, 31, 2, 7, Birch);
                self.frame(c, 39, 2, 7, Birch);
                // Vault over the creek, with a transparent clerestory.
                for z in 31..=39 {
                    let (x, y) = self.track(z);
                    for dx in -3..=3_i32 {
                        let h = y + if dx == 0 {
                            9
                        } else if dx.abs() == 1 {
                            8
                        } else {
                            7
                        };
                        c.set(x + dx, h, z, if dx == 0 { SeaGlass } else { Ivory });
                    }
                }
                for z in [23, 24] {
                    let (x, y) = self.track(z);
                    c.set(x - 2 * sign, y + 1, z, Birch);
                }
            }
        }
    }
    pub fn surface(x: i32, z: i32, realm: Realm, seed: u32, edition: Edition) -> Column {
        let base = sample(x, z, realm, seed);
        if edition.southern(seed) && realm == Realm::Sound && Self::near(x, z) {
            Self::new(seed).column(x, z, base)
        } else if matches!(edition, Edition::Districts(_)) {
            districts::surface(x, z, realm, seed, base)
        } else {
            base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chart_house::{SEEDS, Survey},
        sim::{Game, HOME},
        world::World,
    };
    use std::collections::{HashSet, VecDeque};
    fn dry(w: &World, p: IVec3) -> bool {
        w.get(p - IVec3::Y).solid()
            && (0..=1).all(|dy| {
                let k = w.get(p + IVec3::Y * dy);
                k == Air || k.sprig()
            })
    }
    // A conservative four-neighbor grid walk on measured voxel contents.
    // These are not privileged locomotion calls. The filmed route separately
    // exercises the continuous collider via ordinary keyboard and pointer input.
    fn connects(w: &World, goal: IVec3) -> bool {
        let here = HOME.floor().as_ivec3();
        let mut todo = VecDeque::from([here]);
        let mut seen = HashSet::from([here]);
        while let Some(p) = todo.pop_front() {
            if p == goal {
                return true;
            }
            for offset in [IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z] {
                for dy in [0, -1, 1] {
                    let q = p + offset + IVec3::Y * dy;
                    if q.x.abs() > 18 || !(4..=46).contains(&q.z) || !dry(w, q) {
                        continue;
                    }
                    if dy > 0 && w.get(p + 2 * IVec3::Y).solid() {
                        continue;
                    }
                    if seen.insert(q) {
                        todo.push_back(q)
                    }
                }
            }
        }
        false
    }
    #[test]
    fn three_approaches_walk_in_and_jump_out_with_an_empty_belt() {
        use winit::keyboard::KeyCode::{KeyW, Space};
        // Every bend type, both orientations. No state injection, forced
        // motion, tool, flight, teleport, block edit or free recall.
        let mut variants = HashSet::new();
        for seed in SEEDS[1..].iter().copied().chain(0..2000u32) {
            let t = Trail::new(seed);
            if !variants.insert((seed % 3, t.hand, t.reach)) {
                continue;
            }
            for hz in [24, 60] {
                let mut g = Game::land(seed, false, Edition::Coast(None));
                let step = 1. / hz as f32;
                for direction in [1, -1] {
                    g.press(KeyW, true);
                    g.press(Space, direction < 0);
                    let reached = |z: f32| if direction > 0 { z > 44.1 } else { z < 6.45 };
                    for _ in 0..hz * 29 {
                        let p = g.player.p;
                        if reached(p.z) {
                            break;
                        }
                        let next = (p.z - 0.5).round() as i32 + 2 * direction;
                        let dx = t.track(next).0 as f32 + 0.5 - p.x;
                        let dz = next as f32 + 0.5 - p.z;
                        let heading = dx.atan2(-dz);
                        g.look(
                            (heading - g.player.yaw) / (g.prefs.sensitivity as f32 * 0.000023),
                            0.,
                        );
                        g.tick(step);
                        assert!(
                            !g.player.swim && !g.player.flying && !g.player.blocked(&g.world),
                            "Unsafe {seed} d{direction} {hz}Hz at {:?}",
                            g.player.p
                        );
                    }
                    g.press(KeyW, false);
                    g.press(Space, false);
                    for _ in 0..hz {
                        g.tick(step);
                    }
                    assert!(
                        reached(g.player.p.z)
                            && g.player.floor
                            && g.player.health == 20.
                            && g.pack.slots.iter().all(|s| s.empty()),
                        "Seed {seed} {} sign {} reach {} d{direction} {hz}Hz {:?} hp {}",
                        t.district.name(),
                        t.hand,
                        t.reach,
                        g.player.p,
                        g.player.health
                    );
                }
            }
        }
        assert_eq!(variants.len(), 18);
    }
    #[test]
    fn varying_new_seeds_measure_every_voxel_and_reach_the_southern_find() {
        let mut track_kinds = HashSet::new();
        let seeds = SEEDS[1..]
            .iter()
            .copied()
            .chain([0, 1, 2, u32::MAX, u32::MAX - 1, u32::MAX - 2])
            .chain((0..30u32).map(|i| hash(i + 719)));
        for seed in seeds {
            let info = Trail::new(seed);
            track_kinds.insert((seed % 3, info.hand, info.reach));
            let edition = Edition::Coast(None);
            let mut s = Survey::measure(seed, edition);
            let game = Game::land(seed, false, edition);
            let w = &game.world;
            assert!(s.matches(w), "Survey / landing {seed}");
            assert!(
                s.landmarks().iter().all(Option::is_some),
                "Missing indicator {seed}"
            );
            assert_eq!(w.get(HOME.floor().as_ivec3()), Air);
            assert!(game.pack.slots.iter().all(|v| v.n == 0));
            let (x, y) = info.track(44);
            for z in 8..=46 {
                let (x, y) = info.track(z);
                let feet = IVec3::new(x, y + 1, z);
                assert!(
                    dry(w, feet),
                    "Bad step {seed} at {feet:?} {:?} {:?} {:?}",
                    w.get(feet - IVec3::Y),
                    w.get(feet),
                    w.get(feet + IVec3::Y)
                );
            }
            assert!(connects(w, IVec3::new(x, y + 1, 44)), "No dry path {seed}");
            let count = |kind| -> usize {
                (16..=47)
                    .flat_map(|z| (-26..=26).map(move |x| (x, z)))
                    .map(|(x, z)| {
                        s.column(x, z)[(5 - BASE) as usize..]
                            .iter()
                            .filter(|&&k| k == kind)
                            .count()
                    })
                    .sum()
            };
            match info.district {
                Marsh => {
                    let (mx, level) = info.track(43);
                    assert_eq!(w.get(IVec3::new(mx + 3 * info.hand, level + 1, 45)), Loom);
                    assert!(
                        count(Rush) > 60 && count(Sail) > 15,
                        "Marsh {seed}: rush {} sail {}",
                        count(Rush),
                        count(Sail)
                    );
                    assert!(
                        s.cells.iter().filter(|cell| cell.k == Tide).count() > 70,
                        "Tidal pools {seed}: {}",
                        s.cells.iter().filter(|cell| cell.k == Tide).count()
                    );
                }
                Cut => {
                    assert!(count(Vein) > 50, "Cut {seed}");
                    assert_eq!(w.get(IVec3::new(x + 2 * info.hand, y + 1, 43)), Hearth);
                    assert_eq!(w.get(IVec3::new(x - 2 * info.hand, y + 1, 44)), Vein);
                    assert_eq!(w.get(IVec3::new(2 * info.hand, 16, 12)), Cedar);
                    for row in 21..=23 {
                        assert_eq!(
                            w.get(IVec3::new(info.hand * (info.reach + 2), 13, row)),
                            Limestone
                        );
                    }
                }
                Run => assert!(count(Birch) > 170 && count(Bush) > 24, "Run {seed}"),
            }
            // The underground footprint must match too.
            let beneath = s.column(0, 20)[(-15 - BASE) as usize];
            let j = ((20 - crate::chart_house::Z) * 64 - crate::chart_house::X) as usize
                * (TOP - BASE) as usize
                + (-15 - BASE) as usize;
            s.voxels[j] = if beneath == Air { Bed } else { Air };
            assert!(!s.matches(w), "Hidden terrain mismatch undetected");
        }
        assert!(track_kinds.len() >= 12);
    }
    #[test]
    fn historic_north_is_unchanged_new_yards_are_seam_stable_and_survive_passage() {
        for seed in [2873, 5194, 3606, 0, u32::MAX] {
            let edition = Edition::Coast(None);
            let second = edition.with_sector(8);
            for k in [
                glam::ivec2(-1, 0),
                glam::ivec2(0, 0),
                glam::ivec2(0, 1),
                glam::ivec2(-1, 1),
                glam::ivec2(0, 2),
                glam::ivec2(-1, 2),
            ] {
                let base = Chunk::for_chart(k, Realm::Sound, seed, edition);
                let away = Chunk::for_chart(k, Realm::Sound, seed, second);
                let old = Chunk::generate(k, Realm::Sound, seed);
                assert_eq!(base.cells, away.cells, "A passage changed home {seed}");
                for x in k.x * SIDE..(k.x + 1) * SIDE {
                    for z in k.y * SIDE..(k.y + 1) * SIDE {
                        if z < 8 {
                            assert_eq!(base.column(x, z), old.column(x, z), "Spine {seed} {x} {z}");
                        }
                    }
                }
            }
            let w = World::charted(
                seed,
                Realm::Sound,
                IVec2::ZERO,
                6,
                Default::default(),
                edition,
            );
            let survey = Survey::measure(seed, edition);
            assert!(survey.matches(&w));
            let mut reversed = World::charted(
                seed,
                Realm::Sound,
                glam::ivec2(1, 2),
                6,
                Default::default(),
                edition,
            );
            reversed.cross(Realm::Orchard, IVec2::ZERO);
            reversed.cross(Realm::Sound, IVec2::ZERO);
            assert!(survey.matches(&reversed));
        }
    }
}
