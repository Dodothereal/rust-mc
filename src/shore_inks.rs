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
    0x483431, 0x603f34, 0x724936, 0x855b40, 0x9d7051, 0xb1825d, 0xc7996f,
]);
const CLAY: Dye = Dye([
    0x764239, 0x894935, 0xa15638, 0xb46241, 0xc4744e, 0xd78b5c, 0xe3a06a,
]);
const DUNE: Dye = Dye([
    0x9b6840, 0xb68b57, 0xc8a674, 0xd7bb8d, 0xe3c796, 0xf0ddae, 0xf6e5bb,
]);
const PATH: Dye = Dye([
    0x775538, 0x93653c, 0xac7744, 0xc49250, 0xd19e5c, 0xdfb472, 0xf0cd88,
]);
const GRIT: Dye = Dye([
    0x544e52, 0x726867, 0x8c8179, 0xa69a8b, 0xb4aa97, 0xc4bba3, 0xe1d1b3,
]);
const DOWNS: Dye = Dye([
    0x2b4a36, 0x3d633b, 0x577f40, 0x718f48, 0x82a052, 0x97b665, 0xb9c977,
]);
const FERN: Dye = Dye([
    0x153f32, 0x285b39, 0x3e7242, 0x50894b, 0x669650, 0x84af59, 0xa1c96b,
]);
const KELP: Dye = Dye([
    0x1d515e, 0x286875, 0x307e80, 0x3e948d, 0x4ea595, 0x63b79f, 0x90d6b3,
]);
const ORCHARD: Dye = Dye([
    0x9d5a40, 0xbc784f, 0xce9656, 0xd5a45c, 0xe4b560, 0xf6c776, 0xffe399,
]);
const CHALK: Dye = Dye([
    0x745d4f, 0x967761, 0xa78971, 0xb49b81, 0xc7b193, 0xe5cda9, 0xf2e1c0,
]);
const SHALE: Dye = Dye([
    0x303242, 0x3f4959, 0x555e6f, 0x626e7f, 0x76858e, 0x94a3a6, 0xaebcb7,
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
    0x34242b, 0x4a302c, 0x633c2d, 0x794c33, 0x915e41, 0xb17d4b, 0xcb975b,
]);
const PALE: Dye = Dye([
    0x493137, 0x6c5244, 0xa48d75, 0xbca990, 0xd5c6a9, 0xe5d8bb, 0xf5eacb,
]);
const PLANK: Dye = Dye([
    0x472931, 0x693d31, 0x8a5435, 0xa5683c, 0xbd814b, 0xd39659, 0xeaba77,
]);
const CLEAN: Dye = Dye([
    0x76513f, 0x92633e, 0xb07f53, 0xd4a26b, 0xe7bd85, 0xf4d098, 0xfbe2b8,
]);
const NEEDLE: Dye = Dye([
    0x112f32, 0x1d433b, 0x2c5b40, 0x3b7241, 0x578a4a, 0x759e58, 0x99b85b,
]);
const PINK: Dye = Dye([
    0x63364b, 0x884356, 0xb76672, 0xd3888c, 0xe8a99d, 0xeebca8, 0xfddab8,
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
    0x763c28, 0x994824, 0xbf662c, 0xdc832f, 0xf8ae48, 0xfbc96a, 0xfbe2a0,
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
    let u = (x + die(3, 2, s) % 16) % 16;
    let v = (y + die(2, 7, s) % 16) % 16;
    let chip = die(u, v, s ^ 17) % 83;
    let shoulder = die(u, v + 1, s ^ 17) % 83;
    let shade = match die((u + v / 4) % 16 / 3, v / 3, s ^ 151) % 7 {
        0 | 1 => -1,
        5 | 6 => 1,
        _ => 0,
    };
    if chip == 0 && !rich {
        return GRIT.ink(2);
    }
    if shoulder == 0 && !rich {
        return GRIT.ink(4);
    }
    if chip < 4 {
        return d.ink(1);
    }
    if shoulder < 4 {
        return d.ink(5);
    }
    let grain = if die(u, v, s) % 3 == 0 {
        grain(x, y, s).signum()
    } else {
        0
    };
    d.ink(3 + shade + grain)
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
    // The lee side is compacted, a shell seam has a short scalloped return.
    // The broad half-tones keep sunlit beaches and gravel mechanically distinct.
    let u = (x + die(1, 2, s) % 16) % 16;
    let v = (y + die(3, 5, s) % 16) % 16;
    let ridge = (v + [0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 3, 2, 2, 1, 0][u as usize]) % 16;
    let ink = match (u, ridge) {
        (2..=8, 3) | (9..=14, 11) => 2,
        (2..=7, 2) | (10..=14, 10) => 4,
        (1 | 3, 9) | (2, 10) | (11, 6) => 1,
        (2, 9) | (2, 8) | (3, 8) | (10, 6) | (11, 7) => 5,
        (_, 5..=7) if u < 6 => 4,
        (_, 12..=14) if u < 4 => 2,
        _ => 3,
    };
    DUNE.ink(
        ink + if die(u, v, s ^ 532) % 15 < 2 {
            grain(u, v, s).signum()
        } else {
            0
        },
    )
}
// The root felt is one continuous irregular bank, with taller tufts
// grouped over the coarse leaves rather than scattered as white noise.
fn meadow(k: Kind, top: bool, x: i32, y: i32, s: u32) -> u32 {
    let (grass, base) = match k {
        Sward => (DOWNS, EARTH),
        Turf => (FERN, EARTH),
        Velvet => (KELP, FOSSIL),
        _ => (ORCHARD, CLOUD),
    };
    let bank = die(0, 0, s) % 16;
    if !top {
        let u = (x + bank) % 16;
        let hem = [3, 3, 4, 4, 6, 5, 4, 3, 4, 4, 3, 2, 2, 3, 4, 3][u as usize];
        let stratum = y - hem;
        let tuft = if (u + 1) % 5 == 0 || u == 5 { -1 } else { 0 };
        return match stratum {
            4.. => gravel(base, x, y, s ^ 5, false),
            2 | 3 if u == 4 || u == 8 || u == 14 => base.ink(4),
            2 | 3 => base.ink(2 + die(x / 3, y, s) % 2),
            1 => base.ink(1),
            0 => grass.ink(1 + die(x, 0, s) % 2),
            _ => grass.ink(3 + i32::from(y == 0) + tuft + i32::from(die(x / 2, 1, s) % 4 == 2)),
        };
    }
    let u = (x + bank) % 16;
    let v = (y + die(7, 3, s) % 16) % 16;
    let mut flat = match die((u + v / 5) % 16 / 4, v / 4, s ^ 33) % 7 {
        0 => 2,
        5 | 6 => 4,
        _ => 3,
    };
    // Two hooked cuts and a dark underside. Stagger the longer clusters.
    let wind = if die(0, 0, s ^ 346) % 3 == 0 { -1 } else { 1 };
    for (cx, cy, width) in [
        (0, 1, 1),
        (4, 5, 2),
        (11, 3, 2),
        (7, 0, 1),
        (13, 9, 3),
        (7, 12, 2),
        (1, 11, 1),
        (3, 15, 1),
    ] {
        let a = near(u - cx) * wind;
        let b = near(v - cy);
        if b.abs() > 1 || a.abs() > width {
            continue;
        }
        match (a, b) {
            (0, 0) => return grass.ink(2),
            (1, -1) if width > 1 => {
                return grass.ink(if matches!(k, Sward | Frost) { 6 } else { 5 });
            }
            (1, 0) | (0, -1) | (-2, -1) => return grass.ink(4),
            (-1, 0) if width > 1 => return grass.ink(1),
            (2, -1) | (0, 1) if width > 1 => flat = 3,
            _ => (),
        }
    }
    if die(u, v, s ^ 44) % 17 == 0 {
        flat += grain(u, v, s).signum();
    }
    grass.ink(flat)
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
    // A fan of partly eroded strata, not repeated fork marks. Every
    // cutting has the same rim so changing the interior never draws a line.
    let dip = (v + 15 - ((u.min(15 - u) + 1) / 3)) % 15;
    let a = (dip + [0, 5, 6, 12][set]) % 15;
    let q = ((u + j * 4 + i32::from(a > 6)) % 15, a);
    let tone = match q {
        (2..=10, 2) | (0..=7, 9) => 2,
        (2..=8, 1) | (1..=4, 8) => 4,
        (8..=11, 10) | (8..=10, 11) | (9, 12) => 1,
        (6..=8, 9) | (9..=10, 8) | (3..=4, 6) => 5,
        (4..=11, 3..=4) | (4..=7, 5) | (2..=4, 12..=14) => 2,
        (0..=5, 7) | (7..=13, 13..=14) | (12..=14, 5..=6) => 4,
        _ => 3,
    };
    SHALE.ink((tone + dust).clamp(1, 5))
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
    // Elongated mineral pipes follow tilted host strata. Each has a
    // short bright cleavage, a thick cloudy heart and a narrow buried foot.
    let (u, v) = if top { (y, 15 - x) } else { (x, y) };
    let u = if alt { (20 - u) % 16 } else { u };
    let v = (v + if alt { 7 } else { 0 }) % 16;
    for (cx, cy, w) in [
        (2, 11, 1),
        (6, 10, 3),
        (10, 6, 2),
        (13, 5, 1),
        (5, 3, 1),
        (13, 13, 2),
    ] {
        let a = near(u - cx);
        let b = near(v - cy);
        let along = a - b.signum();
        let d = a.abs() + (a + b * 2).abs();
        if d > 2 * w + 1 || b.abs() > w || along == w + 2 {
            continue;
        }
        let l = if d >= 2 * w {
            if b < 0 && a <= 0 { 1 } else { 0 }
        } else if b < 0 && a < 1 {
            6
        } else if b == 0 && a < 1 {
            5
        } else if b >= 1 && a >= 0 {
            1
        } else if a + b <= 1 {
            4
        } else {
            2
        };
        return gem.ink(l);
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
    if top {
        // Sawn ends retain a dark cambium and two off-centre rings.
        // Pull the centre toward the split rather than mirroring a target.
        let skin = x.min(y).min(15 - x).min(15 - y);
        let a = x - if k == Stalk { 9 } else { 7 };
        let b = y - if k == Birch { 6 } else { 8 };
        let r = a.abs().max(b.abs()) + (a.abs().min(b.abs()) + 2) / 4;
        if skin == 0 || skin == 1 && r >= 8 {
            let rib = if k == Birch { 4 } else { 2 };
            return bark.ink(rib + grain(x / 2, y / 2, s).signum() - i32::from(y == 15));
        }
        let notch = a > 0 && b == 1 - a / 3 && a <= 6;
        let ring = (r + i32::from(a < 0 && b < 0) + i32::from(b > 3 && a > 2)) % 6;
        let hue = if notch || r < 1 {
            1
        } else if r == 1 || ring == 0 {
            2
        } else if ring == 3 {
            3
        } else if ring == 2 {
            5
        } else {
            4
        };
        return heart
            .ink(hue + i32::from(k == Birch) - i32::from(die(x, y, s ^ 41) % 11 == 1 && r >= 5));
    }
    let off = die(1, 1, s) % 16;
    let u = (x + off) % 16;
    let v = (y + die(1, 2, s) % 16) % 16;
    if k == Birch {
        // Dark lenticels lie nearly level; an ochre shoulder curls out of
        // their cuts. Leave room for pearl paper rather than pinstripes.
        for (cx, cy, w) in [
            (2, 0, 1),
            (10, 3, 2),
            (4, 7, 3),
            (13, 9, 1),
            (8, 13, 2),
            (0, 12, 1),
        ] {
            let a = near(u - cx);
            let b = near(v - cy);
            if a.abs() <= w {
                if b == 0 {
                    return bark.ink(if a.abs() == w { 2 } else { 1 });
                }
                if b == 1 && a >= 0 {
                    return bark.ink(6);
                }
                if b == -1 && a.abs() < w {
                    return bark.ink(3);
                }
            }
        }
        let flow = (v + u / 5) % 16;
        return bark.ink(match (u, flow) {
            (0..=4, 3..=4) | (7..=13, 13..=14) => 3,
            (3..=9, 8..=10) | (13..=15, 0..=2) => 5,
            _ => 4 + i32::from(die(u / 3, v, s) % 8 == 0),
        });
    }
    let a = near(u - 6);
    let b = near(v - 7);
    let knot = a.abs() * 2 + b.abs();
    if k == Cedar && knot <= 5 {
        return bark.ink(match (knot, a) {
            (0 | 1, _) => 0,
            (2..=3, -2..=0) => 4,
            (4..=5, 1..=3) => 1,
            (_, 1..=2) => 2,
            _ => 3,
        });
    }
    let side = if b.abs() < 6 && a.abs() < 5 {
        a.signum()
    } else {
        0
    };
    let band = (u - side + i32::from(v < 4 && (1..10).contains(&u))).rem_euclid(16);
    let rib = [1, 3, 4, 3, 2, 1, 3, 4, 4, 2, 1, 4, 3, 3, 2, 2][band as usize];
    let splinter = match (band, v) {
        (1 | 7, 2..=4) | (11, 7..=11) | (3, 1..=3) => 1,
        (4 | 14, 6..=12) | (12, 3..=5) => -1,
        _ if die(u, v, s ^ 19) % 14 == 3 => grain(u, v, s).signum(),
        _ => 0,
    };
    if k == Stalk && (v + u / 6) % 8 == 0 {
        return CAP.ink(1);
    }
    bark.ink(rib + splinter + i32::from(k == Stalk))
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
    match k {
        Lamp | Beacon => {
            let frame = Dye([
                0x302937, 0x44333b, 0x614337, 0x855937, 0xa07143, 0xcda05a, 0xeac077,
            ]);
            if rim == 0 {
                return frame.ink(if y == 0 { 3 } else { 0 });
            }
            if rim == 1 {
                return frame.ink(if u + v == 3 { 6 } else { 2 + hp });
            }
            if top {
                if !(3..=7).contains(&m) {
                    return frame.ink(1 + hp);
                }
                if m == 3 || m == 7 {
                    return frame.ink(4 + hp);
                }
                if a < 1 || b < 1 {
                    return frame.ink(3 + hp);
                }
                return d.ink(5 + i32::from(x < 7 && y < 7));
            }
            if (v == 2 && u <= 4) || (u == 2 && v <= 4) {
                return frame.ink(if u == v { 5 } else { 1 });
            }
            if m == 8 || m == 9 && u > 2 && v > 2 {
                return frame.ink(2 + hp);
            }
            if v == 2 && u >= 5 {
                return frame.ink(3 + hp);
            }
            let cut = match (a, b) {
                (0..=1, 0..=2) => 6,
                (_, 4..=6) | (4..=6, _) => 2,
                (0..=2, 3) | (3, 0..=2) => 4,
                _ => 5,
            };
            d.ink(cut + i32::from(y < 7 && x < 6))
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
