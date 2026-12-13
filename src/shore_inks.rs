//! Breakwater: deliberate low-resolution cuts. One knot is two texels on
//! the source plate. Stone, turf and bark read at 16×16; finer cuts are
//! reserved for a rim of light, a crack or the tooth of a tool.
//! All ramps run from cool reflected light to warm sun.
use super::*;

#[derive(Clone, Copy)]
struct Dye([u32; 7]);
impl Dye {
    fn ink(self, n: i32) -> u32 {
        self.0[n.clamp(0, 6) as usize]
    }
}
const EARTH: Dye = Dye([
    0x4e3435, 0x684338, 0x85513c, 0x955d42, 0xa96e4b, 0xc0865c, 0xd1936a,
]);
const CLAY: Dye = Dye([
    0x764239, 0x894935, 0xa15638, 0xb46241, 0xc4744e, 0xd78b5c, 0xe3a06a,
]);
const DUNE: Dye = Dye([
    0x987049, 0xb68b57, 0xd2ab70, 0xe6c285, 0xf2d097, 0xf7deaa, 0xffedc2,
]);
const PATH: Dye = Dye([
    0x775538, 0x93653c, 0xac7744, 0xc49250, 0xd19e5c, 0xdfb472, 0xf0cd88,
]);
const GRIT: Dye = Dye([
    0x544e52, 0x726867, 0x8c8179, 0xa69a8b, 0xb4aa97, 0xc4bba3, 0xe1d1b3,
]);
const DOWNS: Dye = Dye([
    0x304d32, 0x496832, 0x61843d, 0x80a542, 0x92b54e, 0xabc75b, 0xc3d575,
]);
const FERN: Dye = Dye([
    0x173e34, 0x245732, 0x3e773c, 0x579544, 0x68a74b, 0x83bb5b, 0xa3ce6d,
]);
const KELP: Dye = Dye([
    0x1d515e, 0x286875, 0x307e80, 0x3e948d, 0x4ea595, 0x63b79f, 0x90d6b3,
]);
const ORCHARD: Dye = Dye([
    0x9d5a40, 0xbc784f, 0xce9656, 0xd5a45c, 0xe4b560, 0xf6c776, 0xffe399,
]);
const CHALK: Dye = Dye([
    0x7d6757, 0x9d8471, 0xafa08b, 0xc5b29b, 0xd3c0a5, 0xead8b6, 0xffefcf,
]);
const SHALE: Dye = Dye([
    0x333345, 0x444859, 0x565c6a, 0x66707a, 0x74818d, 0x8a99a3, 0xabb7bb,
]);
const BASALT: Dye = Dye([
    0x242033, 0x38354b, 0x483e56, 0x564f68, 0x6a6279, 0x847889, 0x968a9c,
]);
const FOSSIL: Dye = Dye([
    0x343858, 0x484769, 0x565983, 0x6c6798, 0x7c78a7, 0x948fbd, 0xb5b0d0,
]);
const CLOUD: Dye = Dye([
    0x996c8d, 0xbf839b, 0xd69aa4, 0xe4acac, 0xeebfb3, 0xffddc6, 0xffedd7,
]);
const BARK: Dye = Dye([
    0x432629, 0x60392a, 0x78462b, 0x945932, 0xb17340, 0xcf9451, 0xdaa360,
]);
const PALE: Dye = Dye([
    0x463738, 0x735846, 0xb79f7e, 0xd2b99a, 0xe3d1b0, 0xefe1c2, 0xffefd2,
]);
const PLANK: Dye = Dye([
    0x533437, 0x724434, 0x915831, 0xb5723f, 0xcb8a4c, 0xe1a35b, 0xf2c174,
]);
const CLEAN: Dye = Dye([
    0x76513f, 0x92633e, 0xb07f53, 0xd4a26b, 0xe7bd85, 0xf4d098, 0xfbe2b8,
]);
const NEEDLE: Dye = Dye([
    0x102e2d, 0x1a4536, 0x255e3e, 0x347a49, 0x558f4a, 0x72a959, 0x97be5b,
]);
const PINK: Dye = Dye([
    0x71354d, 0x913e50, 0xbe5c63, 0xe7857c, 0xf49c8b, 0xffbb9e, 0xffdfbc,
]);
const CAP: Dye = Dye([
    0x36346a, 0x51417d, 0x6c4a9e, 0x875abb, 0xad83d0, 0xd2acd7, 0xffc8de,
]);
const FRUIT: Dye = Dye([
    0x601f30, 0x872d2b, 0xb83727, 0xd64823, 0xee681c, 0xff9a41, 0xffd282,
]);
const SKY: Dye = Dye([
    0x184658, 0x226675, 0x269396, 0x49c4bf, 0x76efe0, 0xb4ffec, 0xf3ffef,
]);
const GOLD: Dye = Dye([
    0x884530, 0xb05a28, 0xd67629, 0xf99729, 0xffc452, 0xffdf85, 0xfff8c3,
]);

// Deterministic motif placement on a torus, in whole knots. Wrapping the
// *neighbourhood* rather than the result keeps marks intact across faces.
fn die(x: i32, y: i32, s: u32) -> i32 {
    (bits(x.rem_euclid(16), y.rem_euclid(16), s) & 0xffff) as i32
}
fn near(d: i32) -> i32 {
    (d + 8).rem_euclid(16) - 8
}
fn grain(x: i32, y: i32, seed: u32) -> i32 {
    let a = die(x, y, seed) % 11;
    match a {
        0 => -2,
        1..=3 => -1,
        4..=7 => 0,
        8 | 9 => 1,
        _ => 2,
    }
}
fn gravel(d: Dye, x: i32, y: i32, s: u32, rich: bool) -> u32 {
    let broad = die(x / 4, y / 3, s ^ 151) % 3 - 1;
    let chip = die(x, y, s ^ 17) % 73;
    let foot = die(x, y - 1, s ^ 17) % 73;
    let mut blade = grain(x, y, s);
    if blade.abs() == 2 && rich {
        blade = blade.signum();
    }
    let mut ink = d.ink(3 + broad + blade);
    if chip < 4 {
        ink = if chip == 0 && !rich {
            GRIT.ink(3)
        } else {
            d.ink(1)
        }
    } else if foot < 4 {
        ink = if foot == 0 && !rich {
            GRIT.ink(5)
        } else {
            d.ink(5)
        }
    }
    if rich && (x + y).rem_euclid(7) == 1 && die(x / 3, y / 2, s ^ 5) % 6 == 0 {
        ink = d.ink(5)
    }
    ink
}
fn soil(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    if k == Loam {
        return gravel(EARTH, x, y, s, false);
    }
    if k == Ochre {
        let run = if top { x + (y / 4) } else { x / 6 };
        let lip = (y + run / 2 + ((x + 1) / 7) % 2).rem_euclid(7);
        let light = match lip {
            0 => -2,
            1 => 0,
            2 | 5 => 1,
            _ => 0,
        };
        return CLAY.ink(
            3 + light + grain(x / 3, y, s).clamp(-1, 1) + i32::from(die(x, y, s ^ 39) % 16 == 0),
        );
    }
    if k == Shingle {
        // Rounded pebbles: a light shoulder on the leading edge and a short
        // low shadow under each. Bands are staggered, not a regular cobble.
        let row = (y / 2) % 8;
        let x = (x + 2 * row + die(0, row, s) % 3) % 16;
        let q = die(x / 4, row, s);
        let l = match (x % 4, y % 2) {
            (0, 0) => 1,
            (3, 1) => 0,
            (1, 0) => 5,
            (3, 0) if q % 3 == 0 => 2,
            (_, 0) => 4,
            _ => 2,
        };
        return if q % 7 == 1 {
            CHALK.ink(l - 1)
        } else {
            GRIT.ink(l + q % 3 - 1)
        };
    }
    if k == Path {
        let r = (x + 2 * (y / 3)) % 16;
        let step = die(r / 3, y, s) % 6;
        let a = die(x, y, s ^ 34) % 59;
        if a < 3 {
            return GRIT.ink(2 + a);
        }
        if !top && y > 3 {
            return gravel(EARTH, x, y, s, false);
        }
        return PATH.ink(
            3 + match step {
                0 => -2,
                1 => -1,
                4 => 1,
                5 if r % 3 == 0 => 2,
                _ => 0,
            },
        );
    }
    // Small paired shell impressions and broken windward ridges in sand.
    let shell = match (x, y) {
        (3 | 5, 4) | (4, 5) | (10, 10) => -2,
        (4, 4) | (5, 3) | (9, 10) | (10, 11) => 2,
        _ => 0,
    };
    let wave = (y + ((x + 3) / 5) + (x / 7) * 2 + (s % 7) as i32) % 11;
    let fold = match wave {
        0 => -1,
        1 => 1,
        _ => 0,
    };
    let light = match die(x, y, s) % 13 {
        0 => 2,
        1 | 2 => 1,
        3 | 4 => -1,
        5 => -2,
        _ => 0,
    };
    DUNE.ink(3 + shell + fold + light)
}
fn meadow(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let (grass, base) = match k {
        Sward => (DOWNS, EARTH),
        Turf => (FERN, EARTH),
        Velvet => (KELP, FOSSIL),
        _ => (ORCHARD, CLOUD),
    };
    let hem = 2 + die(x / 2, 1, s) % 3 + die(x, 1, s ^ 7) % 2;
    if !top {
        return match y - hem {
            r if r > 2 => {
                if die(x, 0, s) % 11 == 1 && r < 5 {
                    base.ink(4)
                } else {
                    gravel(base, x, y, s ^ 5, false)
                }
            }
            2 => base.ink(2 + (die(x, y, s) % 2)),
            1 => base.ink(1),
            0 => grass.ink(1 + die(x, y, s) % 2),
            _ => grass.ink(3 + i32::from(y == 0) + grain(x, y, s).clamp(-1, 1)),
        };
    }
    // Asymmetric blades sit over larger connected clumps. Pair the dark
    // crotch of a tuft with a lit edge so it reads even in a small pocket.
    let clump = die(x / 4, (y + x / 6) / 3, s) % 5;
    let cut = die(x, y, s ^ 3) % 41;
    let edge = die(x - 1, y + 1, s ^ 3) % 41;
    // Allow a broad, quiet plane under a moving animal. In the grove the
    // curls are small teams of sun-bleached straw; the grotto runs darker.
    let low = if matches!(k, Velvet | Frost) { 2 } else { 1 };
    let under = match clump {
        0 => -1,
        4 => 1,
        _ => 0,
    };
    let tip = match grain(x, y, s) {
        -2 => -1,
        2 => 1,
        _ => 0,
    };
    grass.ink(if cut <= 2 {
        low
    } else if edge <= 2 {
        5
    } else if k == Frost && die(x / 2, y, s ^ 326) % 29 == 1 {
        6
    } else {
        3 + under + tip
    })
}

// The shore is littered with big runs of these two stones. Four cuttings
// share the exact same broken border, not four unrelated noise fields. On
// the cliff the dip of a bedding line survives an invisible chunk edge.
pub(super) fn shelf(k: Kind, x: i32, y: i32, plate: usize) -> u32 {
    let rim = x == 0 || x == 15 || y == 0 || y == 15;
    let set = if rim { 0 } else { plate };
    let j = set as i32;
    let salt = k as u32 * 1009 + 3209 * set as u32;
    let u = x.rem_euclid(15);
    let v = y.rem_euclid(15);
    let dust = match die(u, v, salt) % 27 {
        0 => -1,
        1 => 1,
        _ => 0,
    };
    if k == Limestone {
        // Three irregular marine beds. A pale calcite thread, intermittent
        // brown casts and two flinty steps in a slab of cream, not gravel.
        let a = 3 + i32::from((3..=10).contains(&u)) - i32::from(set == 2 && (4..=8).contains(&u));
        let b = 9 + i32::from((5..=12).contains(&u)) - i32::from(set == 1 && (3..=9).contains(&u));
        let c = 13 - i32::from((3..=7).contains(&u));
        let body = match set {
            0 => [4, 3, 4, 4],
            1 => [4, 4, 3, 4],
            2 => [4, 3, 4, 3],
            _ => [4, 4, 4, 3],
        };
        let row = usize::from(v >= a) + usize::from(v >= b) + usize::from(v >= c);
        let edge = if v == a || v == b {
            u + 2 * j
        } else {
            u + 5 * j
        };
        let sign = (edge + v) % 13;
        let l = if v == a || v == b {
            match sign {
                0..=2 => 2,
                3..=6 => 3,
                _ => body[row],
            }
        } else if (v == a - 1 || v == b - 1 || v == c) && (u + v + j * 3) % 11 < 6 {
            5
        } else if (v == 6 || v == 12) && (u + 4 * j + v) % 13 < 2 {
            2
        } else {
            body[row]
        };
        return CHALK.ink(l + dust);
    }
    // A broad slate flake is lit on one edge and undercut on one side.
    // Avoid branching black cracks: those read as a repeated rune.
    let f = (v + 15 - u.min(15 - u) / 3) % 15;
    let line = (f + [0, 2, 6, 9][set]) % 15;
    let chip = 9 - j;
    let bevel = if line == 4 && (3..=chip).contains(&u) {
        -1
    } else if line == 3 && (3..=chip + 1).contains(&u) {
        1
    } else if line == 11 && (6 - j..=12).contains(&u) {
        -1
    } else if line == 10 && (7 - j..=12).contains(&u) {
        1
    } else {
        0
    };
    let plane = match (line, u) {
        (5..=7, 2..=10) | (12..=14, 7..=13) => -1,
        (8..=10, 4..=11) | (2..=3, 7..=13) => 1,
        _ => 0,
    };
    let inclusion = match die(u / 3, v / 3, salt + 2) % 8 {
        0 => 1,
        1 => -1,
        _ => 0,
    };
    SHALE.ink((3 + plane + bevel + dust + inclusion).clamp(1, 5))
}

fn column(top: bool, x: i32, y: i32, s: u32) -> u32 {
    // Basalt: lit splinter, broad near-plane and a shadowed return. Slabs
    // change course where they cooled, instead of a regular planked bark.
    let (u, v) = if top { (15 - y, x) } else { (x, y) };
    let u = (u
        + ((s >> 3) & 15) as i32
        + i32::from((3..=11).contains(&v))
        + i32::from((5..=8).contains(&v)))
        % 16;
    let split = if u <= 6 { 10 + u / 4 } else { 3 + (16 - u) / 4 };
    let mut l = match u {
        0 | 9 => {
            if v + 2 > split {
                1
            } else {
                2
            }
        }
        1..=4 => {
            if v > split {
                3
            } else {
                4
            }
        }
        5..=8 => {
            if v > split {
                2
            } else {
                3
            }
        }
        10..=13 => {
            if v > split {
                4
            } else {
                3
            }
        }
        _ => 2,
    };
    l += match (v - split, u) {
        (0, 1..=5) | (0, 11..=14) => -2,
        (-1, 3..=6) | (-1, 9..=13) => 1,
        (1..=4, 10) | (-4..=-1, 1) => 1,
        _ => 0,
    };
    l += match die(u, v, s) % 19 {
        1 => -1,
        4 => 1,
        _ => 0,
    };
    BASALT.ink(l)
}

// Several broken planes lie across each stone. A short cast shadow, one rim,
// a bedding line; joins are staggered so an outcrop doesn't look laid by hand.
fn strata(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let (d, band, drift, bevel, depth) = match k {
        Basalt => return column(top, x, y, s),
        Fossil => (FOSSIL, 4, 1, 2, 1),
        Cloud => (CLOUD, 4, -1, 1, 1),
        Bed => (BASALT, 4, 0, 2, 3),
        _ => (SHALE, 8, 1, 2, 0),
    };
    let u = (x + (s & 7) as i32) % 16;
    let v =
        (y + if drift < 0 {
            u / 4
        } else {
            (15 - u) / (6 - drift)
        } + ((s >> 5) & 7) as i32
            + die(u / 5, 0, s ^ 21) % 2)
            % 16;
    let row = v / band;
    let h = die(0, row, s ^ 19) % 16;
    let x1 = (u + h + i32::from(v % band > band / 2) + i32::from(v % band == 0)) % 16;
    let joint = if k == Bed { 4 } else { 8 };
    let line = x1 % joint;
    let spot = die(x1 / joint, row, s ^ 97);
    let mut l = match (line, v % band) {
        (0, b) if b < band - 2 && spot % 4 != 3 => 1,
        (1, b) if b < band - 2 && spot % 4 != 3 => 4,
        (l, 0) if l < joint - 2 => 3 - bevel,
        (l, 1) if l < joint - 1 => 4,
        _ => 3 + (spot % 3 - 1),
    };
    l += match die(u / 2, v / 2, s ^ 201) % 7 {
        1 => -1,
        2 => 1,
        _ => 0,
    };
    l += match die(u, v, s ^ 193) % 19 {
        0 | 3 => -1,
        1 | 2 => 1,
        _ => 0,
    };
    if k == Fossil {
        // An imprint rather than a tiled icon. Two incomplete curls of shell.
        let curl = match (u, v) {
            (4..=6, 5)
            | (3, 6..=8)
            | (4..=5, 9)
            | (6, 7..=8)
            | (5, 7)
            | (13, 2)
            | (12, 2)
            | (12, 1) => 1,
            (4..=6, 6) | (4, 7..=8) | (5, 8) | (13, 1) => 5,
            _ => l,
        };
        return d.ink(curl);
    }
    d.ink(l - depth + i32::from(matches!(k, Cloud | Fossil)))
}

fn seam(x: i32, y: i32, top: bool, _s: u32, alt: bool) -> u32 {
    let (x, y) = if top { (15 - y, x) } else { (x, y) };
    // A few thick veins show a warm native-metal core and a thin turquoise
    // tarnish. Deliberately non-emissive; the same light falls on the host.
    let lode = if alt {
        [(3, 4, 0), (7, 6, 1), (10, 9, 2), (4, 12, 2), (13, 3, 3)]
    } else {
        [(11, 4, 0), (8, 7, 1), (4, 10, 2), (3, 3, 3), (12, 12, 3)]
    };
    for (u, v, n) in lode {
        let dx = near(x - u);
        let dy = near(y - v);
        let a = match (dx, dy) {
            (-1, -1) | (0, -1) | (1, -1) if n < 3 => 0xffe6a4,
            (-1, 0) | (0, 0) => {
                if n == 3 {
                    0x90dfba
                } else {
                    0xffb762
                }
            }
            (1, 0) if n != 3 => 0xf38846,
            (0, 1) if n == 1 => 0xff9746,
            (1, 1) | (0, 1) if n < 3 => 0xc06238,
            (-1, 1) | (-2, 0) if n < 2 => 0x64cca6,
            (-2, 1) | (-1, 2) if n < 2 => 0x378a82,
            (0, -1) if n == 3 => 0xffc887,
            (0, 1) | (1, 0) if n == 3 => 0x4f9d89,
            (2, 1) | (0, 2) | (1, 2) if n < 3 => 0x513b41,
            (-1, 1) | (1, 1) if n == 3 => 0x25394b,
            _ => continue,
        };
        return a;
    }
    shelf(Slate, x, y, usize::from(alt))
}
fn gem(k: Kind, top: bool, x: i32, y: i32, s: u32, alt: bool) -> u32 {
    let (gem, rock) = match k {
        Amber => (GOLD, Basalt),
        Glint => (SKY, Fossil),
        _ => (
            Dye([
                0x762d74, 0x964ea3, 0xba7cd5, 0xe39cdb, 0xfbc4ec, 0xffdbdb, 0xfff8d7,
            ]),
            Cloud,
        ),
    };
    let (u, v) = if top { (y, 15 - x) } else { (x, y) };
    // Both large and thumbnail-sized, so the colour carries to the hotbar.
    let pockets = if alt {
        [(10, 10, 3), (4, 4, 2), (3, 11, 1), (12, 3, 1)]
    } else {
        [(5, 10, 3), (12, 4, 2), (12, 12, 2), (5, 3, 1)]
    };
    for (cx, cy, r) in pockets {
        let a = near(u - cx);
        let b = near(v - cy);
        let mut l = a.abs().max(b.abs()) + (a.abs().min(b.abs()) + 1) / 2;
        if r > 1 && (a == 2 && b > 0 || b < 0 && a < 0 && alt) {
            l += 1;
        }
        if l > r + 1 {
            continue;
        }
        let n = if l == r + 1 {
            if b >= 0 { 0 } else { 1 }
        } else if b == -r || (a == -1 && b == -1) {
            6
        } else if a + b < 0 && a < 1 {
            5
        } else if a > b {
            if l == r { 1 } else { 3 }
        } else if a < 0 || l == r {
            2
        } else {
            4
        };
        return gem.ink(n);
    }
    strata(rock, top, x, y, s)
}
fn wood(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let (bark, heart) = match k {
        Birch => (PALE, CLEAN),
        Stalk => (
            Dye([
                0x33303c, 0x59545d, 0x706878, 0x92909b, 0xbab5b6, 0xcac1b2, 0xede2c9,
            ]),
            CLOUD,
        ),
        _ => (BARK, PLANK),
    };
    let fleck = grain(x, y, s).clamp(-1, 1);
    if top {
        let a = near(x - 7);
        let b = near(y - 8);
        let r = a.abs().max(b.abs()) + (a.abs().min(b.abs()) + 1) / 3;
        let casing = x.min(y).min(15 - x).min(15 - y);
        if casing == 0 || casing == 1 && r >= 8 {
            return bark.ink(if k == Birch { 4 } else { 2 } + fleck);
        }
        let res = if k == Birch { 1 } else { 0 };
        let curl = (a.signum() + b.signum()).max(0) / 2;
        let l = if a == 0 && b == 0 || a > 2 && b == a / 2 - 1 {
            1
        } else if (r + curl) % 3 == 0 {
            2
        } else if b < 0 {
            5
        } else {
            4
        };
        return heart.ink(l + res - i32::from(fleck < 0 && r > 5));
    }
    if k == Birch {
        let t = (x + die(y / 2, 1, s) % 9) % 16;
        let l = match (t, y % 2) {
            (0..=2, 0) => 1,
            (3, 0) | (15, 0) => 2,
            (1..=4, 1) => 5,
            _ => 4 + grain(x / 3, y / 2, s).clamp(-1, 1),
        };
        return bark.ink(l + i32::from(die(x, y, s) % 11 == 1));
    }
    let a = near(x - (if k == Stalk { 12 } else { 6 }));
    let b = near(y - (if k == Stalk { 11 } else { 7 }));
    let knot = a.abs() * 2 + b.abs();
    if knot < 5 && k == Cedar {
        return bark.ink(match knot {
            0 | 1 => 0,
            3 => 1,
            _ if a < 0 => 4,
            _ => 2,
        });
    }
    let stride = (x
        + i32::from(b.abs() < 4) * a.signum()
        + i32::from(y / 4 == 1)
        + die(x / 5, y / 8, s) % 2)
        .rem_euclid(16);
    let l = match stride {
        0 | 6 | 11 | 14 => 1,
        1 | 7 | 12 => 4,
        2 | 3 | 9 => 3,
        _ => 2,
    };
    if k == Stalk && (y + x / 6) % 8 == 0 {
        return CAP.ink(1);
    }
    bark.ink(
        l + grain(x, y / 4, s ^ 112).clamp(-1, 1)
            + i32::from(k == Stalk)
            + i32::from(fleck > 0 && y % 3 == 0),
    )
}

fn canopy(k: Kind, top: bool, x: i32, y: i32, s: u32) -> Option<u32> {
    let (x, y) = if top { (15 - y, x) } else { (x, y) };
    let d = match k {
        Leaves => DOWNS,
        Needles => NEEDLE,
        Blossom => PINK,
        Starleaf => Dye([
            0x665267, 0xa5898b, 0xc79991, 0xdec39e, 0xeed4b1, 0xf5ebca, 0xffffe3,
        ]),
        Cap => CAP,
        _ => Dye([
            0x6e293d, 0x9d3542, 0xba4041, 0xd95643, 0xf97c4f, 0xffa570, 0xffd996,
        ]),
    };
    if k == Cap {
        let q = (x + die(0, y / 4, s) % 13) % 16;
        let l = match (q % 8, y % 4) {
            (1, 0) | (6, 2) => 6,
            (1, 1) | (0 | 2, 0) | (5 | 7, 2) => 4,
            (_, 3) => 1,
            _ => 2 + (die(q / 3, y / 2, s) % 3),
        };
        return Some(d.ink(l));
    }
    // A row of fans overlaps the preceding row. Negative spaces are small
    // pockets, not an all-over checkerboard. Never dither the alpha channel.
    for row in 0..=1 {
        let band = (y / 4 - row).rem_euclid(4);
        let y0 = band * 4;
        let x0 = (x + die(3, band, s) % 7) % 16;
        let which = x0 / 4;
        let h = die(which, band, s ^ 57);
        let u = x0 % 4;
        let v = near(y - y0 - h % 3);
        let within = match k {
            Needles => matches!((u, v), (0, 0..=1) | (1, 0..=3) | (2, -1..=2) | (3, 1..=4)),
            Coral => matches!((u, v), (1, 0..=3) | (2, 1..=2) | (3, -1..=2) | (0 | 2, 0)),
            _ => matches!((u, v), (0, 1..=2) | (1, 0..=3) | (2, 0..=4) | (3, 0..=2)),
        };
        if within {
            let shine = i32::from(h % 4 > 1) + i32::from(top && h % 3 != 0);
            let l = match (u, v) {
                (1..=2, 0) | (0, 1) => 4,
                (_, v) if v < 1 => 3,
                (2, 1) => 3,
                (1..=2, 2) => 2,
                (_, 3..) => 1,
                _ => 1 + (h % 3),
            };
            if k == Blossom && h % 3 == 1 {
                return Some(if u == 2 && v == 1 {
                    GOLD.ink(5)
                } else {
                    PINK.ink(l + 2)
                });
            }
            if k == Coral && v <= 0 {
                return Some(GOLD.ink(4));
            }
            return Some(d.ink(l + shine - i32::from(h % 5 == 1)));
        }
    }
    if die(x, y, s ^ 77) % 5 <= 1 {
        return Some(d.ink(1));
    }
    None
}

fn shrub(k: Kind, x: i32, y: i32) -> Option<u32> {
    if k == Rush || k == Fern {
        for &(tip, tall, root, c) in &[
            (15, 4, 11, 0),
            (0, 5, 4, 1),
            (4, 1, 7, 0),
            (10, 0, 9, 2),
            (13, 8, 6, 3),
            (3, 7, 5, 4),
            (9, 9, 6, 5),
            (1, 10, 5, 4),
        ] {
            if y < tall {
                continue;
            }
            let x0 = tip + ((root - tip) * (y - tall)) / (16 - tall);
            let step = y - tall;
            let col = match k {
                Rush => DOWNS,
                _ => FERN,
            };
            let t = x - x0;
            if k == Fern
                && ((step > 0 && step % 3 == 1 && (-2..=2).contains(&t))
                    || (step % 3 == 0 && step > 0 && t.abs() == 2))
            {
                return Some(col.ink(4 + c % 3 - i32::from(y > 10)));
            }
            if t == 0 || (t == 1 && step > 3) {
                return Some(col.ink(5 - (y / 4) + c % 3 - t * 2));
            }
        }
        return None;
    }
    if k == Glowcap {
        for &(u, v, r) in &[(5, 7, 3), (10, 3, 4), (12, 11, 2)] {
            let a = (x - u).abs();
            let b = y - v;
            if a <= r && b >= 0 && b <= r && (a - 1).max(0) + 1 - b < r {
                return Some(if b == 0 || b == r - 1 && a < r - 1 {
                    SKY.ink(5)
                } else if b == r {
                    CAP.ink(1)
                } else {
                    SKY.ink(3)
                });
            }
            if b > r && x == u + (8 - u) * (b - r) / (16 - v - r) {
                return Some(CAP.ink(5));
            }
        }
        return None;
    }
    let low = k == Seedling;
    let bush = k == Bush;
    let stem = 8 + (y / 4) % 2;
    if !low {
        for &(a, b, r) in &[(7, 3, 3), (12, 7, 2), (3, 8, 2), (6, 11, 1)] {
            let u = x - a;
            let v = y - b;
            let rim = u.abs() + v.abs();
            if bush {
                if rim <= r + 2 {
                    let berry = matches!((u, v), (-1, 0..=1) | (0, -1..=1) | (1, 0..=1));
                    if berry {
                        return Some(PINK.ink(if u < 0 { 4 } else { 1 }));
                    }
                    return Some(FERN.ink((3 - v + u / 2).clamp(1, 5)));
                }
            } else if rim <= r + 1 && u.abs() <= r && v.abs() <= r {
                if rim < r - 1 || rim == 0 {
                    return Some(GOLD.ink(5));
                }
                let d = match k {
                    Poppy => FRUIT,
                    Flax => Dye([
                        0x332c51, 0x53508d, 0x6265ac, 0x8185d6, 0xb0a9f3, 0xded6ff, 0xffffed,
                    ]),
                    _ => PINK,
                };
                return Some(d.ink(4 - v - i32::from(u > 0)));
            }
            if y > b && y < b + 5 && x == a + (8 - a) * (y - b) / 5 {
                return Some(FERN.ink(2));
            }
        }
    }
    let rise = if low { 3 } else { 0 };
    for &(a, b, dir) in &[(7, 11, 1), (8, 13, -1), (8, 8, -1), (9, 6, 1)] {
        let d = (x - a) * dir;
        let v = y - b - rise;
        if (0..5).contains(&d) && (0..=(if d == 4 { 0 } else { 1 })).contains(&(v + d / 2)) {
            return Some(FERN.ink(if v + d / 2 == 0 { 5 } else { 3 } - d / 4));
        }
    }
    if y >= (if low { 9 } else { 6 }) && (x == stem || x == 8) {
        return Some(FERN.ink(2));
    }
    None
}

const GLAZE: Dye = Dye([
    0x213435, 0x2d4b48, 0x345f59, 0x42816e, 0x569881, 0x7bb098, 0xaed0b7,
]);
const RED: Dye = Dye([
    0x572e33, 0x713733, 0x984532, 0xae5235, 0xc86a41, 0xe68851, 0xf5b06d,
]);
const NAVY: Dye = Dye([
    0x1d2639, 0x283453, 0x30446a, 0x385887, 0x477198, 0x6293b5, 0x80b1c6,
]);

fn timber(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let d = if k == Boards { PLANK } else { CLEAN };
    let (a, b) = if top { (15 - y, x) } else { (x, y) };
    let row = b / 4;
    let u = (a + [4, 10, 1, 7][row as usize]) % 16;
    let v = b % 4;
    let cut = match (u, v) {
        (_, 3) | (0, _) => 1,
        (1, 0) | (14, 0) => 5,
        (1 | 14, 1) => 2,
        (0..=4 | 11..=14, 0) => 4,
        (6..=8, 2) if row % 3 == 0 => 2,
        (5..=9, 1) if row % 3 == 0 => 4,
        _ => 3 + (die(u / 4, b, s) % 3 - 1),
    };
    d.ink(cut + i32::from(v != 3 && row == 2) + i32::from(k == Ivory && v != 3 && u > 0))
}
fn bond(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let (u, v) = if top { (15 - y, x) } else { (x, y) };
    if matches!(k, Tile | Green) {
        let d = if k == Tile { RED } else { GLAZE };
        let u = u % 8;
        let v = v % 8;
        // Formed sheet with a doubled, crimped flange rather than tiled paint.
        let l = match (u, v) {
            (7, _) | (_, 7) => 0,
            (0, _) | (_, 0) => 5,
            (1, 1) | (5, 5) => 6,
            (2, 1) | (6, 5) => 1,
            (_, 6) | (6, _) => 2,
            _ if k == Green && die(x / 2, y / 2, s) % 7 == 0 => 5,
            _ => 3 + i32::from(u + v < 6) - i32::from(die(x, y, s) % 5 == 0),
        };
        return d.ink(l);
    }
    let h = if k == Masonry { 8 } else { 4 };
    let a = (u + (v / h % 2) * 4) % 16;
    let b = v % h;
    let d = if k == Brick { RED } else { CHALK };
    let q = die(a / 8, v / h, s);
    let z = match (a % 8, b) {
        (7, _) | (_, 0) => 1,
        (0, 1..=2) | (_, 1) => 4,
        (6, 3) if q % 3 == 1 => 1,
        (_, _) => 3 + (q % 3 - 1),
    };
    d.ink(
        z + match die(x, y, s) % 11 {
            0 => 1,
            1 => -1,
            _ => 0,
        },
    )
}
fn woven(k: Kind, x: i32, y: i32, s: u32) -> u32 {
    let d = match k {
        Indigo => NAVY,
        Saffron => GOLD,
        _ => PALE,
    };
    let twist = (x + y + 2 * (y / 4)) % 4;
    let weft = match twist {
        0 => 1,
        1 => -1,
        _ => 0,
    };
    let z = match k {
        Sail => 5,
        _ => 3,
    };
    d.ink(z + weft + i32::from(die(x / 2, y / 2, s) % 4 == 0) - i32::from(x == 0 || y == 0))
}
fn lens(k: Kind, top: bool, x: i32, y: i32) -> u32 {
    let d = match k {
        MilkGlass | Lamp => GOLD,
        _ => SKY,
    };
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let a = 7 - u;
    let b = 7 - v;
    let rim = u.min(v);
    let m = a + b;
    let (x, y) = if top { (15 - y, x) } else { (x, y) };
    let hp = if x + y < 16 { 1 } else { 0 };
    let core = if k == Lamp { 7 } else { 6 };
    match k {
        Lamp | Beacon => {
            if rim == 0 || u + v == 2 && top {
                return BARK.ink(0);
            }
            if rim == 1 {
                return if u + v == 3 {
                    GOLD.ink(5)
                } else {
                    BARK.ink(1 + hp)
                };
            }
            if top {
                if a < 1 || b < 1 || m > 7 {
                    return BARK.ink(2 + hp);
                }
                return d.ink(if m == 7 { 4 } else { 6 });
            }
            if u == 4 || u + v <= 5 || v == 3 && u < 5 {
                return BARK.ink(1 + hp);
            }
            if k == Beacon {
                if m == 5 || m < 2 {
                    return GOLD.ink(6);
                }
                if m > 5 {
                    return GOLD.ink(2 + hp);
                }
                return SKY.ink(2 + hp);
            }
            d.ink(core - m / 2 + i32::from(x == 5 || x == 6))
        }
        Bellglass => {
            if rim == 0 || u + v <= 2 {
                return if u + v == 1 {
                    GOLD.ink(5)
                } else {
                    BRONZE.ink(1 + hp)
                };
            }
            let f = (x + y) % 11;
            d.ink(match f {
                0 => 5,
                1 | 3 => 4,
                _ => 2 + hp,
            })
        }
        _ => {
            if rim == 0 {
                return d.ink(1);
            }
            if rim == 1 {
                return d.ink(2 + hp * 2);
            }
            let r = if k == MilkGlass { a.max(b) } else { m };
            let glint = if k == MilkGlass { x + 2 * y } else { y + x };
            d.ink(match r {
                0 | 1 => 6,
                4 => 2,
                5 => 5,
                _ if glint % 9 == 2 => 5,
                _ => 3 + hp,
            })
        }
    }
}
const BRONZE: Dye = Dye([
    0x2d2430, 0x53312c, 0x754032, 0x9b5938, 0xbd7c42, 0xe1a85d, 0xffdb94,
]);
fn counter(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let a = 7 - u;
    let b = 7 - v;
    let rim = u.min(v);
    let hp = if x + y < 16 { 1 } else { 0 };
    let spike = if u == 1 && v == 1 {
        GOLD.ink(5)
    } else {
        BARK.ink(1 + hp)
    };
    if rim == 0 {
        return BARK.ink(0);
    }
    if k == Hearth {
        if top {
            let r = a.max(b) + i32::from(a + b > 7);
            return match r {
                0..=2 => BASALT.ink(0),
                3 => RED.ink(1),
                5 => RED.ink(2 + hp),
                _ => BASALT.ink(2 + hp),
            };
        }
        if a < 5 && (8..=12).contains(&y) {
            if y == 8 || y == 12 || a == 4 {
                return BASALT.ink(0);
            }
            let tip = die(x, 1, s) % 3;
            return if y < 9 + tip {
                RED.ink(1)
            } else {
                GOLD.ink(4 + tip)
            };
        }
        if (3..=4).contains(&y) && a < 4 {
            return BASALT.ink(if y == 4 { 2 } else { 0 });
        }
        if a == 4 && y == 2 {
            return RED.ink(4);
        }
        if a == 5 && (8..=12).contains(&y) || a < 6 && (y == 7 || y == 13) {
            return RED.ink(2 + hp);
        }
        return BASALT.ink(2 + hp + i32::from((x + y / 4 * 3) % 6 == 0) - i32::from(y % 4 == 0));
    }
    if k == Store {
        if u == 1 || top && v == 1 {
            return spike;
        }
        if top {
            if u == 2 {
                return BRONZE.ink(2 + hp);
            }
            return timber(Boards, true, x, y, s);
        }
        if a < 2 && (4..=8).contains(&y) {
            return if a == 0 && y >= 6 {
                BRONZE.ink(1)
            } else if y == 4 {
                GOLD.ink(6)
            } else {
                BRONZE.ink(4 + hp)
            };
        }
        if y == 5 || y == 6 || v == 1 {
            return BARK.ink(if y == 5 { 0 } else { 2 });
        }
        if u == 2 {
            return BRONZE.ink(if v == 3 { 6 } else { 3 });
        }
        return PLANK.ink(3 + grain(x / 5, y, s).clamp(-1, 1));
    }
    if rim == 1 {
        return spike;
    }
    if top {
        if u == 3 || v == 3 {
            return PLANK.ink(5);
        }
        if a + b <= 3 {
            return GOLD.ink(if a < 1 || b < 1 { 6 } else { 3 });
        }
        return timber(Ivory, true, x, y, s);
    }
    if u == 2 || v == 2 {
        return BRONZE.ink(3 + hp);
    }
    let rope = (x + y / 3) % 3;
    if rope == 0 {
        return BARK.ink(2);
    }
    if y % 4 == 1 {
        return GOLD.ink(5);
    }
    if (y / 3 + x / 3) % 2 == 0 {
        RED.ink(4)
    } else {
        CLEAN.ink(4)
    }
}

// The harbour has a finer vocabulary. Keep the signs on the machine fronts
// operable at 1×, but give each *substrate* its own larger-scale behaviour.
// In particular an engraver's line may be one texel; a plank never is.
fn finish(k: Kind, top: bool, x: i32, y: i32, s: u32, p: [u8; 4]) -> [u8; 4] {
    let [r, g, b, a] = p;
    let u = x / 2;
    let v = y / 2;
    let high = x + y < 31;
    let j = die(u, v, s) % 19;
    let grain2 = grain(u, v, s ^ 241);
    let mineral = || (grain(u / 3, v / 3, s) + grain2) / 2;
    let shine = || i32::from((u + 2 * v + 3) % 13 <= 1) * 2 - i32::from((u + 2 * v) % 13 == 2);
    let (ramp, stripe, amount) = match k {
        SaltAshlar | HarborStone | RoseBond | BlackBrick => {
            let d = match k {
                SaltAshlar => CHALK,
                HarborStone => SHALE,
                RoseBond => CLAY,
                _ => BASALT,
            };
            let chip = match j {
                0 => -2,
                1 => 1,
                _ => 0,
            };
            (d, chip + mineral(), 7)
        }
        ShellRender | DuneRender => (
            if k == ShellRender { PALE } else { DUNE },
            mineral()
                + match j {
                    0 => -2,
                    1 => 1,
                    _ => 0,
                },
            10,
        ),
        Juniper | Decking | Herringbone | TimberFrame | Bookcase | Bench | Bunk | Marquetry => {
            let (i, t) = if top { (v, u) } else { (u, v) };
            let fleck = if k == Herringbone {
                (i, (t + i) % 4)
            } else {
                (i / 4, t)
            };
            let d = if r < g {
                GLAZE
            } else if b > g {
                NAVY
            } else if r < 118 {
                BARK
            } else if k == Bunk && g < 105 {
                RED
            } else if k == Decking {
                CLEAN
            } else {
                PLANK
            };
            (d, grain(fleck.0, fleck.1, s), 6)
        }
        RushThatch | RushMat | RopeBale => {
            let tufts = (v + (die(u, 1, s) % 3)) % 5;
            (
                PATH,
                grain(u, v / 6, s) + i32::from(tufts == 0) - i32::from(tufts == 4),
                7,
            )
        }
        FiredScale | LagoonScale | SlateScale => {
            let d = match k {
                FiredScale => RED,
                LagoonScale => GLAZE,
                _ => NAVY,
            };
            (d, shine() + i32::from(j <= 1), 8)
        }
        BrassPlate | RivetedIron => (
            if k == BrassPlate { BRONZE } else { SHALE },
            shine() + i32::from((u == 1 || u == 14) && (v == 1 || v == 14)),
            9,
        ),
        Celadon | CobaltRose | CompassInlay => (
            if b > r {
                NAVY
            } else if r > g.saturating_add(32) {
                GOLD
            } else {
                PALE
            },
            mineral() + i32::from(j <= 1),
            5,
        ),
        Madder | JadeLoom | Ikat => {
            let d = if r > g { RED } else { GLAZE };
            let warp = if (u + v) % 2 == 1 { 1 } else { -1 };
            (d, warp + grain(u, v / 5, s) / 2, 5)
        }
        PearlShade | BlueShade => (
            if r > b { GOLD } else { SKY },
            shine() + i32::from((u - 7).abs() + (v - 7).abs() < 4),
            5,
        ),
        _ => {
            // A change in casing metal identifies mechanisms from afar.
            let d = match k.article() {
                Tap | Pipe | Coil => BRONZE,
                Tread | Rotor | Chute => BARK,
                _ => GLAZE,
            };
            let edge = u.min(15 - u).min(v).min(15 - v);
            if edge == 0 && !(k == Coil && ((7..=8).contains(&u) || (7..=8).contains(&v))) {
                let sun = i32::from(high);
                return shade(
                    d.ink(if (x.min(31 - x) == 0) || (y.min(31 - y) == 0) {
                        sun
                    } else {
                        2 + 2 * sun
                    }),
                    1.,
                );
            }
            if u.min(15 - u) == 1 && v.min(15 - v) == 1 {
                return shade(BRONZE.ink(if x % 2 == y % 2 { 6 } else { 2 }), 1.);
            }
            if edge == 1 && k != Coil {
                return shade(d.ink(if y == 2 || x == 2 { 1 } else { 0 }), 1.);
            }
            let d = if b > r {
                SKY
            } else if r > g.saturating_add(20) {
                BRONZE
            } else {
                d
            };
            (
                d,
                if k.article() == Lens {
                    shine()
                } else {
                    mineral()
                },
                5,
            )
        }
    };
    let value = (27 * i32::from(r) + 66 * i32::from(g) + 7 * i32::from(b)) / 100;
    let picked = rgb(ramp.ink((value * 6 + 117) / 255 + stripe.signum()));
    let submark = match die(x, y, s ^ 79) % 23 {
        0 => -2,
        1 => 2,
        _ => 0,
    };
    let colour = |i: usize| {
        let v = (i32::from(p[i]) * (32 - amount) + i32::from(picked[i]) * amount) / 32;
        (v + (stripe * 4 + submark).clamp(-12, 12)).clamp(0, 255) as u8
    };
    [colour(0), colour(1), colour(2), a]
}

pub(super) fn carve(k: Kind, top: bool, x: i32, y: i32, alternate: bool) -> [u8; 4] {
    if k == Air {
        return [255; 4];
    }
    let s = k as u32 * 1009 + if alternate { 29353 } else { 173 };
    if k.worked() || k.device() || matches!(k, Bench | Bunk) {
        let p = if k.worked() {
            workshop::cut(k, top, x, y)
        } else if k.device() {
            instrument(k, top, x, y)
        } else {
            joinery(k, top, x, y)
        };
        return finish(k, top, x, y, s, p);
    }
    let u = x / 2;
    let v = y / 2;
    let ink = match k {
        Sward | Turf | Velvet | Frost => meadow(k, top, u, v, s),
        Sand | Loam | Path | Ochre | Shingle => soil(k, top, u, v, s),
        Limestone | Slate => shelf(k, u, v, usize::from(alternate)),
        Basalt | Cloud | Fossil | Bed => strata(k, top, u, v, s),
        Vein => seam(u, v, top, s, alternate),
        Amber | Glint | Pearl => gem(k, top, u, v, s, alternate),
        Cedar | Birch | Stalk => wood(k, top, u, v, s),
        Boards | Ivory => timber(k, top, u, v, s),
        Green | Tile | Masonry | Brick => bond(k, top, u, v, s),
        Indigo | Saffron | Sail => woven(k, u, v, s),
        Beacon | Lamp | SeaGlass | Bellglass | MilkGlass => lens(k, top, u, v),
        Loom | Hearth | Store => counter(k, top, u, v, s),
        Tide => {
            let glint = (v + (u + 1) / 4 + u / 5) % 8;
            SKY.ink(match glint {
                0 => 4,
                1 => 2,
                _ if die(u, v, s) % 17 == 1 => 4,
                _ => 3,
            })
        }
        _ if k.canopy() => match canopy(k, top, u, v, s) {
            Some(col) => col,
            None => return [0; 4],
        },
        _ if k.sprig() => match shrub(k, u, v) {
            Some(col) => col,
            None => return [0; 4],
        },
        _ => k.color(),
    };
    shade(ink, 1.)
}
