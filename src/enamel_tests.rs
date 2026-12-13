//! Make a missed single-pixel control fail even when the hit target still
//! works. These observations are from the actual GPU texture, not an egui
//! object, a re-drawn icon or a list of input rectangles.
use super::*;
use crate::{client::Client, pack::TABLE, recipes::Command, render, sim::STEP};
use anyhow::Result;
use glam::{ivec3, vec3};
use std::path::{Path, PathBuf};
use winit::{
    event::MouseButton::{self, Left, Right},
    keyboard::KeyCode::{self, *},
};

struct Plate {
    size: [u32; 2],
    p: u32,
    data: Vec<u8>,
}
impl Plate {
    fn capture(c: &mut Client, p: u32, folder: Option<&Path>, tag: &str) -> Result<Self> {
        let target = c.r.picture();
        c.draw(&target.create_view(&Default::default()));
        let data = c.r.pixels(&target)?;
        let size = c.r.native;
        if let Some(dir) = folder {
            render::png(&dir.join(format!("{tag}.png")), size[0], size[1], &data)?;
        }
        Ok(Self { size, p, data })
    }
    fn count(&self, x: u32, y: u32, w: u32, h: u32, colour: u32) -> u32 {
        let [width, height] = self.size;
        assert!(x + w * self.p <= width && y + h * self.p <= height);
        let mut n = 0;
        for row in y..y + h * self.p {
            for col in x..x + w * self.p {
                let a = ((row * width + col) * 4) as usize;
                if self.data[a..a + 3] == colour.to_be_bytes()[1..] {
                    n += 1;
                }
            }
        }
        n
    }
    // Literal dimensions in the design grid, not obtained from the game.
    fn corner(&self, x: u32, y: u32) -> (u32, u32) {
        (
            self.size[0].div_ceil(2) - 98 * self.p + x * self.p,
            self.size[1].div_ceil(2) - 91 * self.p + y * self.p,
        )
    }
    fn hit(&self, c: &mut Client, at: (u32, u32), action: Action) {
        let (x, y) = self.corner(at.0, at.1);
        c.pointer(x as f32 + 0.5, y as f32 + 0.5);
        assert_eq!(c.g.hover, action, "{:?} at {at:?}", self.size);
    }
    fn click(&self, c: &mut Client, at: (u32, u32), action: Action) {
        self.hit(c, at, action);
        click(c, Left);
    }
    fn key(&self, c: &mut Client, at: [u32; 4], action: Action) -> u32 {
        let [x, y, w, h] = at;
        for i in [x, x + w - 1] {
            for j in [y, y + h - 1] {
                self.hit(c, (i, j), action);
            }
        }
        self.hit(c, (x + w / 2, y + h / 2), action);
        let (left, top) = self.corner(x + 1, y + 1);
        self.count(left, top, w - 2, h - 2, 0x373a43)
    }
}
fn tap(c: &mut Client, k: KeyCode) {
    c.physical_key(k, true);
    c.physical_key(k, false);
    c.update(STEP);
}
fn click(c: &mut Client, b: MouseButton) {
    c.button(b, true);
    c.button(b, false);
}
fn place_open(c: &mut Client, k: Kind, x: i32) {
    let pos = ivec3(x, 16, 3);
    c.advance_hits();
    assert_eq!(c.g.pane, Pane::Play);
    assert_eq!(c.g.pack.active().kind, k);
    c.g.player.face(pos.as_vec3() + vec3(0.5, -0.01, 0.5));
    c.g.aim();
    let ray = c.g.focus.unwrap();
    assert_eq!(ray.p + ray.normal, pos);
    click(c, Right);
    assert_eq!(c.g.world.get(pos), k);
    assert!(c.g.pack.active().empty());
    c.g.player.face(pos.as_vec3() + vec3(0.5, 0.5, 0.5));
    c.g.aim();
    assert_eq!(c.g.focus.unwrap().p, pos);
    click(c, Right);
    assert!(c.g.in_kit());
}

#[test]
#[ignore = "offscreen GPU readback of personal, bench, storage and belt at 1x to 4x"]
fn native_ink_and_pointer_agree() -> Result<()> {
    let root = std::env::var_os("CAIRNCURRENT_ENAMEL_DIR").map(PathBuf::from);
    if let Some(out) = &root {
        std::fs::create_dir(out)?;
    }
    let mut faults = Vec::new();
    for (width, height, p) in [
        (640, 380, 1),
        (600, 350, 1),
        (800, 480, 2),
        (1024, 640, 3),
        (1280, 720, 3),
        (1920, 1080, 4),
    ] {
        let dir = root.as_ref().map(|base| base.join(format!("kit-{width}")));
        if let Some(folder) = &dir {
            std::fs::create_dir(folder)?;
        }
        let c = &mut crate::proof::memory(width, height)?;
        if let Some(folder) = &dir {
            Plate::capture(c, p, Some(folder), "title")?;
        }
        tap(c, Enter);
        assert_eq!(c.g.pane, Pane::Play);
        let world = Plate::capture(c, p, dir.as_deref(), "world")?;
        let (x, y) = (width / 2 - 91 * p, height - 35 * p);
        let hunger = x + 173 * p;
        let mut checks = vec![
            ("life outline", world.count(x, y, 9, 8, 0x161e23), 20),
            ("life glints", world.count(x, y, 9, 8, 0xffb69b), 2),
            ("loaf outline", world.count(hunger, y, 9, 8, 0x161e23), 25),
            ("loaf glints", world.count(hunger, y, 9, 8, 0xffeb9a), 3),
        ];
        // Stock the demonstration once. Use actual paid placements below.
        for (i, k, n) in [(0, Bench, 1), (1, Store, 1), (9, Cedar, 1), (10, Amber, 12)] {
            c.g.pack.slots[i] = Stack::new(k, n);
        }
        tap(c, KeyE);
        let find = Action::Atlas(Command::Open);
        for large in [false, true] {
            let tag = if large { "bench" } else { "personal" };
            if large {
                tap(c, Digit1);
                place_open(c, Bench, 0);
            }
            assert_eq!(c.g.pane, Pane::Pack);
            assert_eq!(c.g.kit.large(), large);
            c.pointer(0., 0.);
            let plate = Plate::capture(c, p, dir.as_deref(), tag)?;
            let (qx, qy) = plate.corner(if large { 13 } else { 107 }, 10);
            let ink = plate.count(qx, qy, if large { 100 } else { 51 }, 7, 0x373a43);
            checks.push(("heading", ink, if large { 149 } else { 91 }));
            let (ax, ay) = if large {
                plate.corner(86, 48)
            } else {
                plate.corner(149, 39)
            };
            checks.push((
                "arrow",
                plate.count(ax, ay, if large { 18 } else { 13 }, 9, 0x868985),
                if large { 64 } else { 49 },
            ));
            // A hint must stay outside the entire row, including when
            // there is not enough room above it on the three-pixel layout.
            for (dx, action, col, cells, name) in [
                (165, find, 176, 16, "over-search"),
                (181, Action::Resume, 160, 34, "over-close"),
            ] {
                plate.hit(c, (dx, 13), action);
                let label = Plate::capture(c, p, dir.as_deref(), &format!("{tag}-{name}"))?;
                let (px, py) = label.corner(col, 8);
                checks.push((
                    "neighboring control",
                    label.count(px, py, 11, 11, 0x373a43),
                    cells,
                ));
            }
            c.pointer(0., 0.);
            if !large {
                let (bx, by) = plate.corner(108, 68);
                checks.push(("book", plate.count(bx, by, 17, 17, 0xffedb0), 9));
                tap(c, Tab);
                assert_eq!(c.g.nav, Some(Action::Slot(9)));
                tap(c, ArrowRight);
                assert_eq!(c.g.nav, Some(Action::Slot(10)));
                let focus = Plate::capture(c, p, dir.as_deref(), "focus")?;
                let (sx, sy) = plate.corner(28, 91);
                checks.push(("focus", focus.count(sx, sy, 20, 20, 0x184d49), 76));
                // Swap the highlighted stack out and back with a belt key.
                for n in [12, 0] {
                    tap(c, Digit7);
                    assert_eq!(c.g.pack.slots[6].n, n);
                    assert_eq!(c.g.pack.count(Amber), 12);
                }
                c.pointer(2., 2.);
            }
            let clear = if large {
                [170, 32, 18, 17]
            } else {
                [145, 68, 13, 17]
            };
            checks.push(("search", plate.key(c, [159, 7, 13, 13], find), 34));
            checks.push(("close", plate.key(c, [175, 7, 13, 13], Action::Resume), 16));
            checks.push(("return", plate.key(c, clear, Action::ClearTable), 28));
            // A real slot -> recipe well -> return gesture. Always find the
            // original log as the return can pack it into a free belt cell.
            let i = c.g.pack.slots.iter().position(|s| s.kind == Cedar).unwrap();
            let from = if i < 9 {
                (18 + 20 * i as u32, 165)
            } else {
                assert_eq!(i, 9);
                (18, 101)
            };
            plate.click(c, from, Action::Slot(i));
            plate.click(c, (if large { 33 } else { 117 }, 33), Action::Slot(TABLE));
            assert_eq!(c.g.pack.grid[0], Stack::new(Cedar, 1));
            plate.click(c, (clear[0] + 5, clear[1] + 6), Action::ClearTable);
            assert!(c.g.pack.grid.iter().all(|s| s.empty()) && c.g.pack.hand.empty());
            assert_eq!(c.g.pack.count(Cedar), 1);
            filled(c, &plate, dir.as_deref(), large)?;
            plate.click(c, (165, 13), find);
            assert_eq!(c.g.pane, Pane::Atlas);
            tap(c, Escape);
            assert_eq!(c.g.pane, Pane::Pack);
            assert_eq!(c.g.kit.large(), large);
            if c.g.kit.book {
                tap(c, KeyT);
            }
            c.advance_hits();
            plate.click(c, (181, 13), Action::Resume);
            assert_eq!(c.g.pane, Pane::Play);
        }
        tap(c, Digit2);
        place_open(c, Store, 1);
        assert_eq!(c.g.pane, Pane::Storage);
        c.pointer(0., 0.);
        let coffer = Plate::capture(c, p, dir.as_deref(), "coffer")?;
        checks.push((
            "coffer close",
            coffer.key(c, [175, 7, 13, 13], Action::Resume),
            16,
        ));
        for (y, expected) in [(10, 70), (82, 104)] {
            let (x, y) = coffer.corner(8, y);
            checks.push(("coffer text", coffer.count(x, y, 52, 7, 0x373a43), expected));
        }
        let (x, y) = coffer.corner(158, 6);
        checks.push(("coffer strap", coffer.count(x, y, 14, 13, 0x603e35), 4));
        // Here the left key is a roll, not a search field.
        coffer.key(c, [158, 6, 14, 13], Action::Reserve);
        coffer.click(c, (38, 101), Action::Slot(10));
        coffer.click(c, (178, 70), Action::Slot(CAPACITY + 26));
        assert_eq!(c.g.lockers[&c.g.locker.unwrap()][26], Stack::new(Amber, 12));
        coffer.click(c, (181, 13), Action::Resume);
        assert_eq!(c.g.pane, Pane::Play);
        c.advance_hits();
        // Keep the new shortcut and its keyboard equivalent on the real
        // client path. The rendered container remains the target after close.
        c.g.pack.slots[CAPACITY - 1] = Stack::new(Store, 6);
        c.g.pack.slots[15] = Stack::new(Store, 3);
        assert!(c.g.focus.is_some_and(|h| h.k == Store));
        click(c, MouseButton::Middle);
        assert_eq!(c.g.pack.active(), Stack::new(Store, 3));
        assert!(c.g.pack.slots[15].empty());
        c.physical_key(ShiftLeft, true);
        tap(c, KeyU);
        c.physical_key(ShiftLeft, false);
        assert_eq!(c.g.pack.active(), Stack::new(Store, 9));
        assert!(c.g.pack.slots[CAPACITY - 1].empty());
        assert_eq!(c.g.pack.count(Store), 9);
        assert_eq!(c.g.world.get(ivec3(1, 16, 3)), Store);
        assert_eq!(c.g.pane, Pane::Play);
        println!("{width}x{height}, {p} px per unit: {checks:?}");
        for (kind, actual, cells) in checks {
            if actual != cells * p * p {
                faults.push((width, kind, actual, cells * p * p));
            }
        }
    }
    assert!(faults.is_empty(), "lost pixel coverage: {faults:?}");
    Ok(())
}

// In an earlier build the funded arrow lost 39/64 ink cells as soon as the
// pointer reached the lower Timber well. Exercise the real painted regions
// and transfer actions, not a reconstruction of the tooltip rectangles.
fn filled(c: &mut Client, plate: &Plate, dir: Option<&Path>, large: bool) -> Result<()> {
    let name = if large { "pick" } else { "table" };
    let rows: &[(usize, u32, u32)] = if large {
        &[
            (0, 33, 33),
            (1, 53, 33),
            (2, 73, 33),
            (4, 53, 53),
            (7, 53, 73),
        ]
    } else {
        &[(0, 117, 33), (1, 137, 33), (3, 117, 53), (4, 137, 53)]
    };
    let expected = if large { Pick } else { Bench };
    // Two small fixture stacks, one paid block placement already made.
    let timber = if large { 12 } else { 14 };
    assert!(c.g.pack.slots[timber].empty());
    if large {
        assert!(c.g.pack.slots[11].empty());
        c.g.pack.slots[11] = Stack::new(Limestone, 3);
        c.g.pack.slots[timber] = Stack::new(Boards, 2);
    } else {
        c.g.pack.slots[timber] = Stack::new(Boards, 4);
    }
    let mut was = None;
    for &(n, x, y) in rows {
        let (i, k) = if large && n < 3 {
            (11, Limestone)
        } else {
            (timber, Boards)
        };
        if was != Some(i) {
            assert!(c.g.pack.hand.empty());
            plate.click(c, (18 + 20 * (i - 9) as u32, 101), Action::Slot(i));
            was = Some(i);
        }
        plate.hit(c, (x, y), Action::Slot(TABLE + n));
        click(c, Right);
        assert_eq!(c.g.pack.grid[n], Stack::new(k, 1));
    }
    assert!(c.g.pack.hand.empty());
    assert_eq!(
        c.g.pack.product().map(|n| RECIPES[n].product),
        Some(expected)
    );
    c.pointer(0., 0.);
    let p = plate.p;
    let ready = Plate::capture(c, p, dir, &format!("{name}-ready"))?;
    let (a, b, w, ox, oy, cells) = if large {
        (86, 48, 18, 108, 40, 64)
    } else {
        (149, 39, 13, 164, 31, 49)
    };
    let (ax, ay) = plate.corner(a, b);
    let (fx, fy) = plate.corner(ox, oy);
    assert_eq!(ready.count(ax, ay, w, 9, 0x285e5a), cells * p * p);
    for &(n, x, y) in rows {
        plate.hit(c, (x, y), Action::Slot(TABLE + n));
        let labeled = Plate::capture(c, p, dir, &format!("{name}-part-{n}"))?;
        assert_eq!(
            labeled.count(ax, ay, w, 9, 0x285e5a),
            cells * p * p,
            "{name} well {n} at {:?}",
            ready.size
        );
        let mut label_ink = 0;
        for row in fy..fy + 24 * p {
            let at = ((row * ready.size[0] + fx) * 4) as usize;
            let out = at..at + (96 * p) as usize;
            assert_eq!(
                ready.data[out.clone()],
                labeled.data[out],
                "{name} well {n} result row {row}"
            );
        }
        for (u, s) in labeled
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(ready.data.as_chunks::<4>().0)
        {
            label_ink += u32::from(u != s && u[..3] == [0xff, 0xf8, 0xdd]);
        }
        assert!(label_ink > 30 * p * p, "hint missing above {name} well {n}");
    }
    plate.hit(c, (ox + 12, oy + 12), Action::TakeProduct);
    let out = Plate::capture(c, p, dir, &format!("{name}-take"))?;
    assert_eq!(out.count(ax, ay, w, 9, 0x285e5a), cells * p * p);
    click(c, Left);
    assert_eq!(c.g.pack.hand, Stack::new(expected, 1));
    assert!(c.g.pack.grid.iter().all(|s| s.empty()));
    plate.click(
        c,
        (18 + 20 * (timber - 9) as u32, 101),
        Action::Slot(timber),
    );
    assert_eq!(c.g.pack.slots[timber], Stack::new(expected, 1));
    Ok(())
}
