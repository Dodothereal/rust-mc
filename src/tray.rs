//! Dry Goods: a bevelled field chest, a hinged order book and a roll
//! containing the nine surplus pockets from the earlier roomy field kit.
//! Everything here is measured once in native pixels; the very same rectangles
//! feed Journal::hit. Blank steel and the casting area are disjoint.
use super::*;
use crate::{
    pack::{LOCKER, TABLE},
    wardrobe::{LEFT, SPARE, WEAR},
};
const WIDTH: f32 = 196.;
const HEIGHT: f32 = 182.;
const FLAP: f32 = 140.;
const BLACK: u32 = 0x20232b;
const STEEL: u32 = 0xc9cbc5;
const DARKEN: u32 = 0x696d72;
const SHINE: u32 = 0xf5f5e9;
const FACE: u32 = 0x373a43;
const HOLLOW: u32 = 0x858887;
const VARNISH: u32 = 0x285e5a;

pub(super) fn pitch(mid: Pos2, native: f32) -> f32 {
    let physical = v(mid.x, mid.y) * native * 2.;
    let permissible = (physical.y / 212.).min(physical.x / 340.);
    let pixels = (physical.y / 245.)
        .round()
        .max(1.)
        .min(if permissible >= 1. {
            permissible.floor()
        } else {
            permissible
        });
    pixels / native
}
pub(super) fn book(g: &Game) -> bool {
    g.pane == Pane::Pack && (g.kit.book || matches!(g.nav, Some(Action::Craft(_))))
}
#[derive(Clone, Copy)]
struct Layout {
    origin: Pos2,
    u: f32,
    width: f32,
    extra: f32,
    height: f32,
}
impl Layout {
    fn new(g: &Game, mid: Pos2, native: f32) -> Self {
        let u = pitch(mid, native);
        let extra = if book(g) { FLAP } else { 0. };
        let height = HEIGHT + if g.kit.reserve { 24. } else { 0. };
        let origin = mid - v((WIDTH - extra) * 0.5, height * 0.5) * u;
        let origin = pt(
            (origin.x * native).round() / native,
            (origin.y * native).round() / native,
        );
        Self {
            origin,
            u,
            width: WIDTH,
            extra,
            height,
        }
    }
    fn at(self, x: f32, y: f32) -> Pos2 {
        self.origin + v(x, y) * self.u
    }
    fn r(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), v(w, h) * self.u)
    }
}
pub(super) fn gaze(g: &Game, mid: Pos2, cursor: Pos2, native: f32) -> egui::Vec2 {
    let l = Layout::new(g, mid, native);
    (cursor - l.at(57., 26.)) / l.u * 0.11
}
struct Chest<'a, 'b> {
    c: &'a Canvas<'b>,
    l: Layout,
    inspect: RefCell<Option<(Rect, String, String)>>,
}
impl Chest<'_, '_> {
    fn ink(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.c.flat(self.l.r(x, y, w, h), rgb(c))
    }
    fn word(&self, x: f32, y: f32, s: &str, c: u32) {
        self.c.lettering(self.l.at(x, y), s, self.l.u, rgb(c))
    }
    fn bevel(&self, r: Rect, light: u32, shadow: u32, color: u32) {
        let q = self.l.u;
        self.c.flat(r, rgb(shadow));
        self.c
            .flat(Rect::from_min_max(r.min, r.max - v(q, q)), rgb(light));
        self.c.flat(r.shrink(q), rgb(color));
    }
    fn shell(&self, x: f32, w: f32, h: f32) {
        self.ink(x, 3., w, h - 6., BLACK);
        self.ink(x + 1., 1., w - 2., h - 2., BLACK);
        self.ink(x + 3., 0., w - 6., h, BLACK);
        self.ink(x + 1., 3., w - 2., h - 6., DARKEN);
        self.ink(x + 3., 1., w - 6., h - 2., DARKEN);
        self.ink(x + 1., 3., w - 4., h - 8., SHINE);
        self.ink(x + 3., 1., w - 8., h - 4., SHINE);
        self.ink(x + 3., 3., w - 6., h - 6., STEEL);
        self.ink(x + 4., 3., w - 8., 1., 0xdfe1d9);
        self.ink(x + 3., 4., 1., h - 8., 0xdfe1d9);
        // Two shared copper hinges on a folded chart, small corner pins.
        for (u, y) in [
            (x + 3., h - 5.),
            (x + w - 5., h - 5.),
            (x + 3., 3.),
            (x + w - 5., 3.),
        ] {
            self.ink(u, y, 2., 2., 0x8e8477);
            self.ink(u, y, 1., 1., 0xffedb5);
        }
    }
    fn cast_area(&self) {
        let pane = self.l.r(
            -self.l.extra,
            0.,
            self.l.width + self.l.extra,
            self.l.height,
        );
        let w = self.c.mid.x * 2.;
        let h = self.c.mid.y * 2.;
        for r in [
            rect(0., 0., w, pane.top()),
            rect(0., pane.bottom(), w, h - pane.bottom()),
            rect(0., pane.top(), pane.left(), pane.height()),
            rect(pane.right(), pane.top(), w - pane.right(), pane.height()),
        ] {
            if r.width() > 0. && r.height() > 0. {
                self.c
                    .areas
                    .borrow_mut()
                    .push((r.shrink(self.l.u * 0.01), Action::CastOff));
            }
        }
    }
    fn hover(&self, r: Rect, title: impl Into<String>, detail: impl Into<String>) {
        self.inspect.replace(Some((r, title.into(), detail.into())));
    }
    fn hints(&self) {
        let g = self.c.g;
        let q = self.l.u;
        if !g.pack.hand.empty() {
            self.c.parcel(self.c.cursor, g.pack.hand, q);
        } else if let Some((source, title, detail)) = self.inspect.take() {
            let at = if self.c.g.nav.is_some() {
                source.right_top()
            } else {
                self.c.cursor
            };
            let w = (inlay::len(&title).max(inlay::len(&detail)) + 9.) * q;
            let h = if detail.is_empty() { 14. } else { 24. } * q;
            let right = self.c.mid.x * 2.;
            let bottom = self.c.mid.y * 2.;
            let x = if at.x + w + 10. * q >= right {
                at.x - 8. * q - w
            } else {
                at.x + 7. * q
            };
            // Anchor to the cell, not a row of icons beneath the pointer:
            // a hint for search must not paint over the adjacent close mark.
            let above = source.top() - h - 2. * q;
            let y = if above < q {
                source.bottom() + 2. * q
            } else {
                above
            };
            let native = self.c.p.ctx().pixels_per_point();
            let snap = |v: f32| (v * native).round() / native;
            // The order arrow and its result are one piece of information.
            // A pointer over a lower ingredient must not split that pair.
            // Keep the hint as close as possible, using the other edge of the
            // source if the usual anchor covers the result. Snap first: a
            // logical gap can disappear on a one-pixel display.
            let place = |x: f32, y: f32| {
                rect(
                    snap(x.clamp(q, (right - w - q).max(q))),
                    snap(y.clamp(q, (bottom - h - q).max(q))),
                    w,
                    h,
                )
            };
            let mut r = place(x, y);
            if g.pane == Pane::Pack {
                let output = if g.kit.large() {
                    self.l.r(85., 39., 48., 26.)
                } else {
                    self.l.r(148., 30., 41., 26.)
                };
                if r.intersects(output) {
                    let gap = 2. * q;
                    if let Some(clear) = [
                        place(x, source.bottom() + gap),
                        place(x, output.top() - h - gap),
                        place(x, output.bottom() + gap),
                        place(source.left() - w - gap, y),
                        place(source.right() + gap, y),
                    ]
                    .into_iter()
                    .find(|r| !r.intersects(output) && !r.intersects(source))
                    {
                        r = clear;
                    }
                }
            }
            self.c.flat(r, alpha(rgb(0x121725), 247));
            self.c.flat(r.shrink(q), rgb(0x527476));
            self.c.flat(r.shrink(q * 2.), rgb(0x18202d));
            self.c
                .lettering(r.min + v(4., 3.) * q, &title, q, rgb(0xfff8dd));
            if !detail.is_empty() {
                self.c
                    .lettering(r.min + v(4., 13.) * q, &detail, q, rgb(0x8ddfce));
            }
        }
        if g.notice > 0.
            && !g.toast.is_empty()
            && g.toast.len() <= 65
            && !g.toast.starts_with("Made ")
        {
            let at = self
                .l
                .at((self.l.width - self.l.extra) * 0.5, self.l.height + 6.);
            if at.y + 16. < 2. * self.c.mid.y {
                self.c.label(at + v(0., 6.), &g.toast, PAPER);
            }
        }
    }
    fn name(&self, r: Rect, value: Stack) {
        if value.empty() {
            return;
        }
        let detail = if value.kind.life() > 0 {
            format!(
                "{}/{} wear left",
                value.kind.life() - value.wear,
                value.kind.life()
            )
        } else {
            String::new()
        };
        self.hover(r, value.kind.name(), detail);
    }
    fn point(&self, r: Rect, over: bool) {
        if over {
            self.c.flat(r.shrink(self.l.u), C::from_white_alpha(103));
            if self.c.g.nav.is_some() {
                let q = self.l.u;
                let l = r.left();
                let t = r.top();
                for a in [
                    rect(l, t, r.width(), q),
                    rect(l, t, q, r.height()),
                    rect(r.right() - q, t, q, r.height()),
                    rect(l, r.bottom() - q, r.width(), q),
                ] {
                    self.c.flat(a, rgb(0x184d49));
                }
            }
        }
    }
    fn cell(&self, x: f32, y: f32, id: usize, s: Stack) {
        let g = self.c.g;
        let r = self.l.r(x, y, 20., 20.);
        let over = self.c.action(r, Action::Slot(id));
        let swept = g.brush.as_ref().is_some_and(|b| b.contains(id));
        self.bevel(r, 0x4c5051, SHINE, if swept { 0x6aaca1 } else { HOLLOW });
        if id == g.pack.selected {
            self.ink(x + 6., y + 19., 8., 1., VARNISH);
        }
        if s.empty() && (WEAR..=WEAR + LEFT).contains(&id) {
            let i = id - WEAR;
            if i < LEFT {
                let k = crate::wardrobe::CLOTHING[i];
                self.c.cut(
                    self.l.r(x + 3., y + 3., 14., 14.),
                    k,
                    C::from_rgba_unmultiplied(87, 95, 96, 109),
                );
            } else {
                for (u, v, w, h) in [
                    (5., 7., 9., 7.),
                    (6., 4., 2., 6.),
                    (9., 3., 2., 6.),
                    (12., 5., 2., 6.),
                    (3., 9., 2., 3.),
                    (6., 14., 7., 2.),
                ] {
                    self.ink(x + u, y + v, w, h, 0x626664)
                }
            }
            if over {
                self.hover(
                    r,
                    ["Head", "Coat", "Legs", "Feet", "Off hand"][i],
                    if i == LEFT { "F to swap" } else { "" },
                );
            }
        } else {
            self.c.parcel(r.center(), s, self.l.u);
            if over {
                self.name(r, s);
            }
        }
        self.point(r, over);
    }
    fn pocket_rows(&self) {
        let g = self.c.g;
        for (i, &item) in g.pack.slots.iter().take(SPARE).enumerate() {
            let row = if i < BELT {
                155.
            } else {
                91. + 20. * ((i - BELT) / BELT) as f32
            };
            self.cell(8. + (i % BELT) as f32 * 20., row, i, item);
        }
        if g.kit.reserve {
            self.ink(8., 177., 180., 1., 0x878a85);
            self.ink(8., 178., 180., 1., SHINE);
            for i in 0..BELT {
                self.cell(
                    8. + i as f32 * 20.,
                    180.,
                    SPARE + i,
                    g.pack.slots[SPARE + i],
                );
            }
        }
    }
    fn key(&self, a: Action, x: f32, y: f32, w: f32, h: f32) {
        let r = self.l.r(x, y, w, h);
        let over = self.c.action(r, a);
        let g = self.c.g;
        let down = matches!(a, Action::Reserve) && g.kit.reserve || a == Action::Book && g.kit.book;
        let surface = if over {
            0x96dac9
        } else if down {
            0x92b5a6
        } else {
            0xb3b6b0
        };
        if down {
            self.bevel(r, DARKEN, SHINE, surface)
        } else {
            self.bevel(r, SHINE, DARKEN, surface)
        }
        let x = x + ((w - 10.) * 0.5).floor();
        let y = y + ((h - 10.) * 0.5).floor();
        let symbol = |data: &[&str], ink: u32| {
            let mut mark = egui::Mesh::default();
            mark.reserve_triangles(68);
            mark.reserve_vertices(136);
            for (dy, row) in data.iter().enumerate() {
                for (dx, c) in row.chars().enumerate() {
                    if c != '.' {
                        mark.add_colored_rect(
                            self.l.r(x + dx as f32, y + dy as f32, 1., 1.),
                            rgb(ink),
                        );
                    }
                }
            }
            self.c.p.add(Shape::mesh(mark));
        };
        let (title, details) = match a {
            Action::Book => {
                self.ink(x - 1., y, 12., 10., 0x384543);
                self.ink(x, y, 10., 9., 0x36705a);
                self.ink(x, y + 1., 2., 7., 0x7db694);
                self.ink(x + 3., y + 1., 6., 6., 0x3c8760);
                self.ink(x + 3., y + 8., 7., 1., 0xffedbc);
                self.ink(x + 4., y + 2., 3., 3., 0xe9a456);
                self.ink(x + 5., y + 1., 1., 5., 0xffedb0);
                self.ink(x + 3., y + 3., 5., 1., 0xffedb0);
                ("Recipes", "T to open or close")
            }
            Action::Resume => {
                symbol(
                    &[
                        "..........",
                        ".#......#.",
                        "..#....#..",
                        "...#..#...",
                        "....##....",
                        "....##....",
                        "...#..#...",
                        "..#....#..",
                        ".#......#.",
                    ],
                    FACE,
                );
                ("Close", "E or Esc")
            }
            Action::ClearTable => {
                symbol(
                    &[
                        "..........",
                        "....#.....",
                        "...##.....",
                        "..#######.",
                        ".##.....##",
                        "..###...##",
                        "....#...##",
                        ".......##.",
                        "....####..",
                    ],
                    FACE,
                );
                ("Return ingredients", "")
            }
            Action::Reserve => {
                self.ink(x, y + 2., 10., 7., 0x655045);
                self.ink(x + 1., y + 3., 8., 5., 0xc68446);
                self.ink(x + 3., y + 4., 4., 1., 0x603e35);
                for dx in [1., 7.] {
                    self.ink(x + dx, y + 1., 2., 6., 0xffc36c);
                }
                if g.pack.spare_used() > 0 {
                    self.ink(x + 4., y + 6., 2., 2., 0x62efde);
                }
                ("Pocket roll", "R for 9 more slots")
            }
            Action::Sort => {
                for i in 0..3 {
                    self.ink(x + 1., y + 1. + i as f32 * 3., 9. - i as f32 * 2., 2., FACE)
                }
                ("Sort storage", "Leaves belt alone")
            }
            Action::Index | Action::Inventory => {
                self.c.cut(
                    self.l.r(x - 1., y - 1., 12., 12.),
                    if a == Action::Index { Frost } else { Store },
                    C::WHITE,
                );
                (
                    if a == Action::Index {
                        "Materials"
                    } else {
                        "Inventory"
                    },
                    "",
                )
            }
            Action::Turn(i) => {
                self.word(x + 3., y + 1., if i < 0 { "<" } else { ">" }, FACE);
                (if i < 0 { "Previous page" } else { "Next page" }, "")
            }
            Action::CycleOutput => {
                self.word(x + 3., y + 1., "+", FACE);
                ("Alternate result", "")
            }
            Action::Atlas(_) => {
                symbol(
                    &[
                        "..####....",
                        ".##..##...",
                        "##....##..",
                        "#......#..",
                        "#......#..",
                        "##....##..",
                        ".##..###..",
                        "..####.##.",
                        "........##",
                        ".........#",
                    ],
                    FACE,
                );
                ("Search all recipes", "L for the atlas")
            }
            Action::PlanBench => {
                self.c
                    .cut(self.l.r(x - 2., y - 2., 14., 14.), Bench, C::WHITE);
                ("Joiner's bench", "Fill with 4 timber")
            }
            _ => unreachable!(),
        };
        if over {
            self.hover(r, title, details);
        }
    }
    fn title_keys(&self) {
        self.key(Action::Resume, 175., 7., 13., 13.);
        if self.c.g.pane == Pane::Pack {
            self.key(
                Action::Atlas(crate::recipes::Command::Open),
                159.,
                7.,
                13.,
                13.,
            );
            if self.c.g.creative {
                self.key(Action::Index, 143., 7., 13., 13.);
            }
        }
    }
    fn items(&self) {
        let r = self.l.r(29., 7., 56., 80.);
        self.bevel(r, 0x3a4248, SHINE, 0x1e2d38);
        if let Some(mirror) = self.c.mirror {
            let inner = r.shrink(self.l.u);
            self.c
                .p
                .image(mirror.texture, inner, rect(0., 0., 1., 1.), C::WHITE);
            for (at, s) in mirror
                .anchors
                .into_iter()
                .zip([self.c.g.pack.active(), self.c.g.pack.gear[LEFT]])
            {
                let middle = inner.min + v(at.x.clamp(6., 48.).round(), at.y.round()) * self.l.u;
                self.c.cut(
                    box_at(middle, 12. * self.l.u, 12. * self.l.u),
                    s.kind,
                    C::WHITE,
                );
            }
        }
        for i in 0..LEFT {
            self.cell(8., 7. + 20. * i as f32, WEAR + i, self.c.g.pack.gear[i]);
        }
        self.cell(86., 67., WEAR + LEFT, self.c.g.pack.gear[LEFT]);
    }
    fn table(&self) {
        let g = self.c.g;
        let large = g.kit.large();
        let (x, y, side, ox, oy) = if large {
            self.word(13., 10., g.kit.surface.name(), FACE);
            self.key(Action::Book, 149., 32., 18., 17.);
            self.key(Action::ClearTable, 170., 32., 18., 17.);
            self.key(Action::Sort, 149., 52., 18., 17.);
            self.key(Action::Reserve, 170., 52., 18., 17.);
            (23., 23., 3, 108., 40.)
        } else {
            self.items();
            self.word(if g.creative { 90. } else { 107. }, 10., "Crafting", FACE);
            self.key(Action::Book, 108., 68., 17., 17.);
            self.key(Action::PlanBench, 127., 68., 16., 17.);
            self.key(Action::ClearTable, 145., 68., 13., 17.);
            self.key(Action::Sort, 160., 68., 13., 17.);
            self.key(Action::Reserve, 175., 68., 13., 17.);
            (107., 23., 2, 164., 31.)
        };
        for j in 0..side {
            for i in 0..side {
                let n = j * 3 + i;
                self.cell(
                    x + 20. * i as f32,
                    y + 20. * j as f32,
                    TABLE + n,
                    g.pack.grid[n],
                );
            }
        }
        let a = if large { 86. } else { 149. };
        let b = oy + 12.;
        let length = if large { 18. } else { 13. };
        let mut pigment = if g.pack.product().is_some() {
            VARNISH
        } else {
            0x898c88
        };
        for extra in [1., 0.] {
            if extra == 0. {
                pigment = if g.pack.product().is_some() {
                    VARNISH
                } else {
                    0x868985
                };
            }
            let c = if extra == 1. { SHINE } else { pigment };
            self.ink(a, b - 1. + extra, length - 3., 3., c);
            for i in 0..5 {
                self.ink(
                    a + length - 5. + i as f32,
                    b - 4. + i as f32 + extra,
                    1.,
                    9. - 2. * i as f32,
                    c,
                );
            }
        }
        let r = self.l.r(ox, oy, 24., 24.);
        self.bevel(r, 0x505555, SHINE, 0x797f7f);
        let over = self.c.action(r, Action::TakeProduct);
        if let Some(id) = g.pack.product() {
            let p = &RECIPES[id];
            self.c
                .parcel(r.center(), Stack::new(p.product, p.count), self.l.u);
            if over {
                self.hover(
                    r,
                    p.product.name(),
                    if g.station(p.near) {
                        "Shift: batch to pack".to_owned()
                    } else {
                        format!("Near a {}", p.near.name())
                    },
                );
            }
            if g.pack.products().len() > 1 {
                self.key(Action::CycleOutput, ox + 6., oy + 24., 12., 10.);
            }
        }
        self.point(r, over);
    }
    fn storage(&self) {
        self.word(8., 10., "Coffer", FACE);
        self.word(8., 82., "Inventory", FACE);
        self.key(Action::Sort, 141., 6., 14., 13.);
        self.key(Action::Reserve, 158., 6., 14., 13.);
        let g = self.c.g;
        if let Some(bin) = g.locker.and_then(|k| g.lockers.get(&k)) {
            for (i, &item) in bin.iter().take(LOCKER).enumerate() {
                self.cell(
                    8. + (i % BELT) as f32 * 20.,
                    20. + (i / BELT) as f32 * 20.,
                    CAPACITY + i,
                    item,
                );
            }
        }
    }
    fn library(&self) {
        let g = self.c.g;
        let list = Game::palette();
        self.word(
            153.,
            26.,
            &format!("{}/{}", g.page + 1, list.len().div_ceil(28)),
            FACE,
        );
        self.key(Action::Inventory, 154., 7., 17., 13.);
        self.key(Action::Turn(-1), 152., 39., 17., 17.);
        self.key(Action::Turn(1), 171., 39., 17., 17.);
        self.key(Action::Sort, 152., 60., 17., 17.);
        self.key(Action::Reserve, 171., 60., 17., 17.);
        for (i, &k) in list.iter().skip(28 * g.page).take(28).enumerate() {
            let r = self.l.r(
                8. + (i % 7) as f32 * 20.,
                7. + (i / 7) as f32 * 20.,
                20.,
                20.,
            );
            self.bevel(r, 0x56595a, SHINE, HOLLOW);
            let over = self.c.action(r, Action::Get(k));
            self.c.cut(r.shrink(self.l.u), k, C::WHITE);
            self.point(r, over);
            if over {
                self.hover(r, k.name(), "");
            }
        }
    }
    fn book(&self) {
        let g = self.c.g;
        let x = -FLAP;
        self.shell(x, FLAP - 4., HEIGHT);
        for y in [30., 148.] {
            self.ink(-8., y, 12., 7., 0x4b3935);
            self.ink(-7., y + 1., 10., 5., 0xbf803e);
            self.ink(-7., y + 1., 10., 1., 0xffdf8f);
        }
        self.word(x + 9., 9., "Recipes", FACE);
        let count = format!("{}/{}", g.page + 1, RECIPES.len().div_ceil(6));
        self.word(x + 126. - inlay::len(&count), 9., &count, FACE);
        for (n, (id, p)) in RECIPES
            .iter()
            .enumerate()
            .skip(g.page * 6)
            .take(6)
            .enumerate()
        {
            let y = 20. + 23. * n as f32;
            let r = self.l.r(x + 8., y, 120., 22.);
            let active = self.c.action(r, Action::Craft(id));
            let (enabled, status) = g.pattern_label(id);
            self.bevel(
                r,
                SHINE,
                DARKEN,
                if active {
                    0x99d1bd
                } else if enabled {
                    0xb6d5bd
                } else {
                    0xb4b5b1
                },
            );
            self.c.parcel(
                self.l.at(x + 19., y + 11.),
                Stack::new(p.product, p.count),
                self.l.u,
            );
            let name = p.product.name();
            let size = if inlay::len(name) > 95. { 0.87 } else { 1. };
            self.c
                .lettering(self.l.at(x + 31., y + 3.), name, size * self.l.u, rgb(FACE));
            let mut dx = x + 31.;
            for &(k, n) in p.parts {
                self.c.cut(self.l.r(dx, y + 11., 10., 10.), k, C::WHITE);
                self.word(
                    dx + 11.,
                    y + 12.,
                    &n.to_string(),
                    if g.pack.count(k) >= n {
                        VARNISH
                    } else {
                        0x7d3333
                    },
                );
                dx += 21.;
            }
            if !status.is_empty() && status.len() < 7 && dx <= x + 124. - inlay::len(status) {
                self.word(
                    x + 124. - inlay::len(status),
                    y + 12.,
                    status,
                    if enabled { VARNISH } else { 0x6a4341 },
                );
            }
            if active {
                let line = if !g.station(p.near) {
                    format!("Needs a nearby {}", p.near.name())
                } else if !g.kit.large() && crate::worktable::personal(p).is_none() {
                    "Quick order or use a bench".into()
                } else {
                    "Left: order   Right: stage".into()
                };
                self.hover(r, p.product.name(), line);
            }
        }
        self.key(Action::Turn(-1), x + 8., 160., 21., 15.);
        self.key(Action::Turn(1), x + 107., 160., 21., 15.);
        self.word(x + 41., 164., "Shift: max", FACE);
    }
}
impl Canvas<'_> {
    pub(super) fn inventory(&self) {
        let l = Layout::new(self.g, self.mid, self.p.ctx().pixels_per_point());
        let chest = Chest {
            c: self,
            l,
            inspect: RefCell::new(None),
        };
        self.flat(
            rect(0., 0., self.mid.x * 2., self.mid.y * 2.),
            C::from_rgba_unmultiplied(6, 11, 18, 123),
        );
        chest.cast_area();
        chest.shell(0., WIDTH, l.height);
        chest.title_keys();
        match self.g.pane {
            Pane::Pack => chest.table(),
            Pane::Storage => chest.storage(),
            Pane::Index => chest.library(),
            _ => unreachable!(),
        }
        chest.pocket_rows();
        if book(self.g) {
            chest.book();
        }
        chest.hints();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pack::CELLS, terrain::SEED};
    use winit::keyboard::KeyCode::*;
    struct Window {
        j: Journal,
        ctx: egui::Context,
        size: [u32; 2],
        factor: f32,
    }
    impl Window {
        fn draw(&mut self, g: &mut Game) {
            self.j
                .draw(&self.ctx, g, self.size)
                .drop_without_applying_deltas();
            for &(r, a) in &self.j.hits {
                let inside = rect(0., 0., self.j.size[0], self.j.size[1]);
                assert!(
                    inside.expand(0.001).contains_rect(r),
                    "{:?} {a:?}: {r:?}",
                    self.size
                );
                assert_eq!(
                    self.j
                        .hits
                        .iter()
                        .filter(|(cell, _)| cell.contains(r.center()))
                        .count(),
                    1,
                    "Overlap for {a:?}"
                );
            }
        }
        // Physical oracle, independent of production layout and lookup. A
        // change to either the rendered geometry or the hit map can fail it.
        fn click(&mut self, g: &mut Game, (x, y): (f32, f32), want: Action, right: bool) {
            self.draw(g);
            let extra = if g.kit.book { 70. } else { 0. };
            let roll = if g.kit.reserve { 12. } else { 0. };
            self.j.pointer = [
                self.size[0] as f32 * 0.5 + (x - 98. + extra) * self.factor,
                self.size[1] as f32 * 0.5 + (y - 91. - roll) * self.factor,
            ];
            g.hover = self.j.hit();
            g.nav = None;
            assert_eq!(g.hover, want, "{:?} at ({x},{y})", self.size);
            g.click(!right, true);
            g.click(!right, false);
        }
    }

    #[test]
    fn changing_the_wells_retires_only_the_obsolete_output_warning() {
        for (size, factor) in [([640, 380], 1.), ([1024, 640], 3.)] {
            let mut w = Window {
                size,
                factor,
                j: Journal::default(),
                ctx: Default::default(),
            };
            let mut g = Game::new(SEED, false);
            g.pack.slots[9] = Stack::new(Boards, 4);
            g.open(Pane::Pack);
            w.click(&mut g, (176., 43.), Action::TakeProduct, true);
            assert!(g.notice > 0. && g.toast == "No matching pattern.");
            w.click(&mut g, (18., 101.), Action::Slot(9), false);
            for (i, j) in [0, 1, 3, 4].into_iter().enumerate() {
                g.hover = Action::Slot(TABLE + j);
                if i == 0 {
                    g.click(false, true);
                } else {
                    g.sweep_brush();
                }
                w.draw(&mut g);
                if i < 3 {
                    assert!(g.notice > 0. && g.pack.product().is_none());
                }
            }
            g.click(false, false);
            assert_eq!(g.pack.product(), Some(crate::wardrobe::WORKBENCH));
            assert!(g.pack.hand.empty() && g.toast.is_empty() && g.notice == 0.);
            g.tip("Check your materials and free space.");
            w.draw(&mut g);
            assert!(g.notice > 0.);
            g.clear_worktable();
            assert_eq!(g.pack.count(Boards), 4);
        }
    }
    #[test]
    fn personal_bench_coffer_and_roll_are_real_at_every_scale() {
        for (size, factor) in [
            ([600, 350], 1.),
            ([1024, 640], 3.),
            ([1280, 720], 3.),
            ([1920, 1080], 4.),
            ([3456, 2234], 9.),
            ([5120, 1440], 6.),
        ] {
            let mut w = Window {
                size,
                factor,
                j: Journal::default(),
                ctx: Default::default(),
            };
            let mut g = Game::new(SEED, false);
            g.pack.slots[9] = Stack::new(Cedar, 5);
            g.open(Pane::Pack);
            w.click(&mut g, (18., 101.), Action::Slot(9), true);
            assert_eq!(g.pack.hand.n, 3);
            assert_eq!(
                w.j.hits
                    .iter()
                    .filter(
                        |(_, a)| matches!(*a,Action::Slot(i) if (TABLE..TABLE+CELLS).contains(&i))
                    )
                    .count(),
                4
            );
            assert!(!w.j.hits.iter().any(|(_, a)| matches!(*a, Action::Craft(_))));
            w.click(&mut g, (137., 53.), Action::Slot(TABLE + 4), true);
            assert_eq!(g.pack.hand.n, 2);
            assert_eq!(g.pack.product(), Some(0));
            let before = g.pack.clone();
            w.click(&mut g, (176., 43.), Action::TakeProduct, false);
            assert_eq!(
                (g.pack.slots.clone(), g.pack.hand, g.pack.grid),
                (before.slots, before.hand, before.grid)
            );
            w.click(&mut g, (178., 141.), Action::Slot(SPARE - 1), false);
            w.click(&mut g, (176., 43.), Action::TakeProduct, false);
            assert_eq!(g.pack.hand, Stack::new(Boards, 4));
            w.click(&mut g, (178., 165.), Action::Slot(8), false);
            w.click(&mut g, (116., 76.), Action::Book, false);
            w.click(&mut g, (-72., 31.), Action::Craft(0), true);
            assert_eq!(g.pack.product(), Some(0));
            w.click(&mut g, (151., 76.), Action::ClearTable, false);
            w.click(&mut g, (116., 76.), Action::Book, false);
            assert_eq!(g.pack.count(Cedar), 4);
            assert_eq!(g.pack.count(Boards), 4);
            w.click(&mut g, (135., 76.), Action::PlanBench, false);
            assert_eq!(g.pack.product(), Some(crate::wardrobe::WORKBENCH));
            w.click(&mut g, (151., 76.), Action::ClearTable, false);
            w.click(&mut g, (181., 76.), Action::Reserve, false);
            w.click(&mut g, (178., 190.), Action::Slot(CAPACITY - 1), false);
            g.open(Pane::Play);
            g.open(Pane::Pack);
            g.kit.surface = Bench;
            w.click(&mut g, (73., 73.), Action::Slot(TABLE + 8), false);
            assert_eq!(
                w.j.hits
                    .iter()
                    .filter(
                        |(_, a)| matches!(*a,Action::Slot(i) if (TABLE..TABLE+CELLS).contains(&i))
                    )
                    .count(),
                9
            );
            g.open(Pane::Play);
            let boards = g.pack.slots.iter().position(|s| s.kind == Boards).unwrap();
            g.pack.slots.swap(boards, 8);
            g.press(Digit9, true);
            g.press(Digit9, false);
            assert_eq!(g.pack.active(), Stack::new(Boards, 4));
            let key = g.site(glam::ivec3(0, 16, 3));
            g.lockers.insert(key, vec![Stack::default(); LOCKER]);
            g.locker = Some(key);
            g.open(Pane::Storage);
            w.click(&mut g, (178., 165.), Action::Slot(8), true);
            w.click(&mut g, (178., 70.), Action::Slot(CAPACITY + 26), false);
            assert_eq!(g.lockers[&key][26], Stack::new(Boards, 2));
            assert_eq!(g.pack.count(Boards), 2);
            assert!(g.pack.hand.empty());
            g.open(Pane::Play);
            g.creative = true;
            g.open(Pane::Index);
            w.draw(&mut g);
        }
    }
}
