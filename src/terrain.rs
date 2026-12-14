//! Spatially stable terrain and stamps. All generation uses world coordinates.
//! Each chunk independently draws trees/buildings into its own slice.
use crate::catalogue::Kind::{self, *};
use glam::{IVec2, IVec3, Vec3};
use serde::{Deserialize, Serialize};
#[path = "districts.rs"]
mod districts;
pub(crate) use districts::skyline;
#[path = "hinterland.rs"]
mod hinterland;
#[path = "observatory.rs"]
mod observatory;
pub use hinterland::Trail;

#[path = "column_cuts.rs"]
mod column_cuts;
pub const SIDE: i32 = 16;
pub const BASE: i32 = -32;
pub const TOP: i32 = 96;
pub const WATER: i32 = 4;
pub const GATE: IVec3 = IVec3::new(4, 16, -7);
pub const TOWER: IVec2 = IVec2::new(-16, -43);
pub const SEED: u32 = 64010;
pub type Key = IVec2;
/// Terrain generation is a stable part of each save, independent of the file
/// format. Never cut a new ravine through an existing player construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edition {
    Early,
    Survey,
    Channel,
    Meridian(u8),
    /// A named shore, with an optional distant meridian. Earlier terrain stays fixed.
    Coast(Option<u8>),
    /// Newly surveyed charts only. A sparse edit journal always reuses
    /// its own edition, even on a later-format save.
    Districts(Option<u8>),
}
impl Edition {
    pub(crate) fn southern(self, seed: u32) -> bool {
        matches!(self, Self::Coast(_)) || (matches!(self, Self::Districts(_)) && seed != SEED)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Realm {
    #[default]
    Sound,
    Hollow,
    Orchard,
}
impl Realm {
    pub fn next(self) -> Self {
        match self {
            Self::Sound => Self::Hollow,
            Self::Hollow => Self::Orchard,
            Self::Orchard => Self::Sound,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Sound => "Lantern Sound",
            Self::Hollow => "The Glassdeep",
            Self::Orchard => "Cloud Orchard",
        }
    }
    pub fn ordinal(self) -> &'static str {
        match self {
            Self::Sound => "I",
            Self::Hollow => "II",
            Self::Orchard => "III",
        }
    }
    pub fn gem(self) -> Kind {
        match self {
            Self::Sound => Amber,
            Self::Hollow => Glint,
            Self::Orchard => Pearl,
        }
    }
    pub fn seed(self, seed: u32) -> u32 {
        seed.wrapping_add((self as u32).wrapping_mul(919339))
    }
    pub fn all() -> [Self; 3] {
        [Self::Sound, Self::Hollow, Self::Orchard]
    }
}

/// Geometry, targeting and the selection ring share a botanical footprint.
pub fn sprig_pose(p: IVec3, k: Kind, region: IVec3) -> (u32, Vec3, f32, f32) {
    // Keep roots in place while the same plant flowers, fruits and regrows.
    let cultivar = if matches!(k, Seedling | BerryBloom) {
        Bush
    } else {
        k
    };
    let h = bits(p.x, p.z, cultivar as u32);
    let r = 0.36 + (h % 20) as f32 * 0.009;
    let height = 0.65 + ((h >> 6) % 30) as f32 * 0.011;
    let pivot = (p - region).as_vec3()
        + Vec3::new(
            0.42 + ((h >> 11) % 8) as f32 * 0.021,
            0.,
            0.4 + ((h >> 17) % 8) as f32 * 0.02,
        );
    (h, pivot, r, height)
}
pub fn gate_posts(p: IVec3) -> [(Vec3, Vec3); 4] {
    let origin = p.as_vec3();
    [
        (0.057, 0.057),
        (0.943, 0.057),
        (0.057, 0.943),
        (0.943, 0.943),
    ]
    .map(|(x, z)| (origin + Vec3::new(x, 0.5, z), Vec3::new(0.057, 0.5, 0.057)))
}
pub fn focus_box(p: IVec3, k: Kind) -> (Vec3, Vec3) {
    local_box(p, k, IVec3::ZERO)
}
pub fn local_box(cell: IVec3, k: Kind, region: IVec3) -> (Vec3, Vec3) {
    let p = cell - region;
    if !k.sprig() {
        return (p.as_vec3() + Vec3::splat(0.5), Vec3::splat(0.5));
    }
    let (_, pivot, r, height) = sprig_pose(cell, k, region);
    let (spread, h) = match k {
        Seedling => (0.58, 0.53),
        Glowcap => (0.94, 0.76),
        _ => (0.96, 0.97),
    };
    let u = (r * spread).min(0.464);
    let h = height * h * 0.5;
    let lower = Vec3::new(u, 0., u);
    let local = pivot - p.as_vec3();
    (
        p.as_vec3() + local.clamp(lower, Vec3::ONE - lower) + Vec3::Y * h,
        Vec3::new(u, h, u),
    )
}

pub fn key(x: i32, z: i32) -> Key {
    IVec2::new(x.div_euclid(SIDE), z.div_euclid(SIDE))
}
pub fn key_at(p: IVec3) -> Key {
    key(p.x, p.z)
}

#[inline]
pub fn hash(mut v: u32) -> u32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846ca68b);
    v ^ (v >> 16)
}
#[inline]
pub fn bits(x: i32, z: i32, seed: u32) -> u32 {
    hash((x as u32).wrapping_mul(0x643cc035) ^ (z as u32).wrapping_mul(0x243f6a89) ^ seed)
}
#[inline]
pub fn unit(x: i32, z: i32, seed: u32) -> f32 {
    (bits(x, z, seed) >> 8) as f32 * (1.0 / 16777216.0)
}
#[inline]
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
fn noise(x: f32, z: f32, s: u32) -> f32 {
    let (a, b) = (x.floor() as i32, z.floor() as i32);
    let (u, v) = (smooth(x - a as f32), smooth(z - b as f32));
    mix(
        mix(unit(a, b, s), unit(a + 1, b, s), u),
        mix(unit(a, b + 1, s), unit(a + 1, b + 1, s), u),
        v,
    )
}

#[derive(Copy, Clone)]
pub struct Column {
    pub h: i32,
    pub surface: Kind,
    pub wet: f32,
    pub base: i32,
    pub ceiling: i32,
}
/// A survey tree belongs to the same six-metre lattice as the simulation.
/// Test the actual root, not the nearest coarse terrain sample, on approach.
pub(crate) fn grove_site(
    x: i32,
    z: i32,
    realm: Realm,
    seed: u32,
    edition: Edition,
) -> Option<Column> {
    if (x.abs() <= 10 && z.abs() < 13)
        || (x - TOWER.x).abs() <= 9 && (z - TOWER.y).abs() <= 10
        || (x + 15).abs() <= 4 && (z - 7).abs() <= 5
    {
        return None;
    }
    if edition.southern(seed) && realm == Realm::Sound && Trail::dresses(x, z) {
        return None;
    }
    if matches!(edition, Edition::Districts(_)) && districts::reserved(x, z, realm, seed) {
        return None;
    }
    let c = Trail::surface(x, z, realm, seed, edition);
    if c.base == TOP || c.h <= WATER + 2 || c.h + 13 >= c.ceiling || c.surface == Path {
        return None;
    }

    Some(c)
}
pub(crate) fn crown_spec(q: u32, wet: f32, realm: Realm) -> Option<(Kind, i32)> {
    let v = ((q >> 16) % 1000) as f32 / 1000.;
    if v < 0.24 + wet * 0.52 {
        let k = match realm {
            Realm::Sound => {
                if wet < 0.34 {
                    Blossom
                } else if wet < 0.6 && q % 7 < 3 {
                    Leaves
                } else {
                    Needles
                }
            }
            Realm::Hollow => {
                if q.is_multiple_of(4) {
                    Coral
                } else {
                    Cap
                }
            }
            Realm::Orchard => {
                if q % 4 == 1 {
                    Blossom
                } else {
                    Starleaf
                }
            }
        };
        let h = match k {
            Needles => 8 + (q % 7) as i32,
            Cap => 5 + (q % 8) as i32,
            _ => 5 + (q % 4) as i32,
        };

        Some((k, h))
    } else {
        None
    }
}
pub(crate) fn leaf_sample(
    center: IVec2,
    offset: IVec2,
    height: i32,
    radius: i32,
    ink: u32,
) -> bool {
    let fuzz = unit(
        center.x + offset.x,
        center.y + offset.y,
        ink ^ height as u32,
    );
    (offset.length_squared() as f32) <= (radius as f32 + 0.1 + (fuzz - 0.5) * 1.3).powi(2)
}
pub(crate) fn spray_radius(h: i32, j: i32) -> i32 {
    let ring = (j + 1) % 3;
    match j {
        0 => 0,
        1 => 1,
        2 => 2,
        _ => 2 + (j >= h / 2) as i32 - (ring == 1) as i32,
    }
}

pub fn sample(x: i32, z: i32, realm: Realm, seed: u32) -> Column {
    let s = realm.seed(seed);
    let (xf, zf) = (x as f32, z as f32);
    let n = |scale: f32, salt: u32| noise((xf + 11.7) / scale, (zf + 9.4) / scale, s ^ salt);
    let wet = n(50., 42);
    let ridge = n(68., 73) * 0.63 + n(25., 174) * 0.27 + n(9., 131) * 0.1;
    let fine = n(6., 323) * 1.5 + n(3., 575) * 0.6 - 1.0;
    let dist = |a: f32, b: f32| ((xf - a).powi(2) + (zf - b).powi(2)).sqrt();
    let bay = ((xf * 0.8 - 2.0).powi(2) + (zf + 43.0).powi(2)).sqrt();
    let crag = (1.0 - (n(33., 21) * 2. - 1.).abs()).powi(4);
    let mut ceiling = TOP;
    let mut base = BASE;
    let mut h = match realm {
        Realm::Sound => {
            let land = n(122., 314) * 0.68 + ridge * 0.32;
            let peak = (land - 0.42).max(0.) * 76. + (ridge - 0.38).max(0.) * 34.;
            let rise = smooth((bay - 44.) / 32.);
            let back = if z < -70 {
                7. * smooth((-zf - 70.) / 40.)
            } else {
                0.
            };
            let slopes = -6. + land * 10. + peak + crag * land * 14. + back;
            let basin = -4. + wet * 5. + (bay - 25.).max(0.) * 0.43 + (ridge - 0.5) * 7.0;
            let basin = mix(basin, slopes, rise);
            let rampart = smooth((bay - 35.) / 34.)
                * smooth((58. - zf.abs()) / 34.)
                * smooth((xf.abs() - 27.) / 17.)
                * (ridge * 26.);
            let mut height = basin + rampart + fine;
            let d = dist(TOWER.x as f32, TOWER.y as f32);
            height = height.max(13. - (d - 4.).max(0.) * 1.3 + fine);
            if d < 6.2 {
                height = 13.;
            }
            let arch = dist(25., -58.);
            height = height.max(26. - (arch - 4.0).max(0.) * 2.35 + fine * 1.7);
            height
        }
        Realm::Hollow => {
            ceiling =
                (40. + n(37., 22) * 21. + n(10., 11) * 6. - crag * 7. + fine * 2.).floor() as i32;
            let column = smooth((ridge - 0.68) / 0.14);
            let h = -4. + n(49., 33) * 17. + crag * 5. + fine + column * 53.;
            h.max(18. - dist(-19., -39.) * 0.72)
        }
        Realm::Orchard => {
            let cloud = (n(40., 44) * 0.42 + ridge * 0.58 - 0.48) * 65.;
            let d = dist(-17., -43.);
            let isle = (13. - d).max(21. - dist(0., 2.)).max(9. - dist(23., -28.));
            let thick = cloud.max(isle);
            let floor = 14. + ridge * 8. + fine + (n(100., 238) - 0.5) * 27. + crag * 4.;
            base = if thick < 0. {
                TOP
            } else {
                (floor - 2.5 - thick).floor() as i32
            };
            if thick < 0. { (BASE - 1) as f32 } else { floor }
        }
    };
    // Author the arrival glade without disturbing the rest of the terrain.
    let start = dist(0., 1.);
    let wharf = (xf.abs() * 0.8)
        .max((-zf - 7.).max(0.) * 1.25)
        .max(zf - 10.);
    let patch = (15. - (-zf - 8.).max(0.) * 0.46
        + (n(8., 45) - 0.5) * 1.5 * smooth((start - 6.) / 9.))
    .max(4.);
    let f = (1. - smooth((wharf - 6.) / 14.)).max(1. - smooth((start - 8.) / 16.));
    if f > 0. && base == TOP {
        base = 4;
        h = 3.;
    }
    h = mix(h, patch, f);
    if f > 0.7 && realm == Realm::Orchard {
        base = base.min(5)
    }
    let mut h = h.round().min((TOP - 20) as f32) as i32;
    if (-8..=8).contains(&x) && (-10..=7).contains(&z) {
        h = 15;
        base = base.min(6);
    }
    if realm == Realm::Orchard && base != TOP {
        base = (base.min(h - 2)).max(BASE + 1);
    }
    let surf = match realm {
        Realm::Sound => {
            if h <= WATER + 2 {
                if wet < 0.24 { Shingle } else { Sand }
            } else if h > 34 && ridge > 0.54 {
                Limestone
            } else if wet > 0.57 {
                Turf
            } else {
                Sward
            }
        }
        Realm::Hollow => {
            if h <= WATER + 1 {
                Basalt
            } else if ridge > 0.66 {
                Fossil
            } else {
                Velvet
            }
        }
        Realm::Orchard => {
            if wet > 0.7 {
                Turf
            } else {
                Frost
            }
        }
    };
    let path = (xf - 1.2 - ((zf + 2.) * 0.28).sin() * 1.7).abs() < 1.25 + fine * 0.33
        && (-16..=7).contains(&z);
    Column {
        h,
        surface: if path || (x - GATE.x).abs() <= 1 && (z - GATE.z).abs() <= 1 {
            Path
        } else {
            surf
        },
        wet,
        base,
        ceiling,
    }
}

#[derive(Clone)]
pub struct Chunk {
    pub key: Key,
    cells: Box<[Kind]>,
    cuts: Box<[column_cuts::Cuts; 256]>,
    /// Moving water only. Generated sea cells carry no extra allocation.
    pub(crate) runoff: std::collections::BTreeMap<usize, u8>,
    pub roof: [i16; 256],
    /// The top tile that catches a drop. Not the skylight height: clear
    /// construction, water and living canopies interrupt a vertical drop.
    pub eaves: [i16; 256],
}
impl Chunk {
    pub fn new(key: Key) -> Self {
        Self {
            key,
            cells: vec![Air; ((TOP - BASE) * SIDE * SIDE) as usize].into_boxed_slice(),
            cuts: Box::new([column_cuts::Cuts::default(); 256]),
            runoff: Default::default(),
            roof: [BASE as i16; 256],
            eaves: [(BASE - 1) as i16; 256],
        }
    }
    #[inline]
    pub fn id(x: i32, z: i32) -> usize {
        (((z & 15) << 4) | (x & 15)) as usize
    }
    #[inline]
    pub fn index(x: i32, y: i32, z: i32) -> usize {
        Self::id(x, z) * ((TOP - BASE) as usize) + (y - BASE) as usize
    }
    #[inline]
    pub fn at(&self, x: i32, y: i32, z: i32) -> Kind {
        if y >= TOP {
            return Air;
        }
        if y < BASE {
            return Bed;
        }
        self.cells[Self::index(x, y, z)]
    }
    #[inline]
    pub fn column(&self, x: i32, z: i32) -> &[Kind] {
        let i = Self::index(x, BASE, z);
        &self.cells[i..i + (TOP - BASE) as usize]
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, z: i32, k: Kind) {
        if (BASE..TOP).contains(&y) && key(x, z) == self.key {
            self.cells[Self::index(x, y, z)] = k;
        }
    }
    pub fn recalc(&mut self, x: i32, z: i32) {
        let i = Self::id(x, z);
        (self.cuts[i], self.roof[i], self.eaves[i]) = column_cuts::Cuts::read(self.column(x, z));
    }
    #[inline]
    pub(crate) fn walls(&self, x: i32, z: i32) -> u128 {
        self.cuts[Self::id(x, z)].wall
    }
    #[inline]
    pub(crate) fn occupied(&self, x: i32, z: i32) -> u128 {
        self.cuts[Self::id(x, z)].stock
    }
    #[inline]
    pub(crate) fn lights(&self, x: i32, z: i32) -> u128 {
        self.cuts[Self::id(x, z)].light
    }
    pub fn rebuild_roof(&mut self) {
        for z in 0..SIDE {
            for x in 0..SIDE {
                self.recalc(x, z);
            }
        }
    }
    fn column_fill(&mut self, x: i32, z: i32, c: Column, realm: Realm, s: u32) {
        if c.base == TOP {
            return;
        }
        let (xf, zf) = (x as f32, z as f32);
        let idx = Self::index(x, BASE, z);
        let col = &mut self.cells[idx..idx + (TOP - BASE) as usize];
        let h = c.h;
        let cave_center = -8.0 + noise(xf / 26., zf / 26., s ^ 2) * 15.;
        let cave_width = 9.0 * smooth((noise(xf / 20., zf / 20., s ^ 64) - 0.28) / 0.49);
        let tunnel = -19. + noise(xf / 16., zf / 16., s ^ 74) * 9.;
        let entrance = ((xf + 15.).powi(2) + (zf - 7.).powi(2)).sqrt() < 5.;
        let copper = bits(x / 3, z / 3, s ^ 72);
        for y in c.base..=h {
            let k = if realm != Realm::Orchard && y == BASE {
                Bed
            } else if realm != Realm::Orchard
                && (y < h - 3 || entrance)
                && (((y as f32 - cave_center).abs() < cave_width && (h > WATER + 2 || y < 0))
                    || (y as f32 - tunnel).abs() < 2.7 && c.wet > 0.33
                    || entrance
                        && ((xf + 15.).powi(2) + (zf - 7.).powi(2)).sqrt()
                            < (y as f32 + 12.) * 0.18)
            {
                Air
            } else if y == h {
                c.surface
            } else if y >= h - 2 {
                match c.surface {
                    Sand | Shingle => Sand,
                    Velvet => Fossil,
                    Frost => Cloud,
                    _ => Loam,
                }
            } else if ((copper >> 24) as i32 % 14 == y.rem_euclid(14)
                || (copper >> 24) as i32 % 14 == (y + 1).rem_euclid(14))
                && copper % 9 < 2
            {
                Vein
            } else if bits(x, z, s ^ (y as u32)).is_multiple_of(131) {
                realm.gem()
            } else {
                match realm {
                    Realm::Sound => {
                        if y < -8 {
                            Basalt
                        } else if y < 2 {
                            Slate
                        } else if (y + x.div_euclid(10)).rem_euclid(10) < 2 {
                            Ochre
                        } else {
                            Limestone
                        }
                    }
                    Realm::Hollow => {
                        if y.rem_euclid(7) < 3 {
                            Fossil
                        } else {
                            Basalt
                        }
                    }
                    Realm::Orchard => {
                        if y % 5 == 1 {
                            Limestone
                        } else {
                            Cloud
                        }
                    }
                }
            };
            col[(y - BASE) as usize] = k;
        }
        if realm != Realm::Orchard && h < WATER {
            for y in (h + 1)..=WATER {
                col[(y - BASE) as usize] = Tide;
            }
        }
        if c.ceiling < TOP {
            for y in c.ceiling..TOP {
                col[(y - BASE) as usize] = if y == TOP - 1 {
                    Bed
                } else if bits(x, z, s ^ 13) % 37 < 4 && y == c.ceiling {
                    Glint
                } else {
                    Basalt
                };
            }
        }
        let dice = bits(x, z, s ^ 1);
        let k = match realm {
            Realm::Sound => match dice % 140 {
                0..=23 => Rush,
                24..=29 => Fern,
                30..=33 => Poppy,
                34..=36 => Flax,
                37 => Bush,
                _ => Air,
            },
            Realm::Orchard => match dice % 100 {
                0..=16 => Rush,
                17..=24 => Flax,
                25..=28 => Poppy,
                29 => Bush,
                _ => Air,
            },
            Realm::Hollow => match dice % 120 {
                0..=12 => Glowcap,
                13..=19 => Fern,
                20..=23 => Flax,
                _ => Air,
            },
        };
        if (h > WATER || realm == Realm::Orchard)
            && matches!(c.surface, Sward | Turf | Velvet | Frost)
            && (!(-1..=1).contains(&x) || !(-6..=5).contains(&z))
            && col[(h - BASE) as usize] != Air
            && h + 1 < c.ceiling
        {
            col[(h + 1 - BASE) as usize] = k;
        }
    }
    fn canopy(&mut self, x: i32, y: i32, z: i32, r: i32, leaf: Kind, s: u32) {
        for dz in -r..=r {
            for dx in -r..=r {
                if key(x + dx, z + dz) != self.key
                    || !matches!(
                        self.at(x + dx, y, z + dz),
                        Air | Rush | Fern | Bush | Poppy | Flax | Glowcap
                    )
                {
                    continue;
                }
                if leaf_sample(IVec2::new(x, z), IVec2::new(dx, dz), y, r, s) {
                    self.set(x + dx, y, z + dz, leaf);
                }
            }
        }
    }
    pub(super) fn plant(&mut self, x: i32, y: i32, z: i32, h: i32, k: Kind, s: u32) {
        let trunk = match k {
            Cap | Coral => Stalk,
            Blossom | Starleaf => Birch,
            _ => Cedar,
        };
        for n in 0..h {
            self.set(x, y + n, z, trunk);
        }
        if k == Needles {
            for j in 0..(h - 2) {
                let ring = (j + 1) % 3;
                let r = spray_radius(h, j);
                self.canopy(x, y + h - j, z, r, k, s);
                if ring == 0 && j >= 4 {
                    for (a, b) in [(-1, 0), (1, 0), (0, 1), (0, -1)] {
                        self.set(x + a, y + h - j, z + b, trunk);
                    }
                }
            }
            self.set(x, y + h + 1, z, k);
        } else if k == Cap {
            self.canopy(x, y + h, z, 3, k, s);
            self.canopy(x, y + h + 1, z, 2, k, s);
            self.set(x, y + h + 2, z, Glint);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                self.set(x + dx, y + h - 1, z + dz, Glint);
            }
        } else {
            for (i, (dx, dz)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
                let top = y + h - 3 + ((s >> (i * 3)) % 3) as i32;
                self.set(x + dx, top - 1, z + dz, trunk);
                if (s >> i) & 1 == 1 {
                    self.set(x + dx * 2, top, z + dz * 2, trunk);
                }
                self.canopy(x + dx * 2, top + 1, z + dz * 2, 2, k, s);
                self.canopy(x + dx * 2, top + 2, z + dz * 2, 1, k, s);
                if k == Starleaf || k == Coral {
                    self.set(
                        x + dx * 2,
                        top,
                        z + dz * 2,
                        if k == Coral { Glint } else { Pearl },
                    );
                }
            }
            self.canopy(x, y + h, z, 3, k, s);
            self.canopy(x, y + h + 1, z, 2, k, s);
        }
    }

    fn belfry(&mut self, x: i32, y: i32, z: i32, realm: Realm) {
        let (stone, timber, roof, fire) = match realm {
            Realm::Sound => (Masonry, Cedar, Tile, Amber),
            Realm::Hollow => (Basalt, Stalk, Fossil, Glint),
            Realm::Orchard => (Cloud, Birch, Green, Pearl),
        };
        // Lantern room, open galleries, alternating bond, flared tiled eaves.
        for j in -9..=20i32 {
            let outer: i32 = match j {
                -9..=0 => 5,
                1..=4 => 4,
                5 => 5,
                6..=11 => 3,
                12 => 4,
                13..=16 => 2,
                17 => 4,
                18 => 3,
                19 => 2,
                _ => 1,
            };
            for dz in -outer..=outer {
                for dx in -outer..=outer {
                    let d = dx.abs().max(dz.abs());
                    let corner = dx.abs() == outer && dz.abs() == outer;
                    let axis = dx == 0 || dz == 0;
                    let k = match j {
                        -9..=0 => {
                            if corner {
                                timber
                            } else {
                                stone
                            }
                        }
                        1..=4 => {
                            if corner {
                                timber
                            } else if d == outer && axis && j <= 3 {
                                Air
                            } else if d == outer {
                                stone
                            } else {
                                Air
                            }
                        }
                        5 | 12 => {
                            if d == outer {
                                roof
                            } else {
                                Boards
                            }
                        }
                        6..=11 => {
                            if corner {
                                timber
                            } else if d == outer && (j == 8 || j == 9) && axis {
                                fire
                            } else if d == outer {
                                if j == 11 { roof } else { stone }
                            } else {
                                Air
                            }
                        }
                        13..=16 => {
                            if corner {
                                timber
                            } else if d <= 1 {
                                fire
                            } else {
                                Air
                            }
                        }
                        _ => {
                            if d == outer && corner && j == 17 {
                                Green
                            } else {
                                roof
                            }
                        }
                    };
                    self.set(x + dx, y + j, z + dz, k);
                }
            }
        }
        for j in 21..=25 {
            self.set(x, y + j, z, timber);
        }
        for i in 1..=5 {
            for j in 0..=1 {
                self.set(
                    x + i,
                    y + 25 - j - (i / 3),
                    z,
                    if i == 1 || j == 1 { Saffron } else { Sail },
                );
            }
        }
        // Broad stair from the tide. Keep a three-cell clearance over each
        // riser so a jumping player can climb from the mooring to the door.
        for r in 5..=13 {
            for j in -1..=1 {
                let top = y + 5 - r;
                for u in top - 2..top {
                    self.set(x + j, u, z + r, if j == 0 { stone } else { timber });
                }
                self.set(x + j, top, z + r, Boards);
                for k in 1..=4 {
                    self.set(x + j, top + k, z + r, Air);
                }
            }
            if r % 3 == 0 {
                for j in [-2, 2] {
                    for h in y - 11..=y + 6 - r {
                        self.set(x + j, h, z + r, timber);
                    }
                    self.set(x + j, y + 7 - r, z + r, Lamp);
                }
            }
        }
        // Two inside staircases, a workshop and a wrap-around viewing deck.
        for (i, (dx, dz)) in [(-3, 1), (-3, 0), (-3, -1), (-3, -2), (-2, -2)]
            .into_iter()
            .enumerate()
        {
            let h = y + i as i32 + 1;
            for dy in 1..=4 {
                self.set(x + dx, h + dy, z + dz, Air);
            }
            self.set(x + dx, h, z + dz, Boards);
        }
        for (i, (dx, dz)) in [(2, -2), (2, -1), (2, 0), (2, 1), (2, 2), (1, 2), (0, 2)]
            .into_iter()
            .enumerate()
        {
            let h = y + i as i32 + 6;
            for dy in 1..=4 {
                self.set(x + dx, h + dy, z + dz, Air);
            }
            self.set(x + dx, h, z + dz, Boards);
        }
        self.set(x + 2, y + 1, z - 2, Hearth);
        self.set(x + 1, y + 1, z - 2, Loom);
        self.set(x - 1, y + 1, z - 2, Store);
        self.set(x - 1, y + 1, z - 3, Lamp);
        for u in [-1, 1] {
            for v in [-1, 1] {
                self.set(x + u * 3, y + 13, z + v * 3, Green);
                self.set(x + u * 3, y + 14, z + v * 3, Lamp);
                for h in [5, 12, 17] {
                    let b = if h == 5 { 4 } else { 3 };
                    self.set(x + u * b, y + h - 1, z + v * b, timber);
                    self.set(x + u * b, y + h, z + v * b, Green);
                }
                for b in 0..2 {
                    self.set(
                        x + u * 2,
                        y + 8 + b,
                        z + v * 3,
                        if b == 0 { timber } else { fire },
                    );
                    self.set(
                        x + u * 3,
                        y + 8 + b,
                        z + v * 2,
                        if b == 0 { timber } else { fire },
                    );
                }
            }
        }
    }
    fn boat(&mut self, x: i32, z: i32) {
        // A little cutter tied beside the dock. A real hollow hull and rig,
        // with a walkable deck rather than decorative geometry.
        for j in -5..=5i32 {
            let beam = match j.abs() {
                5 => 0,
                4 => 1,
                _ => 2,
            };
            for i in -beam..=beam {
                self.set(x + i, WATER, z + j, Cedar);
                self.set(
                    x + i,
                    WATER + 1,
                    z + j,
                    if i.abs() == beam { Cedar } else { Ivory },
                );
                for h in 2..12 {
                    self.set(x + i, WATER + h, z + j, Air);
                }
                if i.abs() == beam {
                    self.set(x + i, WATER + 2, z + j, if j == 0 { Boards } else { Green });
                }
            }
        }
        for j in -1..=1 {
            self.set(x + j, WATER + 2, z - 3, Boards);
        }
        self.set(x, WATER + 3, z - 3, Lamp);
        self.set(x, WATER + 2, z + 3, Store);
        for y in 2..=11 {
            self.set(x, WATER + y, z, Cedar);
        }
        for y in 0..=6 {
            for j in 1..=(4 - y / 2) {
                let dx = if (1..=4).contains(&y) && j > 1 { 1 } else { 0 };
                self.set(
                    x + dx,
                    WATER + 4 + y,
                    z + j,
                    if y == 1 || y == 5 { Saffron } else { Sail },
                );
            }
        }
        for j in 1..=3 {
            self.set(x, WATER + 3, z + j, Cedar);
        }
    }

    pub(super) fn anchors(&mut self, realm: Realm, seed: u32) {
        let (stone, gem, wood, leaf) = match realm {
            Realm::Sound => (Limestone, Amber, Cedar, Needles),
            Realm::Hollow => (Fossil, Glint, Stalk, Cap),
            Realm::Orchard => (Cloud, Pearl, Birch, Starleaf),
        };
        let (x, y, z) = (GATE.x, GATE.y, GATE.z);
        for off in [-2, 2] {
            for j in 0..=4 {
                self.set(
                    x + off,
                    y + j,
                    z,
                    if j == 1 {
                        gem
                    } else if j == 3 {
                        wood
                    } else {
                        stone
                    },
                )
            }
            self.set(x + off, y + 5, z, Green);
        }
        for i in -3..=3i32 {
            self.set(x + i, y + 4, z, if i.abs() == 3 { Green } else { wood });
        }
        self.set(x, y + 3, z, gem);
        self.set(x, y + 1, z, Beacon);
        self.set(x, y, z, stone);
        self.set(x, y + 2, z, Air);
        for (u, v) in [(-4, -3), (-7, 1), (6, -1), (7, 3), (-6, -9)] {
            let h = sample(u, v, realm, seed).h;
            self.set(u, h + 1, v, if u == 6 || u == -6 { gem } else { stone });
        }
        for (u, v, t) in [
            (-4, 1, 7),
            (8, -2, 8),
            (-9, -7, 11),
            (10, 9, 10),
            (-13, 10, 9),
            (16, -19, 8),
        ] {
            let h = sample(u, v, realm, seed).h;
            if h > WATER {
                self.plant(
                    u,
                    h + 1,
                    v,
                    t,
                    if v == -2 && realm == Realm::Sound {
                        Blossom
                    } else {
                        leaf
                    },
                    bits(u, v, seed),
                )
            }
        }
        self.set(
            -3,
            16,
            2,
            if realm == Realm::Hollow {
                Glowcap
            } else {
                Rush
            },
        );
        self.set(
            -3,
            16,
            3,
            if realm == Realm::Hollow {
                Glowcap
            } else {
                Poppy
            },
        );
        self.set(
            2,
            16,
            0,
            if realm == Realm::Hollow {
                Glowcap
            } else {
                Bush
            },
        );
        if realm == Realm::Sound {
            self.belfry(TOWER.x, 14, TOWER.y, realm);
            // The final piling is a usable step from sea level.
            for i in 0..13 {
                for j in -1..=1 {
                    self.set(TOWER.x + j, 6, TOWER.y + 13 + i, Boards);
                    for y in 7..=10 {
                        self.set(TOWER.x + j, y, TOWER.y + 13 + i, Air);
                    }
                }
                if i % 4 == 0 {
                    for j in [-2, 2] {
                        for y in -7..=7 {
                            self.set(TOWER.x + j, y, TOWER.y + 13 + i, Cedar);
                        }
                        self.set(TOWER.x + j, 8, TOWER.y + 13 + i, Lamp);
                    }
                }
            }
            for j in -1..=1 {
                self.set(TOWER.x + j, 5, TOWER.y + 26, Boards);
                self.set(TOWER.x + j, 4, TOWER.y + 27, Boards);
                self.set(TOWER.x + j, 3, TOWER.y + 28, Boards);
            }
            self.boat(TOWER.x - 5, TOWER.y + 20);
        } else {
            for d in -10..=10i32 {
                for y in -10..=10i32 {
                    let r = d * d + y * y;
                    if (81..=111).contains(&r) {
                        let k = if (d + y).rem_euclid(5) == 0 {
                            gem
                        } else {
                            stone
                        };
                        self.set(-15 + d, 27 + y, -43, k);
                        self.set(-15 + d, 27 + y, -44, k);
                    }
                }
            }
        }
        // Keep the arrival corridor clear below the crowns.
        for i in -1..=1 {
            for j in -9..=6 {
                for v in 16..=18 {
                    if self.at(i, v, j).canopy() || self.at(i, v, j).sprig() {
                        self.set(i, v, j, Air);
                    }
                }
            }
        }
    }

    pub fn generate(ck: Key, realm: Realm, seed: u32) -> Self {
        Self::for_chart(ck, realm, seed, Edition::Channel)
    }
    pub fn for_chart(ck: Key, realm: Realm, seed: u32, edition: Edition) -> Self {
        #[cfg(test)]
        let _produce = crate::render::delivery::Span::new(ck, "generate");
        let mut chunk = Self::new(ck);
        let x0 = ck.x * SIDE;
        let z0 = ck.y * SIDE;
        let s = realm.seed(seed);
        for z in z0..z0 + SIDE {
            for x in x0..x0 + SIDE {
                let c = Trail::surface(x, z, realm, seed, edition);
                chunk.column_fill(x, z, c, realm, s);
            }
        }
        // Deterministic grove candidates, including the halo of neighbouring chunks.
        for gz in (z0 - 5).div_euclid(6)..=(z0 + SIDE + 4).div_euclid(6) {
            for gx in (x0 - 5).div_euclid(6)..=(x0 + SIDE + 4).div_euclid(6) {
                let q = bits(gx, gz, s ^ 147);
                let x = gx * 6 + (q % 5) as i32;
                let z = gz * 6 + ((q >> 5) % 5) as i32;
                let Some(c) = grove_site(x, z, realm, seed, edition) else {
                    continue;
                };
                if let Some((k, h)) = crown_spec(q, c.wet, realm) {
                    chunk.plant(x, c.h + 1, z, h, k, q);
                } else if q % 5 < 2 {
                    let k = if q.is_multiple_of(2) {
                        realm.gem()
                    } else {
                        match realm {
                            Realm::Sound => Limestone,
                            Realm::Orchard => Cloud,
                            Realm::Hollow => Fossil,
                        }
                    };
                    chunk.set(x, c.h + 1, z, k);
                    if q.is_multiple_of(4) {
                        chunk.set(x, c.h + 2, z, k);
                        chunk.set(x + 1, c.h + 1, z, k);
                    }
                }
            }
        }
        if ck.x.abs() <= 3 && (-4..=2).contains(&ck.y) {
            if edition == Edition::Early {
                chunk.anchors(realm, seed);
            } else {
                chunk.surveyed_landmarks(realm, seed);
                if edition.repaired() && realm == Realm::Orchard {
                    chunk.repair_span();
                }
            }
        }
        if edition.southern(seed) && realm == Realm::Sound {
            Trail::new(seed).dress(&mut chunk);
        }
        if matches!(edition, Edition::Districts(_)) {
            districts::stamp(&mut chunk, realm, seed);
        }
        if let Some(origin) = edition.observatory()
            && realm == Realm::Sound
        {
            chunk.far_isle(origin, seed);
        }
        chunk.rebuild_roof();
        chunk
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chunks_use_floor_coordinates() {
        assert_eq!(key(-16, -1), IVec2::new(-1, -1));
        assert_eq!(key(-17, 16), IVec2::new(-2, 1));
    }
    #[test]
    fn repeatable_and_safe_in_all_realms() {
        for realm in Realm::all() {
            for seed in [SEED, 0, u32::MAX] {
                let a = Chunk::generate(key(0, 5), realm, seed);
                assert_eq!(a.cells, Chunk::generate(key(0, 5), realm, seed).cells);
                assert!(a.at(0, 15, 5).solid());
                assert_eq!(a.at(0, 16, 5), Air);
                assert_eq!(a.at(0, 17, 5), Air);
                let p = realm.bell();
                let b = Chunk::generate(key_at(p), realm, seed);
                assert_eq!(b.at(p.x, p.y + 1, p.z), Beacon);
            }
        }
    }
}

// Sampling the same tree roots twice must never change an existing save's
// underlying terrain. The pre-refactor reference covers every generator
// family, three realms, the launch site, crossing sectors, districts and
// distant mirrored coordinates. Harness uses FNV-1a, not a save checksum.
#[cfg(test)]
#[test]
fn grove_refactor_preserves_all_earlier_terrain() {
    let mut keys = Vec::new();
    for edition in [
        Edition::Early,
        Edition::Survey,
        Edition::Channel,
        Edition::Meridian(1),
        Edition::Coast(Some(7)),
        Edition::Districts(None),
    ] {
        for realm in Realm::all() {
            let mut fingerprint = 0xcbf29ce484222325u64;
            for seed in [SEED, 3606, 0xc001_feef] {
                for (x, z) in [
                    (0, 0),
                    (-1, -1),
                    (1, 2),
                    (-2, 3),
                    (-3, -8),
                    (9, 0),
                    (-9, 0),
                    (0, 10),
                    (0, -12),
                    (7, -14),
                    (9, -17),
                    (12, -23),
                    (17311, -19678),
                    (-174019, 155105),
                ] {
                    let chunk = Chunk::for_chart(IVec2::new(x, z), realm, seed, edition);
                    let cells = chunk.cells.iter().map(|&kind| kind as u8);
                    let roofs = chunk
                        .roof
                        .into_iter()
                        .chain(chunk.eaves)
                        .flat_map(i16::to_le_bytes);
                    for byte in cells.chain(roofs) {
                        fingerprint = (fingerprint ^ u64::from(byte)).wrapping_mul(0x100000001b3);
                    }
                }
            }
            keys.push(fingerprint);
        }
    }
    assert_eq!(
        keys,
        [
            0xe637_2f84_2ec2_9488,
            0x007e_c106_9679_ad5f,
            0xe9c1_781a_8211_e3dc,
            0x8239_5cf5_18dc_92c9,
            0xf7a9_a947_7a8e_789a,
            0x4ef3_59bd_0284_059f,
            0x8239_5cf5_18dc_92c9,
            0xf7a9_a947_7a8e_789a,
            0x4ef3_59bd_0284_059f,
            0x8239_5cf5_18dc_92c9,
            0xf7a9_a947_7a8e_789a,
            0x4ef3_59bd_0284_059f,
            0x5c9c_f5e2_799b_d728,
            0xf7a9_a947_7a8e_789a,
            0x4ef3_59bd_0284_059f,
            0x9faf_c1a0_b8db_77ba,
            0xa343_f868_89fa_f84c,
            0xa18f_ba9c_aee5_90a4
        ]
    );
}
