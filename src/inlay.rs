//! Little enamel cuts made for the sea chest. Nothing is loaded from disk.
//! Solids sample the actual end and side grain; tools and provisions are
//! hand-drawn at 18 by 18 so their working ends remain readable on the belt.
use super::*;

pub(super) const N: usize = 18;
const AXES: usize = 12;
const W: usize = N * AXES;
const ITEMS: usize = ALL.len().div_ceil(AXES) * N;
const H: usize = ITEMS + 3 * 8;
#[derive(Clone)]
struct Cut([C; N * N]);
impl Cut {
    fn blank() -> Self {
        Self([C::TRANSPARENT; N * N])
    }
    fn dab(&mut self, x: i32, y: i32, c: u32) {
        if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
            self.0[y as usize * N + x as usize] = rgb(c)
        }
    }
    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in y..y + h {
            for i in x..x + w {
                self.dab(i, j, c)
            }
        }
    }
    fn edge(&mut self) {
        let front = self.0;
        for i in 0..N * N {
            if front[i] != C::TRANSPARENT {
                continue;
            }
            let x = i % N;
            if (i >= N && front[i - N] != C::TRANSPARENT)
                || (i < N * (N - 1) && front[i + N] != C::TRANSPARENT)
                || (x > 0 && front[i - 1] != C::TRANSPARENT)
                || (x < N - 1 && front[i + 1] != C::TRANSPARENT)
            {
                self.0[i] = rgb(0x282534);
            }
        }
    }
    fn stroke(&mut self, x: i32, y: i32, length: i32, c: u32) {
        for n in 0..length {
            self.dab(x + n, y - n, c)
        }
    }
    fn sample(&mut self, i: usize, k: Kind, top: bool, s: f32, t: f32, d: f32) {
        let coord = |f: f32| ((f * 32.) as i32).clamp(0, 31);
        let [r, g, b, a] = tiles::pixel(k, top, coord(s), coord(t));
        let p = |v: u8| (v as f32 * d).round() as u8;
        if a > 35 {
            self.0[i] = C::from_rgba_unmultiplied(p(r), p(g), p(b), a.max(165));
        }
    }
    fn prism(&mut self, k: Kind) {
        for i in 0..N * N {
            let x = i as i32 % 18;
            let y = i as i32 / 18;
            if k.sprig() {
                self.sample(
                    i,
                    k,
                    true,
                    (x as f32 + 0.5) / 18.,
                    (y as f32 + 0.5) / 18.,
                    1.12,
                );
                continue;
            }
            // Stagger the facets in whole pixels, never interpolate the join.
            let d = (x.min(17 - x) + 1) / 2;
            let h = 4 - d;
            let ridge = 4 + d;
            if y < h || y > ridge + 9 {
                continue;
            }
            if y <= ridge {
                let v = (y as f32 + 0.5) / 9.;
                let u = (x as f32 - 8.5) / 18.;
                self.sample(i, k, true, v + u, v - u, 1.12);
            } else {
                let u = (x % 9) as f32 / 8.;
                self.sample(
                    i,
                    k,
                    false,
                    u,
                    (y - ridge - 1) as f32 / 8.,
                    if x >= 9 { 0.72 } else { 0.99 },
                );
            }
        }
    }
    fn draw(&mut self, k: Kind) {
        let cocoa = 0x663422;
        let red = 0xb45532;
        let copper = 0xe78f43;
        let flax = 0xffd371;
        let ivory = 0xffefb8;
        let tide = 0x346371;
        let jade = 0x4ab6ae;
        let sea = 0x9fe0c6;
        let iron = 0x608084;
        let frost = 0xeff3e0;
        let ink = 0x313442;
        match k {
            Air => return,
            Berry => {
                for (x, y) in [(2, 6), (10, 7), (6, 11)] {
                    self.bar(x + 1, y, 4, 6, 0x861c36);
                    self.bar(x, y + 1, 6, 4, 0x861c36);
                    self.bar(x + 1, y, 3, 4, 0xe93139);
                    self.bar(x, y + 1, 5, 2, 0xf34a3d);
                    self.bar(x + 1, y + 1, 2, 1, 0xffb772);
                    self.dab(x + 1, y + 2, 0xffdbc2);
                    self.bar(x + 2, y + 4, 2, 1, 0xb51b37);
                }
                self.bar(8, 3, 2, 5, 0x517345);
                self.bar(9, 2, 2, 2, cocoa);
                self.bar(4, 2, 4, 2, 0x548236);
                self.bar(5, 3, 3, 2, 0x749e36);
                self.bar(3, 1, 3, 2, 0x8bc046);
                self.bar(11, 4, 4, 2, 0x588337);
                self.bar(13, 3, 3, 2, 0x9acf52);
                self.dab(4, 1, 0xd1ea65);
                self.dab(15, 3, 0xe9f77e);
            }
            Pick | Ax | Spade | Flute | Reed => {
                for (dx, dy, len, col) in [(0, 0, 13, cocoa), (0, -1, 12, red), (1, 0, 12, copper)]
                {
                    self.stroke(2 + dx, 15 + dy, len, col)
                }
                for n in [2, 4, 6] {
                    self.bar(n, 16 - n, 2, 2, if k == Flute { jade } else { tide });
                    self.dab(n, 15 - n, flax);
                }
                self.dab(2, 16, flax);
                match k {
                    Pick => {
                        for i in 0..5 {
                            let j = 4 - i;
                            self.bar(4 + i * 2, 1 + i + j * j / 8, 3, 2, iron);
                            self.bar(13 - i - j * j / 8, 5 + i * 2, 2, 3, iron);
                        }
                        self.bar(6, 2, 5, 2, sea);
                        self.bar(4, 3, 4, 1, sea);
                        self.bar(10, 4, 3, 2, jade);
                        self.bar(14, 7, 2, 4, sea);
                        self.bar(15, 10, 1, 3, sea);
                        self.bar(13, 12, 2, 2, tide);
                        self.bar(2, 4, 3, 1, frost);
                        self.bar(7, 2, 3, 1, frost);
                        self.bar(14, 8, 1, 2, frost);
                        self.bar(10, 4, 3, 4, cocoa);
                        self.bar(10, 4, 3, 2, copper);
                        self.bar(11, 4, 2, 1, flax);
                    }
                    Ax => {
                        self.bar(10, 2, 4, 5, copper);
                        self.bar(9, 2, 3, 4, iron);
                        self.bar(7, 1, 3, 6, sea);
                        self.bar(5, 2, 3, 4, jade);
                        self.bar(4, 3, 2, 4, frost);
                        self.bar(5, 6, 2, 2, frost);
                        self.bar(7, 7, 2, 2, sea);
                        self.dab(9, 7, iron);
                        self.bar(9, 3, 3, 3, cocoa);
                        self.bar(9, 3, 2, 2, flax);
                        self.bar(12, 6, 3, 2, copper);
                    }
                    Spade => {
                        self.bar(10, 3, 6, 5, iron);
                        self.bar(12, 2, 4, 5, sea);
                        self.bar(13, 1, 3, 4, frost);
                        self.bar(9, 5, 5, 3, tide);
                        self.bar(14, 3, 3, 3, sea);
                        self.stroke(10, 7, 5, frost);
                        self.stroke(9, 8, 3, copper);
                        self.bar(1, 13, 3, 2, flax);
                        self.dab(4, 15, flax);
                    }
                    Flute => {
                        for i in [3, 7, 11, 14] {
                            self.bar(i - 1, 16 - i, 3, 2, ivory);
                            self.dab(i + 1, 18 - i, copper);
                        }
                        for i in [5, 8, 10, 12] {
                            self.dab(i, 16 - i, tide)
                        }
                    }
                    _ => {
                        self.bar(8, 5, 5, 4, copper);
                        self.bar(10, 7, 4, 3, copper);
                        self.stroke(8, 5, 5, flax);
                        self.stroke(12, 9, 5, flax);
                        self.stroke(8, 4, 4, ivory);
                        self.stroke(12, 8, 4, ivory);
                        self.bar(11, 1, 2, 2, sea);
                        self.bar(15, 5, 2, 2, sea);
                        self.bar(9, 6, 2, 2, jade);
                    }
                }
            }
            Fibre | Ribbon => {
                for (x, y, c) in [
                    (2, 10, red),
                    (2, 12, copper),
                    (3, 13, flax),
                    (5, 13, red),
                    (5, 15, flax),
                    (7, 15, ivory),
                ] {
                    self.stroke(x, y, 9, c);
                    self.stroke(x, y + 1, 9, c);
                }
                for i in 0..5 {
                    let j = if k == Fibre { 0 } else { 3 };
                    for n in [0, j] {
                        self.bar(
                            6 + i + n,
                            6 + i - n,
                            2,
                            2,
                            if i % 2 == 0 { tide } else { jade },
                        );
                    }
                }
                self.dab(8, 7, sea);
                self.dab(9, 10, flax);
            }
            Meal => {
                self.bar(3, 7, 12, 7, red);
                self.bar(2, 8, 14, 4, copper);
                self.bar(4, 5, 10, 3, flax);
                self.bar(5, 4, 8, 3, ivory);
                self.bar(3, 7, 12, 3, ivory);
                self.bar(4, 9, 2, 3, ivory);
                self.bar(10, 9, 2, 2, ivory);
                self.bar(8, 3, 3, 3, 0xc6203a);
                self.dab(8, 3, 0xff9a51);
                for i in [5, 7, 12, 14] {
                    self.dab(i, 6 + i % 3, red);
                }
            }
            Prism => {
                for y in 1i32..=16 {
                    let r = (7 - (8 - y).abs()).clamp(0, 5);
                    self.bar(8 - r, y, 2 * r + 1, 1, tide);
                    self.bar(8 - r, y, r + 1, 1, jade);
                    self.bar(7 - r / 2, y, 2, 1, if y < 9 { frost } else { sea });
                }
                self.bar(10, 7, 4, 2, sea);
                self.bar(11, 6, 2, 4, frost);
            }
            Bar => {
                for n in 0..5 {
                    self.bar(2 + n, 9 - n, 10, 5, red);
                    self.bar(2 + n, 9 - n, 10, 1, copper);
                    self.bar(3 + n, 8 - n, 8, 1, flax);
                }
                self.bar(2, 9, 10, 1, flax);
                self.bar(3, 9, 4, 1, ivory);
                self.bar(3, 10, 7, 2, copper);
            }
            Reel => {
                for i in 0..14 {
                    for j in 0..14 {
                        let d = (i * 2 - 13) * (i * 2 - 13) + (j * 2 - 13) * (j * 2 - 13);
                        let c = match d {
                            0..=8 => flax,
                            9..=24 => ink,
                            25..=56 => copper,
                            57..=80 => ivory,
                            81..=128 => jade,
                            129..=180 => tide,
                            _ => continue,
                        };
                        self.dab(i + 2, j + 2, c);
                    }
                }
                self.bar(5, 4, 4, 1, sea);
                self.bar(12, 13, 5, 2, flax);
            }
            Skiff => {
                self.bar(7, 1, 1, 12, cocoa);
                for y in 2..12 {
                    self.bar(
                        9,
                        y,
                        1 + (y - 2) * 2 / 3,
                        1,
                        if y == 9 || y == 10 { red } else { ivory },
                    );
                }
                for y in 5..12 {
                    self.bar(6 - (y - 4) / 2, y, (y - 4) / 2, 1, copper);
                }
                self.bar(1, 12, 16, 2, tide);
                self.bar(3, 14, 11, 2, jade);
                self.bar(2, 12, 13, 1, flax);
                self.bar(4, 15, 7, 1, sea);
            }
            Grips => {
                for i in 0..2 {
                    self.bar(3 + i * 7, 4, 5, 9, tide);
                    self.bar(3 + i * 7, 3, 3, 7, jade);
                    self.bar(4 + i * 7, 2, 1, 6, sea);
                    self.bar(2 + i * 7, 10, 6, 3, red);
                    self.bar(2 + i * 7, 13, 6, 2, copper);
                }
            }
            Oilcap => {
                self.bar(4, 4, 10, 8, copper);
                self.bar(5, 3, 8, 7, flax);
                self.bar(2, 9, 14, 4, red);
                self.bar(1, 9, 16, 2, flax);
                self.bar(3, 8, 12, 2, tide);
                self.bar(8, 8, 2, 2, ivory);
                self.bar(4, 11, 3, 3, red);
                self.bar(11, 11, 3, 3, red);
                self.bar(5, 4, 3, 1, ivory);
            }
            Slicker => {
                self.bar(3, 3, 12, 8, copper);
                self.bar(1, 5, 4, 8, red);
                self.bar(13, 5, 4, 8, red);
                self.bar(5, 5, 8, 11, copper);
                self.bar(5, 3, 3, 12, flax);
                self.bar(2, 4, 3, 7, flax);
                self.bar(13, 4, 3, 7, copper);
                self.bar(6, 2, 6, 2, tide);
                self.bar(7, 4, 4, 2, tide);
                self.bar(1, 11, 4, 1, sea);
                self.bar(13, 11, 4, 1, sea);
                self.bar(5, 14, 8, 2, red);
                for i in [7, 10, 13] {
                    self.dab(9, i, ivory);
                }
            }
            Waders => {
                self.bar(3, 2, 12, 6, tide);
                self.bar(3, 3, 12, 2, cocoa);
                self.bar(7, 3, 4, 2, flax);
                for i in [3, 10] {
                    self.bar(i, 7, 5, 9, tide);
                    self.bar(i, 6, 3, 7, jade);
                    self.bar(i, 13, 5, 1, sea);
                }
            }
            Boots => {
                for i in [1, 10] {
                    self.bar(i + 2, 5, 5, 9, cocoa);
                    self.bar(i + 2, 5, 4, 6, red);
                    self.bar(i + 1, 4, 6, 2, copper);
                    self.bar(i + 3, 7, 1, 1, flax);
                    self.bar(i, 11, 7, 4, red);
                    self.bar(i + 1, 10, 3, 3, copper);
                    self.bar(i, 14, 7, 2, ink);
                    self.bar(i + 2, 13, 2, 1, flax);
                }
            }
            _ => {
                self.prism(k);
                return;
            }
        }
        self.edge();
    }
}

fn letter(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [15, 16, 16, 16, 16, 16, 15],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [15, 16, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [7, 2, 2, 2, 2, 2, 7],
        'J' => [15, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        'a' => [0, 0, 14, 1, 15, 17, 15],
        'b' => [16, 16, 30, 17, 17, 17, 30],
        'c' => [0, 0, 15, 16, 16, 16, 15],
        'd' => [1, 1, 15, 17, 17, 17, 15],
        'e' => [0, 0, 14, 17, 31, 16, 15],
        'f' => [3, 4, 15, 4, 4, 4, 4],
        'g' => [0, 15, 17, 17, 15, 1, 14],
        'h' => [16, 16, 30, 17, 17, 17, 17],
        'i' => [1, 0, 1, 1, 1, 1, 1],
        'j' => [1, 0, 3, 1, 1, 1, 6],
        'k' => [8, 8, 9, 10, 12, 10, 9],
        'l' => [3, 1, 1, 1, 1, 1, 1],
        'm' => [0, 0, 26, 21, 21, 21, 21],
        'n' => [0, 0, 30, 17, 17, 17, 17],
        'o' => [0, 0, 14, 17, 17, 17, 14],
        'p' => [0, 30, 17, 17, 30, 16, 16],
        'q' => [0, 15, 17, 17, 15, 1, 1],
        'r' => [0, 0, 11, 12, 8, 8, 8],
        's' => [0, 0, 15, 16, 14, 1, 30],
        't' => [4, 4, 15, 4, 4, 4, 3],
        'u' => [0, 0, 17, 17, 17, 19, 13],
        'v' => [0, 0, 17, 17, 17, 10, 4],
        'w' => [0, 0, 17, 17, 21, 21, 10],
        'x' => [0, 0, 17, 10, 4, 10, 17],
        'y' => [0, 17, 17, 17, 15, 1, 14],
        'z' => [0, 0, 31, 2, 4, 8, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 2, 4, 4, 4],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '!' => [1, 1, 1, 1, 1, 0, 1],
        '-' => [0, 0, 0, 15, 0, 0, 0],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        ':' => [0, 0, 1, 0, 0, 1, 0],
        '<' => [1, 2, 4, 8, 4, 2, 1],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '.' => [0, 0, 0, 0, 0, 0, 1],
        ',' => [0, 0, 0, 0, 0, 1, 2],
        '\'' => [1, 1, 2, 0, 0, 0, 0],
        '(' => [1, 2, 4, 4, 4, 2, 1],
        ')' => [4, 2, 1, 1, 1, 2, 4],
        '%' => [25, 25, 2, 4, 8, 19, 19],
        '#' => [10, 31, 10, 10, 31, 10, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        _ => [0; 7],
    }
}
fn clean(c: char) -> char {
    match c {
        '’' => '\'',
        '·' => '.',
        '×' => 'x',
        '–' | '—' => '-',
        c if c.is_ascii_graphic() || c == ' ' => c,
        _ => '?',
    }
}
fn width(c: char) -> usize {
    match c {
        'i' | '!' | '.' | ':' => 1,
        'l' | ',' | '\'' => 2,
        'I' | 'j' | '(' | ')' | ' ' => 3,
        'r' | 'k' | '<' | '>' | '-' => 4,
        _ => 5,
    }
}
pub(super) fn len(s: &str) -> f32 {
    s.chars()
        .map(|c| width(clean(c)) + 1)
        .sum::<usize>()
        .saturating_sub(1) as f32
}
pub(super) fn cuts(ctx: &egui::Context) -> egui::TextureHandle {
    let mut px = vec![C::TRANSPARENT; W * H];
    for &k in ALL {
        let mut cut = Cut::blank();
        cut.draw(k);
        let start = (k as usize / AXES) * N * W + k as usize % AXES * N;
        for j in 0..N {
            px[start + j * W..start + j * W + N].copy_from_slice(&cut.0[j * N..(j + 1) * N]);
        }
    }
    for i in 0..95 {
        let c = (32 + i) as u8 as char;
        for (j, bits) in letter(c).into_iter().enumerate() {
            for x in 0..width(c) {
                if bits & (1 << (width(c) - 1 - x)) != 0 {
                    px[(ITEMS + i / 32 * 8 + j) * W + (i % 32) * 6 + x] = C::WHITE;
                }
            }
        }
    }
    ctx.load_texture(
        "Enamel cuts",
        egui::ColorImage::new([W, H], px),
        egui::TextureOptions::NEAREST,
    )
}
fn uv(x: usize, y: usize, w: usize, h: usize) -> Rect {
    rect(
        x as f32 / W as f32,
        y as f32 / H as f32,
        w as f32 / W as f32,
        h as f32 / H as f32,
    )
}
impl Canvas<'_> {
    pub(super) fn cut(&self, at: Rect, k: Kind, tint: C) {
        if k != Air {
            self.p.image(
                self.cuts,
                at,
                uv(k as usize % AXES * N, k as usize / AXES * N, N, N),
                tint,
            );
        }
    }
    pub(super) fn lettering(&self, at: Pos2, s: &str, unit: f32, ink: C) {
        let mut x = at.x;
        for c in s.chars().map(clean) {
            let i = c as usize - 32;
            let w = width(c);
            if c != ' ' {
                self.p.image(
                    self.cuts,
                    rect(x, at.y, w as f32 * unit, 7. * unit),
                    uv(i % 32 * 6, ITEMS + i / 32 * 8, w, 7),
                    ink,
                );
            }
            x += (w + 1) as f32 * unit;
        }
    }
    pub(super) fn flat(&self, r: Rect, c: C) {
        // A lonely pixel (e.g. the output arrow's tip) must not be
        // shortened into a zero-length line by the thin-rect tessellator.
        if r.is_positive() && r.width().max(r.height()) * self.p.pixels_per_point() < 1.5 {
            let mut pixel = egui::Mesh::default();
            pixel.add_colored_rect(r, c);
            self.p.add(Shape::mesh(pixel));
        } else {
            self.p.rect_filled(r, 0., c);
        }
    }
    pub(super) fn parcel(&self, at: Pos2, s: Stack, unit: f32) {
        if s.empty() {
            return;
        }
        self.cut(box_at(at, 18. * unit, 18. * unit), s.kind, C::WHITE);
        if s.n > 1 {
            let number = s.n.to_string();
            // A full two-tone keyline protects all seven strokes even against
            // a near-white facet. Stay inside the bevel, not on its lip.
            let origin = at + v((8. - len(&number)) * unit, unit);
            for (dx, dy) in [(0., -1.), (-1., 0.), (1., 0.), (0., 1.), (1., 1.)] {
                self.lettering(
                    origin + v(dx * unit, dy * unit),
                    &number,
                    unit,
                    rgb(0x241e29),
                );
            }
            self.lettering(origin, &number, unit, C::WHITE);
        }
        if s.wear > 0 {
            let frac = 1. - s.wear as f32 / s.kind.life() as f32;
            let x = at.x - unit * 7.;
            let y = at.y + unit * 6.;
            self.flat(rect(x, y, 14. * unit, 3. * unit), rgb(0x1e1724));
            self.flat(
                rect(x + unit, y + unit, (frac * 12.).ceil() * unit, unit),
                if frac > 0.6 {
                    rgb(0x92f180)
                } else if frac > 0.27 {
                    rgb(0xffc749)
                } else {
                    rgb(0xff6855)
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_owned_stack_has_a_unique_cut_and_printable_name() {
        let mut seen = std::collections::HashMap::new();
        for k in Game::palette() {
            let mut icon = Cut::blank();
            icon.draw(k);
            assert!(
                icon.0.iter().filter(|&&c| c != C::TRANSPARENT).count() > 12,
                "blank {k:?}"
            );
            let previous = seen.insert(icon.0, k);
            assert!(previous.is_none(), "alias {previous:?} vs {k:?}");
            for c in k.name().chars().map(clean).filter(|c| *c != ' ') {
                assert_ne!(letter(c), [0; 7], "missing {c:?} in {k:?}");
            }
        }
    }
}
