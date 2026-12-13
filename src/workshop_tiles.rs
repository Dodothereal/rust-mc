//! Side and cap cuts for the outer port building vocabulary. Pixel geometry
//! wraps at 32; for example, the last scallop in each course is covered by
//! the first course of the next voxel. No imported art or per-frame noise.
use super::*;

const BROWN: u32 = 0x4c302b;
const INK: u32 = 0x263344;
const GOLD: u32 = 0xe7ae55;
const MILK: u32 = 0xffe6bc;
const CREAM: u32 = 0xeed4a1;
const TACK: u32 = 0x291e29;
const MARINE: u32 = 0x285673;

#[inline]
fn centred(i: i32, period: i32) -> i32 {
    (i + period / 2).rem_euclid(period) - period / 2
}

fn course(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    // Split limestone, long harbour bond, flat ceramic brick or clinker.
    let (width, height, mortar, rough) = match k {
        SaltAshlar => (32, 16, 0x8e8477, 0.06),
        HarborStone => (16, 16, 0x41414a, 0.16),
        RoseBond => (16, 8, 0x866052, 0.08),
        _ => (16, 8, 0x28252e, 0.12),
    };
    let (x, y) = if top { (y, 31 - x) } else { (x, y) };
    let row = y / height;
    let u = (x + (row % 2) * (width / 2)).rem_euclid(32);
    let col = u / width;
    let (a, b) = (u % width, y % height);
    let p = a.min(width - 1 - a);
    let q = b.min(height - 1 - b);
    let seed = k as u32 * 0x732d;
    if a == 0 || b == 0 || (p + q <= 2 && bits(x, y, seed).is_multiple_of(3)) {
        return (mortar, 1.);
    }
    let chisel = unit(a / 3, b / 2, seed) - 0.5;
    let crack = (a + row * 11 + b / 3 + col * 3 + (b / 5) % 2) % width;
    let light = if a == 1 || b == 1 {
        1.113
    } else if a == width - 1 || b == height - 1 {
        0.83
    } else if k == HarborStone && crack == 2 && b < 9 {
        0.74
    } else if k == SaltAshlar && (a + b / 2) % 7 == 0 && b < 6 {
        1.04
    } else {
        1.
    };
    let color = match k {
        BlackBrick if unit(col, row, seed) < 0.29 => 0x624949,
        RoseBond if unit(col, row, seed) < 0.34 => 0xdd9c76,
        HarborStone if unit(col, row, seed) < 0.33 => 0x858995,
        _ => k.color(),
    };
    (
        color,
        light + chisel * rough + (unit(col, row, seed) - 0.5) * 0.14,
    )
}

fn timber(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    let edge = x.min(31 - x).min(y).min(31 - y);
    let seed = k as u32 * 911;
    if k == TimberFrame {
        let diag = (x - y).abs().min((31 - y - x).abs());
        if (x == 2 || x == 29) && (y == 2 || y == 29) {
            return (GOLD, 1.);
        }
        if edge == 0 || edge == 4 || (diag == 4 && !top) {
            return (TACK, 1.);
        }
        if edge > 4 && (top || diag > 4) {
            if top {
                let t = (x - 15).abs().max((y - 15).abs());
                return (0xa16845, if t % 3 == 2 { 0.8 } else { 1. });
            }
            return (0xf9d29b, if edge == 5 || diag == 5 { 0.79 } else { 1. });
        }
        return (0x674137, if edge == 1 || diag == 3 { 1.26 } else { 0.93 });
    }
    // Closed chevrons meet on half-board courses. Give every actual piece
    // of wood a different grain phase, interrupted by doubled cut nails.
    let (u, v) = if k == Herringbone {
        let (x, y) = if top { (y, 31 - x) } else { (x, y) };
        let run = x % 16;
        (x, (y + run.min(15 - run)).rem_euclid(32))
    } else if top {
        (y, x)
    } else {
        (x, y)
    };
    let width = if k == Herringbone { 4 } else { 8 };
    let board = v / width;
    let knot = 6 + (bits(board, 4, seed) % 20) as i32;
    let dx = (u - knot).abs();
    let dy = (v % width - width / 2).abs();
    let seam = if k == Herringbone {
        u % 8 == 0 && v % 4 != 0
    } else {
        (u + 16 * (board % 2)) % 32 == 0
    };
    let wood = match k {
        Juniper => 0x503635,
        Decking => 0xd8b98d,
        _ if ((u / 8 + board) & 1) != 0 => 0xb9804c,
        _ => 0x985732,
    };
    let l = if seam || v % width == 0 {
        0.55
    } else if width == 8 && (u + 16 * (board % 2)) % 32 == 2 && matches!(v % 8, 2 | 6) {
        return (0x664238, 1.);
    } else if v % width == 1 {
        1.13
    } else if dx + 2 * dy < 3 && k != Herringbone {
        0.67
    } else {
        let line = (dx < 6 && dy > 0) as i32;
        1. + (unit(u / 9, v + line, seed) - 0.5) * 0.18
    };
    (wood, l + (unit(board, 7, seed) - 0.5) * 0.15)
}

fn fibre(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    match k {
        RushThatch => {
            let strand = bits(x, y / 16, 207);
            let hem = 12 + (strand % 4) as i32;
            let v = y % 16;
            let l = if v == hem {
                1.3
            } else if v > hem || v == 0 {
                0.58
            } else if v == 1 || (top && v == 7) {
                0.72
            } else {
                0.77 + v as f32 * 0.023
            };
            (
                if strand % 5 == 1 { 0xe6b465 } else { 0xc99753 },
                l + (unit(x, 2, 105) - 0.5) * 0.25,
            )
        }
        RushMat => {
            let warp = ((x / 4) ^ (y / 4)) % 2 == 0;
            let (u, v) = if warp { (x, y) } else { (y, x) };
            let edge = if top { x.min(31 - x) } else { y.min(31 - y) };
            let c = if edge < 2 {
                0x545e48
            } else if edge == 2 {
                0xf3cb81
            } else if warp {
                0xb39c56
            } else {
                0xc8b273
            };
            let l = if v % 4 == 0 {
                0.64
            } else if u % 2 == 0 {
                1.13
            } else {
                0.9
            };
            (c, l)
        }
        _ if top => {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let r = dx.hypot(dy);
            let theta = dy.atan2(dx);
            let phase = (r - theta * (4. / std::f32::consts::TAU)).rem_euclid(4.);
            if !(1.6..=15.8).contains(&r) {
                return (BROWN, 1.);
            }
            (
                0xcf9e60,
                if phase < 0.94 {
                    0.56
                } else if phase < 1.9 {
                    1.23
                } else if ((theta * 11. + r) as i32).rem_euclid(3) == 0 {
                    0.8
                } else {
                    1.
                },
            )
        }
        _ => {
            let bind = centred(x - 7, 16).abs();
            let l = if bind == 2 || y % 4 == 0 {
                0.58
            } else if (x + y) % 5 == 0 {
                0.78
            } else if y % 4 == 1 {
                1.21
            } else {
                1.
            };
            (if bind <= 1 { 0x8f4e3b } else { 0xd6ac6f }, l)
        }
    }
}

fn scales(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    let (x, y) = if top { (y, 31 - x) } else { (x, y) };
    let glaze = match k {
        FiredScale => 0xc35b3b,
        LagoonScale => 0x278788,
        _ => 0x445576,
    };
    // Paint from front to back so the scallop above hides both the gap
    // and the broad lip of its neighbour below. Four courses per block.
    for j in [y / 8 - 1, y / 8] {
        let u = (x + 8 * j).rem_euclid(32);
        let a = centred(u - 8, 16).abs();
        let b = y - j * 8;
        let hem = 12 - (a * a + 8) / 14;
        if b > hem {
            continue;
        }
        let h = if a == 8 || b == hem {
            0.46
        } else if a == 7 || b == hem - 1 {
            0.74
        } else if b == hem - 2 || (u % 16 == 3 && b >= 5) {
            1.34
        } else {
            0.87 + b as f32 * 0.021
        };
        return (
            glaze,
            h + (unit(u / 16, j.rem_euclid(4), k as u32) - 0.5) * 0.17,
        );
    }
    (INK, 1.)
}

fn metal(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    let u = x.min(31 - x);
    let v = y.min(31 - y);
    let edge = u.min(v);
    let r = (u - 3).pow(2) + (v - 3).pow(2);
    let brass = k == BrassPlate;
    if r <= 2 || (!top && (u - 3).pow(2) + (v - 12).pow(2) <= 1) {
        let tack = if brass { 0xffda73 } else { 0xa2a8b8 };
        return (tack, if (x + y) % 3 == 0 { 0.48 } else { 1. });
    }
    let key = if top {
        (2 * x + y) % 32
    } else {
        (x + 2 * y) % 32
    };
    let l = match edge {
        0 => 0.46,
        1 => 1.32,
        2..=4 if !brass => 0.83,
        5 if !brass => 0.57,
        6 if !brass => 1.22,
        _ if key <= 1 => 1.15,
        _ if key <= 5 => 1.08,
        _ => 0.91 + 0.09 * (u as f32 * 0.16).sin(),
    };
    if brass && edge > 1 && unit(x / 2, y / 2, 714) < 0.026 {
        (0x719579, l)
    } else {
        (k.color(), l)
    }
}

fn rosette(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    let (x, y) = if top { (31 - y, x) } else { (x, y) };
    let (a, b) = ((2 * x - 31).abs(), (2 * y - 31).abs());
    let (major, minor) = (a.max(b), a.min(b));
    let edge = (31 - major) / 2;
    let radius = a * a + b * b;
    let dark = if k == Marquetry { BROWN } else { INK };
    let pale = if k == Marquetry { 0xe8a360 } else { CREAM };
    let c = match k {
        Celadon if top => {
            let (u, v) = (x % 16, y % 16);
            if u == 0 || v == 0 {
                0x4a7569
            } else if u == 1 || v == 1 {
                0xcbe5c7
            } else if u + v == 11 {
                0xaad7bf
            } else {
                0x92beaa
            }
        }
        Celadon => {
            if matches!(y, 1 | 29) {
                0xd5e6bf
            } else if matches!(y, 0 | 30 | 31) {
                0x426e69
            } else {
                [
                    0x659387, 0x7aa995, 0xa3ceb9, 0xc4e5ce, 0xa1c7b0, 0x99bfa5, 0x8aa996, 0x689988,
                ][(x % 8) as usize]
            }
        }
        CobaltRose => {
            let quarter = (31 - a).pow(2) + (31 - b).pow(2);
            let petal = (major - 16).pow(2) + 2 * minor * minor;
            let bud = (a - 12).pow(2) + (b - 12).pow(2);
            if edge == 0 {
                0x5f819a
            } else if radius <= 26 {
                GOLD
            } else if radius <= 65 || quarter < 54 {
                MARINE
            } else if petal < 63 {
                0x72b1c2
            } else if petal < 111 || (major == 27 && minor < 5) {
                MARINE
            } else if bud <= 28 {
                0x36688e
            } else if (180..260).contains(&quarter) {
                0x4995a1
            } else {
                0xf7e5c4
            }
        }
        CompassInlay => {
            let quad = if (x < 16) ^ (y < 16) { a > b } else { b > a };
            if edge == 0 {
                dark
            } else if radius <= 18 {
                MILK
            } else if radius < 34 {
                TACK
            } else if major + minor * 3 < 34 {
                if quad { GOLD } else { MILK }
            } else if major * 3 - minor * 2 < 21 {
                if quad { 0x95c1a8 } else { 0x468d89 }
            } else if (459..577).contains(&radius) || (minor == 1 && major > 27) {
                GOLD
            } else if edge <= 2 && minor >= 23 {
                BROWN
            } else {
                dark
            }
        }
        _ => {
            if edge == 0 || edge == 3 {
                dark
            } else if edge == 1 {
                pale
            } else if major + minor * 2 < 22 || 2 * major - minor < 15 {
                if (a > b) ^ (x < 16) ^ (y < 16) {
                    MILK
                } else {
                    0xb36a40
                }
            } else if (a + b - 28).abs() <= 2 {
                0xeaac64
            } else if major == 21 && minor == 21 {
                MILK
            } else if a + b < 28 {
                BROWN
            } else {
                0x804632
            }
        }
    };
    let l = if k == Marquetry {
        0.96 + 0.11 * unit(x / 6, y, 273)
    } else if top && (x + 2 * y) % 21 == 3 {
        1.11
    } else {
        1.
    };
    (c, l)
}

fn dyers(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    let (u, v) = if top { (x, y) } else { (y, x) };
    let d = centred(u - 8, 16).abs() + centred(v - 8, 16).abs();
    let edge = v.min(31 - v);
    let c = match k {
        Madder => {
            if edge == 0 {
                0x71253c
            } else if edge == 2 || (edge == 4 && u % 3 == 1) {
                0xf8a860
            } else if (u + v) % 9 < 2 {
                0xcd4751
            } else {
                0xb73746
            }
        }
        JadeLoom => {
            if edge <= 1 {
                0x1d5158
            } else if edge == 2 {
                GOLD
            } else if d == 5 || d == 7 {
                0x62ac85
            } else if (u % 8 == 0 || v % 8 == 0) && d < 4 {
                0xb4d196
            } else if d < 5 {
                0x23575f
            } else {
                0x308679
            }
        }
        _ => {
            let q = d + (v % 3 == 1) as i32;
            match q {
                0..=1 | 7 => MILK,
                2..=3 | 10..=11 => GOLD,
                4..=5 => 0x912941,
                6 | 8..=9 => 0xe26436,
                _ => 0x323d64,
            }
        }
    };
    (c, if (x + y) % 2 == 0 { 1.04 } else { 0.94 })
}

fn vitreous(k: Kind, top: bool, x: i32, y: i32) -> (u32, f32) {
    let (a, b) = ((2 * x - 31).abs(), (2 * y - 31).abs());
    let edge = (31 - a.max(b)) / 2;
    let ring = a + b;
    let honey = k == PearlShade;
    let c = if edge == 0 || edge == 3 {
        INK
    } else if edge <= 2 {
        if a + b > 53 || edge == 1 { GOLD } else { BROWN }
    } else if top {
        if ring == 24 || ring == 28 || a == 1 || b == 1 {
            if honey { 0xcf682b } else { 0x2d687e }
        } else if a + b <= 7 || ring > 29 {
            MILK
        } else if honey {
            0xffbc53
        } else {
            0x65ded4
        }
    } else if (a == 13 && b < 15) || (a == 15 && b >= 15) {
        INK
    } else if (a - b).abs() == 0 || ring == 24 {
        if honey { 0xe99039 } else { 0x39a7b3 }
    } else if a + b < 11 || (a == 17 && b == 13) {
        if honey { 0xfff6bf } else { 0xc8fff5 }
    } else if honey {
        0xffc767
    } else {
        0x6ee2d8
    };
    (c, 1.)
}

fn shelf(top: bool, x: i32, y: i32) -> (u32, f32) {
    let edge = x.min(31 - x);
    let v = y % 16;
    let c = if edge == 0 || matches!(v, 0 | 15) {
        BROWN
    } else if edge == 1 || v == 1 {
        0xbb8252
    } else if top {
        let scroll = centred(x - 4, 8).abs();
        if scroll <= 2 {
            match v {
                3 | 13 => BROWN,
                4 | 12 => CREAM,
                5 | 11 => 0xc29763,
                8..=9 => 0xad4139,
                _ => 0xf0cd91,
            }
        } else {
            0x724330
        }
    } else {
        let i = (x - 2) / 4;
        let sep = (x - 2) % 4;
        let salt = bits(i, y / 16, 914);
        let crown = 3 + (salt % 6) as i32;
        if v < crown || sep == 3 {
            TACK
        } else if v == crown + 1 || (v == 13 && salt % 2 == 1) {
            GOLD
        } else {
            [
                0x704359, 0xa94535, 0x2f6668, 0x956043, 0xb68d54, 0x455679, 0x53714c,
            ][(salt % 7) as usize]
        }
    };
    (c, 1.)
}

pub(super) fn cut(k: Kind, top: bool, x: i32, y: i32) -> [u8; 4] {
    let seed = k as u32 * 171;
    let (ink, light) = match k {
        SaltAshlar | HarborStone | RoseBond | BlackBrick => course(k, top, x, y),
        ShellRender | DuneRender => {
            let hue = unit((x + y / 3) / 7, y / 4, seed) - 0.5;
            let fleck = bits(x, y, seed ^ 419);
            let chip = if fleck.is_multiple_of(79) {
                -0.13
            } else if fleck.is_multiple_of(107) {
                0.08
            } else {
                0.
            };
            (
                k.color(),
                1. + hue * 0.037 + chip + if top { 0.025 } else { 0. },
            )
        }
        Juniper | Decking | Herringbone | TimberFrame => timber(k, top, x, y),
        RushThatch | RushMat | RopeBale => fibre(k, top, x, y),
        FiredScale | LagoonScale | SlateScale => scales(k, top, x, y),
        BrassPlate | RivetedIron => metal(k, top, x, y),
        Celadon | CobaltRose | CompassInlay | Marquetry => rosette(k, top, x, y),
        Madder | JadeLoom | Ikat => dyers(k, top, x, y),
        PearlShade | BlueShade => vitreous(k, top, x, y),
        Bookcase => shelf(top, x, y),
        _ => unreachable!("undressed material"),
    };
    let grain = (unit(x, y, seed) - 0.5) * 0.053 + (unit(x / 2, y / 2, seed ^ 182) - 0.5) * 0.038;
    shade(ink, light + grain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalogue::RECIPES,
        pack::{Pack, Stack},
        sim::Game,
    };
    use std::collections::HashSet;
    #[test]
    fn port_goods_are_distinct_paid_materials_not_unreachable_menu_entries() {
        let playable = Game::palette();
        let mut cuts = HashSet::new();
        let mut recipes = HashSet::new();
        for (i, r) in RECIPES.iter().enumerate() {
            let mut bill = r.parts.to_vec();
            bill.sort_by_key(|v| v.0 as u8);
            let fresh = recipes.insert(bill);
            if !(47..75).contains(&i) {
                continue;
            }
            assert!(fresh && r.parts.iter().map(|v| v.1).sum::<u16>() <= 9);
            let k = r.product;
            assert_eq!(k as usize, 81 + i - 47);
            assert!(k.worked() && playable.contains(&k) && k.solid() && k.placeable());
            assert_eq!(k.loot(), (k, 1));
            assert_eq!(
                k,
                serde_json::from_slice(&serde_json::to_vec(&k).unwrap()).unwrap()
            );
            let mut pack = Pack::blank();
            for &(part, n) in r.parts {
                assert!(pack.add(Stack::new(part, n)).empty());
            }
            assert_eq!(pack.reserve(r, false), Stack::new(k, r.count));
            assert_eq!(pack.reserve(r, false), Stack::default());
            assert!(pack.slots.iter().all(|slot| slot.empty()));
            for top in [false, true] {
                let pixels = (0..1024)
                    .map(|p| super::super::pixel(k, top, p % 32, p / 32))
                    .collect::<Vec<_>>();
                assert!(pixels.iter().all(|v| v[3] == 255));
                assert!(
                    pixels.iter().collect::<HashSet<_>>().len() >= 12,
                    "{k:?} lacked grain"
                );
                assert!(cuts.insert(pixels), "duplicate cut for {k:?}");
            }
        }
        assert_eq!(cuts.len(), 56);
    }

    #[test]
    #[ignore = "local proof sheet, cap above wall for each material"]
    fn port_material_sheet() -> anyhow::Result<()> {
        let (w, h) = (14 * 88, 2 * 178);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for p in pixels.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&[21, 27, 34, 255]);
        }
        for (i, &k) in ALL[81..109].iter().enumerate() {
            let (left, row) = (i as i32 % 14 * 88 + 3, i as i32 / 14 * 178 + 6);
            for top in [true, false] {
                for y in 0..80 {
                    for x in 0..80 {
                        let j = ((row + y + if top { 0 } else { 82 }) * w + left + x) as usize * 4;
                        let c = super::super::pixel(k, top, x * 32 / 80, y * 32 / 80);
                        pixels[j..j + 4].copy_from_slice(&c);
                    }
                }
            }
        }
        std::fs::create_dir_all("captures/districts")?;
        crate::render::png(
            std::path::Path::new("captures/districts/materials.png"),
            w as u32,
            h as u32,
            &pixels,
        )
    }
}
