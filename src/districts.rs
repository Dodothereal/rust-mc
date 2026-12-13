//! The Outer Ports. A sparse, deterministic chart with six working places.
//! Ground relief, solid near-field blocks and the distant skyline have one
//! coordinate frame. A port is never attached to an existing sparse save.
use super::*;
use glam::ivec2;
use std::sync::OnceLock;
#[path = "port_houses.rs"]
mod houses;
#[cfg(test)]
#[path = "district_tests.rs"]
mod tests;

const EXTENT: i32 = 21;
const BREADTH: i32 = EXTENT * 2 + 1;
const LOW: i32 = -4;
const HIGH: i32 = 31;
const HEIGHT: usize = (HIGH - LOW + 1) as usize;
const STYLES: usize = 4;
const PORTS: [Port; 6] = [Mill, Row, Foundry, Baths, Archive, Loft];
const X_PITCH: i32 = 160;
const Z_PITCH: i32 = 192;
const CROSSING: i32 = 144;
const TRACK: i32 = 2;
const ROAD_START: i32 = 40;
const GATE_WIDTH: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
enum Port {
    Mill,
    Row,
    Foundry,
    Baths,
    Archive,
    Loft,
}
use Port::*;

#[derive(Clone, Copy, Debug)]
struct Site {
    port: Port,
    style: usize,
    centre: Key,
    right: Key,
    front: Key,
    realm: Realm,
    seed: u32,
}
impl Site {
    fn level(self) -> i32 {
        let c = sample(self.centre.x, self.centre.y, self.realm, self.seed);
        match self.realm {
            Realm::Sound => c.h.clamp(6, 43),
            Realm::Hollow => c.h.clamp(7, 17),
            Realm::Orchard if c.base == TOP => 21,
            Realm::Orchard => c.h.clamp(14, 33),
        }
    }
    fn local(self, x: i32, z: i32) -> (i32, i32) {
        let delta = ivec2(x, z) - self.centre;
        (delta.dot(self.right), delta.dot(self.front))
    }
    fn plan(self) -> &'static Plan {
        // Each plan is milled only once for the lifetime of the process.
        // No cache keys contain world positions or user edits.
        static TABLE: [OnceLock<Plan>; PORTS.len() * STYLES] =
            [const { OnceLock::new() }; PORTS.len() * STYLES];
        TABLE[self.port as usize * STYLES + self.style]
            .get_or_init(|| Draft::build(self.port, self.style))
    }
}

/// Reserve all sixteen possible meridian frames from day one. Taking the
/// passage later must not amputate a building that was visible beforehand.
fn protected(p: Key) -> bool {
    if p.x.abs() < 1_572_600 || p.y.abs() < 1_310_450 {
        return false;
    }
    (0..crate::soundings::CHARTS).any(|i| {
        let q = crate::soundings::anchor(i);
        (q.x - p.x).abs() <= 214 && (q.z - p.y).abs() <= 214
    })
}

/// A single integer bucket is sufficient. Its lodge, apron and all tree
/// cut-outs end inside the bucket even when an entire 16-cell chunk is
/// selected by its centre. No neighbour list or chunk ordering is involved.
fn site(x: i32, z: i32, realm: Realm, seed: u32) -> Option<Site> {
    let gx = (x + X_PITCH / 2).div_euclid(X_PITCH);
    let gz = (z + Z_PITCH / 2).div_euclid(Z_PITCH);
    if gx == 0 && gz == 0 {
        return None;
    }
    let roll = bits(gx, gz, realm.seed(seed) ^ 0xd93d_12a3);
    let (port, centre, front) = match (gx, gz) {
        (1, 0) => (
            match realm {
                Realm::Sound => Mill,
                Realm::Hollow => Archive,
                Realm::Orchard => Loft,
            },
            ivec2(CROSSING, TRACK),
            -IVec2::X,
        ),
        (-1, 0) => (
            match realm {
                Realm::Sound => Row,
                Realm::Hollow => Baths,
                Realm::Orchard => Row,
            },
            ivec2(-CROSSING, TRACK),
            IVec2::X,
        ),
        (0, 1) => (
            if realm == Realm::Orchard {
                Loft
            } else {
                Foundry
            },
            ivec2(0, 162),
            -IVec2::Y,
        ),
        (0, -1) => (
            if realm == Realm::Orchard {
                Archive
            } else {
                Baths
            },
            ivec2(0, -183),
            IVec2::Y,
        ),
        _ => {
            if roll % 100 >= 43 {
                return None;
            }
            let jitter = hash(roll ^ 0x9162);
            let centre = ivec2(
                gx * X_PITCH + (jitter % 49) as i32 - 24,
                gz * Z_PITCH + ((jitter >> 11) % 69) as i32 - 34,
            );
            if (centre.abs().max_element() as u32) + 52 >= crate::meridian::LIMIT
                || (realm == Realm::Sound && protected(centre))
            {
                return None;
            }
            let front = [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y][(jitter >> 30) as usize];
            let choice = ((roll >> 7) & 3) as usize;
            let port = match realm {
                Realm::Sound => [Mill, Row, Foundry, Baths][choice],
                Realm::Hollow => [Archive, Baths, Foundry, Archive][choice],
                Realm::Orchard => [Loft, Row, Archive, Loft][choice],
            };
            (port, centre, front)
        }
    };
    let hand = if roll & 0x10000 == 0 { 1 } else { -1 };
    Some(Site {
        port,
        style: ((roll >> 21) % STYLES as u32) as usize,
        centre,
        right: ivec2(front.y, -front.x) * hand,
        front,
        realm,
        seed,
    })
}

#[derive(Clone, Copy)]
struct Lane {
    distance: i32,
    start: i32,
    lateral: i32,
}
impl Lane {
    fn at(x: i32, z: i32, realm: Realm, seed: u32) -> Option<Self> {
        let distance = x.abs();
        // On the Orchard the bridge on the original route remains broken.
        // The outer viaduct starts beyond its far shore; it is not a bypass.
        let start = match realm {
            Realm::Sound => ROAD_START,
            Realm::Hollow => 51,
            Realm::Orchard => 73,
        };
        if !(start..CROSSING - EXTENT).contains(&distance) || (z - TRACK).abs() > 13 {
            return None;
        }
        let t = distance - start;
        let length = CROSSING - EXTENT - start;
        let bend = (t / 3).min((length - t) / 3).min(5);
        let turn = if hash(seed ^ x.signum() as u32) & 1 == 0 {
            1
        } else {
            -1
        };
        let centre = TRACK
            + turn
                * if t < length / 2 {
                    bend.min((length / 2 - t) / 2)
                } else {
                    -bend.min((t - length / 2) / 2)
                };
        let lateral = z - centre;
        (lateral.abs() <= 8).then_some(Self {
            distance,
            start,
            lateral,
        })
    }
    fn floor(self, x: i32, realm: Realm, seed: u32) -> i32 {
        let approach = if realm == Realm::Sound {
            headland(x)
        } else {
            (self.start - 1) * x.signum()
        };
        let first = sample(approach, TRACK, realm, seed);
        let a = match realm {
            Realm::Sound => first.h.max(WATER + 1),
            Realm::Hollow => first.h.clamp(WATER + 1, 24),
            Realm::Orchard => {
                if first.base == TOP {
                    19
                } else {
                    first.h.clamp(12, 31)
                }
            }
        };
        let b = site(CROSSING * x.signum(), TRACK, realm, seed)
            .unwrap()
            .level();
        let run = CROSSING - EXTENT - self.start;
        // A straight rational grade never exceeds one cell in a single step.
        a + ((b - a) * (self.distance - self.start)) / run
    }
    fn post(self) -> bool {
        self.lateral.abs() == 2 && (self.distance - self.start) % 14 == 1
    }
}
/// Thin floating land is folded out of empty sky rather than interpolated
/// from the void sentinel. The inner edge is always deep enough for pools.
fn blend(mut c: Column, realm: Realm, h: i32, weight: f32, surface: Kind, depth: i32) -> Column {
    if weight <= 0. {
        return c;
    }
    if c.base == TOP {
        if weight < 0.26 {
            return c;
        }
        c.h = h - ((1. - weight) * 5.) as i32;
        c.base = c.h - (depth as f32 * weight) as i32 - 1;
    } else {
        c.h = mix(c.h as f32, h as f32, weight).round() as i32;
        if realm == Realm::Orchard {
            c.base = c
                .base
                .min(c.h - 2 - (depth as f32 * weight) as i32)
                .max(BASE + 1);
        }
    }
    if realm == Realm::Hollow {
        c.ceiling = c.ceiling.max(c.h + (weight * 28.) as i32 + 3).min(TOP - 1);
    }
    if weight >= 0.999 {
        c.surface = surface;
    } else if c.h > WATER + 2 && c.surface == Sand {
        c.surface = Sward;
    }
    c
}

pub(super) fn surface(x: i32, z: i32, realm: Realm, seed: u32, base: Column) -> Column {
    if let Some(lane) = Lane::at(x, z, realm, seed) {
        let a = lane.lateral.abs();
        let h = lane.floor(x, realm, seed);
        let k = if a == 0 {
            Path
        } else if a == 1 {
            if x.abs() % 9 == 0 { Boards } else { Shingle }
        } else if lane.post() {
            Masonry
        } else if realm == Realm::Orchard {
            Frost
        } else {
            Turf
        };
        return blend(base, realm, h, smooth((8 - a) as f32 / 6.), k, 3);
    }
    let Some(s) = site(x, z, realm, seed) else {
        return base;
    };
    let (u, v) = s.local(x, z);
    let (a, b) = (u.abs(), v.abs());
    if a.max(b) > 40 {
        return base;
    }
    let apron = (a.max(b) - 16).max((a + b - 27) / 2);
    let distance = if v > 0 {
        apron.min((a - 3).max(v - EXTENT))
    } else {
        apron
    };
    let weight = if distance <= 0 {
        1.
    } else {
        let salt = unit(x.div_euclid(5), z.div_euclid(5), seed ^ 76);
        smooth(1. - distance as f32 / (15. + salt * 7.))
    };
    if weight <= 0. {
        return base;
    }
    let finish = match s.port {
        Mill => Sand,
        Row => Path,
        Foundry => Shingle,
        Baths | Archive => HarborStone,
        Loft => Frost,
    };
    blend(
        base,
        realm,
        s.level(),
        weight,
        finish,
        9 + (bits(x, z, seed) % 4) as i32,
    )
}

pub(super) fn reserved(x: i32, z: i32, realm: Realm, seed: u32) -> bool {
    if Lane::at(x, z, realm, seed).is_some() {
        return true;
    }
    site(x, z, realm, seed).is_some_and(|s| {
        let (u, v) = s.local(x, z);
        u.abs().max(v.abs()) <= 22 || (u.abs() <= 8 && (0..=26).contains(&v))
    })
}

/// A final cut contains just the painted cells. In particular None is not
/// Air: it preserves unaffected ore, tunnels and the whole surrounding sea.
#[derive(Clone, Copy)]
struct Mark {
    y: i8,
    kind: Kind,
}
struct Plan {
    ends: Box<[u16]>,
    ink: Box<[Mark]>,
}
impl Plan {
    fn column(&self, u: i32, v: i32) -> &[Mark] {
        if u.abs().max(v.abs()) > EXTENT {
            return &[];
        }
        let i = ((v + EXTENT) * BREADTH + u + EXTENT) as usize;
        &self.ink[self.ends[i] as usize..self.ends[i + 1] as usize]
    }
}
struct Draft {
    paint: Vec<Option<Kind>>,
    style: i32,
}
impl Draft {
    fn set(&mut self, u: i32, y: i32, v: i32, k: Kind) {
        assert!(u.abs().max(v.abs()) <= EXTENT && (LOW..=HIGH).contains(&y));
        let offset = ((v + EXTENT) * BREADTH + u + EXTENT) as usize * HEIGHT;
        self.paint[offset + (y - LOW) as usize] = Some(k);
    }
    fn build(port: Port, style: usize) -> Plan {
        let mut d = Self {
            paint: vec![None; (BREADTH * BREADTH) as usize * HEIGHT],
            style: style as i32,
        };
        d.house(port);
        let mut ends = Vec::with_capacity((BREADTH * BREADTH + 1) as usize);
        let mut ink = Vec::with_capacity(4000);
        ends.push(0);
        for col in d.paint.as_chunks::<HEIGHT>().0 {
            for (i, &v) in col.iter().enumerate() {
                if let Some(kind) = v {
                    ink.push(Mark {
                        y: (i as i32 + LOW) as i8,
                        kind,
                    });
                }
            }
            ends.push(u16::try_from(ink.len()).expect("port paint limit"));
        }
        Plan {
            ends: ends.into_boxed_slice(),
            ink: ink.into_boxed_slice(),
        }
    }
}

/// The historic launch preview occupies [-32,31], inclusive. Start the
/// raised loggia at the *next* cell. Cutting a bore rather than flattening
/// the whole hillside retains the tree canopy and ore above the road.
fn headland(x: i32) -> i32 {
    if x < 0 { -32 } else { 31 }
}
fn arcade_rib(x: i32) -> bool {
    let d = x.abs();
    d == headland(x).abs() + 1 || d == ROAD_START - 1 || d == 36
}
fn arcade_cap(x: i32, col: i32) -> Kind {
    if !arcade_rib(x) {
        Boards
    } else if col == 3 {
        Cedar
    } else if x < 0 {
        Brick
    } else {
        Green
    }
}
fn arcade(c: &mut Chunk, seed: u32) {
    let sign = c.key.x.signum();
    let end = headland(sign).abs();
    let h = sample(headland(sign), TRACK, Realm::Sound, seed)
        .h
        .max(WATER + 1);
    let tile = if sign < 0 { Brick } else { Green };
    for d in end + 1..ROAD_START {
        let x = sign * d;
        let rib = arcade_rib(x);
        for a in -GATE_WIDTH..=GATE_WIDTH {
            let z = TRACK + a;
            let col = a.abs();
            // The public floor is a continuous three cells wide. Where
            // the ridge falls away the ribs continue down as real piles.
            if rib && col >= 2 {
                let ground = sample(x, z, Realm::Sound, seed).h;
                for y in ground..h - 1 {
                    c.set(x, y, z, Masonry);
                }
            }
            c.set(x, h - 1, z, if rib { Masonry } else { Boards });
            c.set(
                x,
                h,
                z,
                if col == 0 {
                    Path
                } else if col == 3 {
                    tile
                } else {
                    Shingle
                },
            );
            let rise = 7 - (col + 1) / 2;
            for dy in 1..=rise {
                let k = match (col, dy) {
                    _ if dy == rise => arcade_cap(x, col),
                    (3, 1) => Masonry,
                    (3, 3) if rib => Lamp,
                    (3, _) if rib => Cedar,
                    (3, _) if dy < 4 => Air,
                    (3, _) => Boards,
                    (2, 4) if rib => tile,
                    (0, 5) if rib => Lamp,
                    _ if dy == rise - 1 => {
                        if rib {
                            Cedar
                        } else {
                            Boards
                        }
                    }
                    _ => Air,
                };
                c.set(x, h + dy, z, k);
            }
        }
    }
}

pub(super) fn stamp(c: &mut Chunk, realm: Realm, seed: u32) {
    let a = c.key * SIDE;
    let mid = a + IVec2::splat(SIDE / 2);
    if realm == Realm::Sound && mid.x.abs() == ROAD_START && mid.y.abs() == SIDE / 2 {
        arcade(c, seed);
    }
    // Keep freestanding markers in both directions. These use only the
    // earlier vocabulary all the way up to the first port threshold.
    if mid.y.abs() <= 24 && (31..=132).contains(&mid.x.abs()) {
        for x in a.x..a.x + SIDE {
            for z in a.y..a.y + SIDE {
                if let Some(lane) = Lane::at(x, z, realm, seed)
                    && lane.post()
                {
                    let h = lane.floor(x, realm, seed);
                    c.set(x, h + 1, z, Cedar);
                    c.set(x, h + 2, z, if x < 0 { Brick } else { Green });
                    c.set(x, h + 3, z, Lamp);
                }
            }
        }
    }
    let Some(s) = site(mid.x, mid.y, realm, seed) else {
        return;
    };
    if (s.centre - mid).abs().max_element() > EXTENT + SIDE / 2 {
        return;
    }
    let h = s.level();
    let plan = s.plan();
    for z in a.y..a.y + SIDE {
        for x in a.x..a.x + SIDE {
            let (u, v) = s.local(x, z);
            for mark in plan.column(u, v) {
                c.set(x, h + i32::from(mark.y), z, mark.kind);
            }
        }
    }
}

/// Landmarks must still exist over their correct mountain when the rest of
/// the far field is decimated. Read exact roof material from the same
/// column cuts, never a second hand-drawn approximation of the silhouette.
#[allow(dead_code)] // Also built without the optional far-field renderer.
pub(crate) fn skyline(
    x: i32,
    z: i32,
    realm: Realm,
    seed: u32,
    edition: Edition,
) -> Option<(i32, Kind)> {
    if realm == Realm::Sound
        && let Some(p) = edition.observatory()
    {
        let u = x - p.x;
        let v = z - p.z;
        if u.abs().max(v.abs()) <= 130 && u * u + v * v <= 130 * 130 {
            return Some(meridian_top(u, v, p, seed));
        }
    }
    if !matches!(edition, Edition::Districts(_)) {
        return None;
    }
    if realm == Realm::Sound
        && (headland(x).abs() + 1..ROAD_START).contains(&x.abs())
        && (z - TRACK).abs() <= GATE_WIDTH
    {
        let floor = sample(headland(x), TRACK, realm, seed).h.max(WATER + 1);
        let roof = floor + 7 - ((z - TRACK).abs() + 1) / 2;
        if sample(x, z, realm, seed).h <= roof {
            return Some((roof, arcade_cap(x, (z - TRACK).abs())));
        }
    }
    if let Some(lane) = Lane::at(x, z, realm, seed)
        && lane.post()
    {
        return Some((lane.floor(x, realm, seed) + 3, Lamp));
    }
    let s = site(x, z, realm, seed)?;
    let (u, v) = s.local(x, z);
    if u.abs().max(v.abs()) > EXTENT {
        return None;
    }
    let mark = s.plan().column(u, v).iter().rev().find(|m| m.kind != Air)?;
    Some((s.level() + i32::from(mark.y), mark.kind))
}

/// A far-view proxy for the existing observatory: exact coast relief and
/// paving, plus silhouettes of the three instruments and navigation arches.
/// Tiny decorative pennants and individual trees stay in the near field.
fn meridian_top(u: i32, v: i32, p: IVec3, seed: u32) -> (i32, Kind) {
    use crate::soundings::{ARCHES, LENSES};
    for (i, lens) in LENSES.into_iter().enumerate() {
        let x = (u - lens.x).abs();
        let z = (v - lens.z).abs();
        if x.max(z) <= 2 {
            return if x + z == 0 {
                (lens.y, [Amber, Glint, Pearl][i])
            } else if x == 2 && z == 2 {
                (lens.y - 4, Lamp)
            } else {
                (lens.y - 5, Green)
            };
        }
    }
    for (x, z) in ARCHES {
        let n = (x - u).abs();
        if n <= 9 && (v - z).abs() <= 1 {
            return (18 - n * n / 13, Green);
        }
    }
    if let Some(finish) = observatory::paving(u, v) {
        return finish;
    }
    let r = ((u * u + v * v) as f32).sqrt();
    let raw = observatory::coast(u, v, seed);
    let h = if r > 90. {
        let prev = sample(p.x + u, p.z + v, Realm::Sound, seed).h;
        mix(raw as f32, prev as f32, smooth((r - 90.) / 40.)).round() as i32
    } else {
        raw
    };
    let k = if h < WATER {
        Tide
    } else if h < 6 {
        if bits(u, v, seed ^ 83).is_multiple_of(11) {
            Shingle
        } else {
            Sand
        }
    } else if h > 27 {
        Frost
    } else if bits(u, v, seed ^ 83) % 8 < 3 {
        Turf
    } else {
        Sward
    };
    (h.max(WATER), k)
}
