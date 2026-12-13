//! Searchable illustrated order book. Coordinates are journal points in every
//! display mode; both desktop pointer and scripted checks consume these hits.
use super::*;
use crate::recipes::{
    Command as Cmd, Path as Plan, ROWS, Scope, alternatives, field_source, station_title,
};
use Action::Atlas as Act;

impl Canvas<'_> {
    fn book_line(&self, x: f32, y: f32, width: f32, s: &str, size: f32, c: C) {
        let font = FontId::proportional(size);
        let mut line = s.to_owned();
        let mut original = true;
        loop {
            let text = if original {
                line.clone()
            } else {
                format!("{line}…")
            };
            let galley = self.p.layout_no_wrap(text, font.clone(), c);
            if galley.size().x < width || line.is_empty() {
                self.p.galley(pt(x, y - galley.size().y * 0.5), galley, c);
                break;
            }
            line.pop();
            original = false;
        }
    }
    pub(super) fn provision_card(&self) {
        let g = self.g;
        let Some(id) = g.atlas.pin.map(usize::from) else {
            return;
        };
        if g.stats || g.log.aboard {
            return;
        }
        let product = &RECIPES[id];
        let good = g.can_make(id);
        let accent = if good { JADE } else { AMBER };
        let x = 21.;
        let y = if g.prefs.hints && g.intro > 0. {
            123.
        } else {
            22.
        };
        let area = rect(x, y, 228., 65. + product.parts.len() as f32 * 22.);
        self.fill(area, alpha(DARK, 215));
        self.fill(rect(x, y, 3., area.height()), accent);
        self.icon(pt(x + 23., y + 26.), product.product, 15.);
        self.mono(
            x + 46.,
            y + 15.,
            A::LEFT_CENTER,
            if good {
                "READY   /   L"
            } else {
                "PINNED   /   L"
            },
            10.7,
            accent,
        );
        self.text(
            x + 46.,
            y + 33.,
            A::LEFT_CENTER,
            product.product.name(),
            15.,
            PAPER,
        );
        for (i, &(k, n)) in product.parts.iter().enumerate() {
            let row = y + 57. + i as f32 * 22.;
            let have = g.pack.count(k);
            self.icon(pt(x + 20., row), k, 8.);
            self.text(x + 37., row, A::LEFT_CENTER, k.name(), 13.2, PALE);
            self.mono(
                x + 214.,
                row,
                A::RIGHT_CENTER,
                format!("{have}/{n}"),
                12.,
                if have >= n { JADE } else { AMBER },
            );
        }
        let status = if product.near == Air {
            "By hand"
        } else if g.station(product.near) {
            "Station nearby"
        } else {
            "Station needed"
        };
        self.mono(
            x + 14.,
            area.bottom() - 11.,
            A::LEFT_CENTER,
            status,
            10.6,
            MUTED,
        );
        if product.near != Air {
            self.text(
                x + 214.,
                area.bottom() - 11.,
                A::RIGHT_CENTER,
                product.near.name(),
                12.,
                PALE,
            );
        }
    }
    pub(super) fn provisioner(&self) {
        let g = self.g;
        let book = &g.atlas;
        let rows = g.atlas_rows();
        let chosen = book.selected(&rows);
        let page = book.index(&rows) / ROWS;
        let pages = rows.len().div_ceil(ROWS).max(1);
        let r = box_at(self.mid, 906., 522.);
        self.shade();
        self.panel(r);
        let x = r.left() + 22.;
        let y = r.top() + 20.;
        let a = x + 357.;
        let end = r.right() - 22.;
        let width = end - a;
        self.line(
            pt(x + 337., y),
            pt(x + 337., y + 481.),
            1.,
            alpha(MUTED, 61),
        );
        self.crest(pt(x + 15., y + 16.), 13., AMBER);
        self.text(x + 43., y + 15., A::LEFT_CENTER, "Recipe atlas", 24., PAPER);
        self.mono(
            x + 317.,
            y + 15.,
            A::RIGHT_CENTER,
            format!("{:02} / {:02}", rows.len(), RECIPES.len()),
            12.,
            MUTED,
        );
        let query = rect(x, y + 43., 276., 35.);
        let focus = self.action(query, Act(Cmd::Search)) || book.editing;
        self.fill(query, DARK);
        self.outline(query, if focus { AMBER } else { alpha(MUTED, 82) });
        let c = query.center();
        self.p.circle_stroke(
            pt(x + 16., c.y - 2.),
            5.3,
            (1.6, if focus { AMBER } else { MUTED }),
        );
        self.line(
            pt(x + 20., c.y + 2.),
            pt(x + 25., c.y + 7.),
            1.8,
            if focus { AMBER } else { MUTED },
        );
        let q = book.query();
        let text = if book.editing {
            format!("{q}|")
        } else if let Some(item) = book.linked() {
            format!("Using: {}", item.name())
        } else if q.is_empty() {
            "Find item, ingredient or #    F".into()
        } else {
            q.to_owned()
        };
        self.book_line(
            x + 34.,
            c.y,
            234.,
            &text,
            14.,
            if focus || !q.is_empty() || book.linked().is_some() {
                PAPER
            } else {
                MUTED
            },
        );
        self.button(
            rect(x + 282., y + 43., 35., 35.),
            Act(Cmd::Clear),
            "×",
            false,
        );
        for (i, tab) in Scope::TABS.into_iter().enumerate() {
            let l = [0., 42., 109., 170., 225., 317.];
            let hit = rect(x + l[i], y + 86., l[i + 1] - l[i] - 3., 27.);
            let active = book.scope() == tab;
            let hover = self.action(hit, Act(Cmd::Section(tab)));
            if hover || active {
                self.fill(hit, if active { rgb(0x2a5451) } else { SOOT });
            }
            self.text(
                hit.center().x,
                hit.center().y,
                A::CENTER_CENTER,
                tab.label(),
                13.6,
                if active { JADE } else { PALE },
            );
            if active {
                self.line(hit.left_bottom(), hit.right_bottom(), 1.5, JADE);
            }
        }
        for (row, &id) in rows.iter().skip(ROWS * page).take(ROWS).enumerate() {
            let recipe = &RECIPES[id];
            let b = rect(x, y + 122. + row as f32 * 39., 317., 36.);
            let here = Some(id) == chosen;
            let hover = self.action(b, Act(Cmd::Select(id)));
            self.fill(
                b,
                if here {
                    rgb(0x345957)
                } else if hover {
                    SOOT
                } else {
                    DARK
                },
            );
            if here || hover {
                self.outline(b, if here { AMBER } else { PALE });
            }
            let yc = b.center().y;
            self.icon(pt(x + 20., yc), recipe.product, 12.7);
            self.book_line(
                x + 41.,
                yc,
                170.,
                recipe.product.name(),
                15.,
                if here || hover { PAPER } else { PALE },
            );
            self.mono(
                x + 225.,
                yc,
                A::RIGHT_CENTER,
                format!("×{}", recipe.count),
                11.5,
                MUTED,
            );
            if book.pin == Some(id as u16) {
                self.poly(&diamond(pt(x + 243., yc), 4.), AMBER);
            }
            self.mono(
                x + 305.,
                yc,
                A::RIGHT_CENTER,
                format!("#{:02}", id + 1),
                12.,
                if g.can_make(id) { JADE } else { MUTED },
            );
        }
        self.button(rect(x, y + 444., 57., 32.), Act(Cmd::Turn(-1)), "<", false);
        self.button(
            rect(x + 260., y + 444., 57., 32.),
            Act(Cmd::Turn(1)),
            ">",
            false,
        );
        self.mono(
            x + 158.,
            y + 460.,
            A::CENTER_CENTER,
            format!("PAGE  {} / {}", page + 1, pages),
            12.,
            PALE,
        );
        self.mono(
            a,
            y + 16.,
            A::LEFT_CENTER,
            "THE PROVISIONER     /     06",
            11.6,
            AMBER,
        );
        if book.has_history() {
            self.button(
                rect(end - 196., y, 83., 31.),
                Act(Cmd::Previous),
                "<  Back",
                false,
            );
        }
        self.button(
            rect(end - 106., y, 106., 31.),
            Act(Cmd::Close),
            if book.opened_from_kit() {
                "L  Field kit"
            } else {
                "L  Close"
            },
            false,
        );
        let Some(id) = chosen else {
            self.crest(pt(a + width * 0.5, y + 148.), 37., alpha(AMBER, 185));
            self.text(
                a + width * 0.5,
                y + 226.,
                A::CENTER_CENTER,
                "No matching recipes",
                23.,
                PAPER,
            );
            self.text(
                a + width * 0.5,
                y + 258.,
                A::CENTER_CENTER,
                "Clear the search or switch sections with Tab.",
                15.,
                PALE,
            );
            self.button(
                rect(a + width * 0.5 - 74., y + 298., 148., 34.),
                Act(Cmd::Section(Scope::All)),
                "All sections",
                false,
            );
            self.atlas_footer(a, y, end);
            return;
        };
        let r = &RECIPES[id];
        self.fill(rect(a, y + 45., width, 82.), DARK);
        self.icon(pt(a + 42., y + 85.), r.product, 29.3);
        self.mono(
            a + 88.,
            y + 63.,
            A::LEFT_CENTER,
            format!("PATTERN  {:02}    /    YIELD  ×{}", id + 1, r.count),
            11.5,
            AMBER,
        );
        self.text(
            a + 88.,
            y + 86.,
            A::LEFT_CENTER,
            r.product.name(),
            22.,
            PAPER,
        );
        self.book_line(a + 88., y + 111., width - 96., r.product.hint(), 13., PALE);
        let variants = alternatives(r.product);
        if variants.len() > 1 {
            let rank = variants.iter().position(|&i| i == id).unwrap_or(0) + 1;
            self.button(
                rect(end - 127., y + 56., 115., 34.),
                Act(Cmd::Alternate(id)),
                format!("A   {rank} / {}  >", variants.len()),
                false,
            );
        }
        self.mono(
            a,
            y + 150.,
            A::LEFT_CENTER,
            "FOR ONE BATCH     /     1   2   3  TO TRACE",
            11.,
            MUTED,
        );
        self.mono(end, y + 150., A::RIGHT_CENTER, "HELD / NEED", 11., MUTED);
        for (line, &(k, n)) in r.parts.iter().enumerate() {
            let row = rect(a, y + 165. + 45. * line as f32, width, 41.);
            let over = self.action(row, Act(Cmd::Follow(k)));
            self.fill(row, if over { rgb(0x385956) } else { SOOT });
            if over {
                self.outline(row, AMBER);
            }
            let hold = g.pack.count(k);
            let tint = if hold >= n { JADE } else { AMBER };
            let cy = row.center().y;
            self.mono(a + 14., cy, A::LEFT_CENTER, line + 1, 11.5, MUTED);
            self.icon(pt(a + 46., cy), k, 14.4);
            self.text(a + 73., cy - 7., A::LEFT_CENTER, k.name(), 14.6, PAPER);
            let route = match (field_source(k), alternatives(k).len()) {
                (Some(h), 0) => h.to_owned(),
                (Some(h), _) => format!("{h}  Or make  >"),
                (None, m) => format!(
                    "Trace source  ·  {m} {}   >",
                    if m == 1 { "recipe" } else { "recipes" }
                ),
            };
            self.book_line(
                a + 73.,
                cy + 9.,
                width - 170.,
                &route,
                12.,
                if over { PAPER } else { MUTED },
            );
            self.mono(
                end - 13.,
                cy - 3.,
                A::RIGHT_CENTER,
                format!("{hold} / {n}"),
                13.,
                tint,
            );
            self.fill(rect(end - 73., cy + 10., 60., 2.), DARK);
            self.fill(
                rect(end - 73., cy + 10., 60. * hold.min(n) as f32 / n as f32, 2.),
                tint,
            );
        }
        if r.parts.len() <= 2 {
            let destinations = crate::recipes::using(r.product).collect::<Vec<_>>();
            let row = rect(a, y + 256., width, 39.);
            let center = row.center().y;
            if !destinations.is_empty() {
                let hover = self.action(row, Act(Cmd::Uses));
                self.fill(row, if hover { rgb(0x305552) } else { DARK });
                self.mono(
                    a + 14.,
                    center,
                    A::LEFT_CENTER,
                    format!("U   USED IN {:02}    >", destinations.len()),
                    11.5,
                    if hover { PAPER } else { JADE },
                );
                for (i, &id) in destinations.iter().take(8).enumerate() {
                    self.icon(
                        pt(a + 191. + i as f32 * 36., center),
                        RECIPES[id].product,
                        11.8,
                    );
                }
                if destinations.len() > 8 {
                    self.mono(
                        end - 10.,
                        center,
                        A::RIGHT_CENTER,
                        format!("+{}", destinations.len() - 8),
                        11.5,
                        AMBER,
                    );
                }
            } else if r.product == Chute {
                for (i, k) in [Store, Chute, Hearth, Chute, Store].into_iter().enumerate() {
                    let at = pt(a + 18. + i as f32 * 34., center);
                    if i < 4 {
                        self.line(at, at + v(34., 0.), 1.8, JADE);
                    }
                    self.icon(at, k, 11.3);
                }
                self.mono(
                    a + 178.,
                    center - 7.,
                    A::LEFT_CENTER,
                    "BAKERY   /   J FOR PLANS",
                    10.9,
                    AMBER,
                );
                self.text(
                    a + 178.,
                    center + 9.,
                    A::LEFT_CENTER,
                    "Set intake to Sun cake. Pulse each line.",
                    12.8,
                    PALE,
                );
            } else {
                let held = g.pack.count(r.product);
                let use_case = if r.product.device() {
                    "J   WIRING GUIDE"
                } else if r.product.life() > 0 {
                    "TOOL"
                } else if r.product.placeable() {
                    "RMB   PLACE"
                } else {
                    "E   FIELD KIT"
                };
                let limit = if r.product.life() > 0 {
                    format!("LIFE  {}", r.product.life())
                } else {
                    format!("STACK  {}", r.product.stack())
                };
                self.mono(
                    a + 13.,
                    center,
                    A::LEFT_CENTER,
                    format!("{use_case}     /     {limit}     /     IN PACK  {held}"),
                    11.2,
                    MUTED,
                );
            }
        }
        let place = station_title(r.near);
        let station = g.station(r.near);
        if r.near != Air {
            self.button(
                rect(a, y + 306., 133., 32.),
                Act(Cmd::Follow(r.near)),
                format!("S   {place}  >"),
                false,
            );
            self.mono(
                a + 147.,
                y + 322.,
                A::LEFT_CENTER,
                if station { "IN REACH" } else { "NEEDED" },
                11.4,
                if station { JADE } else { AMBER },
            );
        } else {
            self.mono(a, y + 322., A::LEFT_CENTER, "CRAFT BY HAND", 12., JADE);
        }
        if let Some(pin) = book.pin
            && usize::from(pin) != id
        {
            let hit = rect(end - 209., y + 306., 209., 32.);
            let hover = self.action(hit, Act(Cmd::ShowPin));
            self.fill(hit, if hover { SOOT } else { DARK });
            self.book_line(
                hit.left() + 10.,
                hit.center().y,
                189.,
                &format!("B   Pinned: {}", RECIPES[pin as usize].product.name()),
                13.5,
                AMBER,
            );
        }
        let plan = Plan::for_one(g, id);
        let gaps = plan
            .gaps()
            .map(|(k, n)| format!("{n} {}", k.name()))
            .collect::<Vec<_>>();
        let ready = g.can_make(id);
        let (enough, state) = g.pattern_label(id);
        let hint = if !gaps.is_empty() {
            format!("Gather: {}", gaps.join("  ·  "))
        } else if let Some(&(parent, count)) = plan.orders.first()
            && parent != id
        {
            format!(
                "First make {} × {}   ·   #{}",
                count * RECIPES[parent].count,
                RECIPES[parent].product.name(),
                parent + 1
            )
        } else if !station {
            format!("Move within four paces of a {place}.")
        } else if ready {
            "Everything is here for one batch.".to_owned()
        } else if enough {
            "Free a kit slot to hold the output.".to_owned()
        } else {
            format!("Kiln: {state}. Close the book to continue firing.")
        };
        self.mono(
            a,
            y + 358.,
            A::LEFT_CENTER,
            "ONE ROUTE    /    STATIONS SEPARATE",
            10.8,
            MUTED,
        );
        self.book_line(
            a,
            y + 379.,
            width,
            &hint,
            14.5,
            if ready { JADE } else { PAPER },
        );
        self.button(
            rect(a, y + 401., 185., 36.),
            Act(Cmd::Pin(id)),
            if book.pin == Some(id as u16) {
                "P    Unpin"
            } else {
                "P    Pin to screen"
            },
            book.pin == Some(id as u16),
        );
        let action = if ready && r.near == Hearth && !g.creative {
            "Enter    Fire batch"
        } else if ready {
            "Enter    Make batch"
        } else {
            "Check requirements"
        };
        self.button(
            rect(a + 197., y + 401., width - 197., 36.),
            Act(Cmd::Make(id)),
            action,
            ready,
        );
        self.atlas_footer(a, y, end);
    }
    fn atlas_footer(&self, a: f32, y: f32, end: f32) {
        self.line(pt(a, y + 449.), pt(end, y + 449.), 1., alpha(MUTED, 57));
        let msg = if self.g.atlas.editing {
            "TYPE TO SEARCH   ·   DELETE  CLEAR   ·   ENTER  FINISH SEARCH"
        } else {
            "F  FIND   ·   TAB  FILTER   ·   ARROWS  SELECT   ·   BACKSPACE  BACK"
        };
        self.mono(a, y + 465., A::LEFT_CENTER, msg, 11., MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode::*;
    #[test]
    fn atlas_pointer_works_on_the_drawn_cells_at_five_scales() {
        for (size, pitch) in [
            ([600, 350], 1.),
            ([1280, 720], 3.),
            ([1920, 1080], 4.),
            ([3456, 2234], 9.),
            ([5120, 1440], 6.),
        ] {
            let mut j = Journal::default();
            let ctx = egui::Context::default();
            let mut g = Game::new(crate::terrain::SEED, false);
            g.open(Pane::Pack);
            let mut click = |g: &mut Game, xy: (f32, f32), command: Cmd| {
                j.draw(&ctx, g, size).drop_without_applying_deltas();
                let unit = if g.pane == Pane::Pack { pitch } else { j.scale };
                j.pointer = [
                    size[0] as f32 * 0.5 + xy.0 * unit,
                    size[1] as f32 * 0.5 + xy.1 * unit,
                ];
                g.hover = j.hit();
                assert_eq!(g.hover, Act(command), "size {size:?} at {xy:?}");
                g.click(true, true);
                g.click(true, false);
            };
            click(&mut g, (67., -78.), Cmd::Open);
            assert_eq!(g.pane, Pane::Atlas);
            click(&mut g, (12., 34.), Cmd::Uses);
            assert_eq!(g.atlas.linked(), Some(Boards));
            assert!(g.atlas_rows().contains(&43));
            click(&mut g, (278., -224.), Cmd::Previous);
            assert_eq!(g.atlas.linked(), None);
            click(&mut g, (-370., -180.), Cmd::Search);
            g.type_query("coil");
            assert!(g.atlas.editing);
            click(&mut g, (-324., -63.), Cmd::Select(42));
            assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(42));
            click(&mut g, (-11., 178.), Cmd::Pin(42));
            assert_eq!(g.atlas.pin, Some(42));
            click(&mut g, (50., -55.), Cmd::Follow(Green));
            assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(16));
            click(&mut g, (278., -224.), Cmd::Previous);
            assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(42));
            click(&mut g, (350., -169.), Cmd::Alternate(42));
            assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(33));
            click(&mut g, (378., -223.), Cmd::Close);
            assert_eq!(g.pane, Pane::Pack);
            assert_eq!(g.page, 5);
            assert_eq!(g.nav, Some(Action::Craft(33)));
            g.press(KeyE, true);
            g.press(KeyE, false);
            g.press(KeyL, true);
            g.press(KeyL, false);
            assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(42));
            g.press(KeyF, true);
            g.press(KeyF, false);
            g.type_query("warp");
            g.press(KeyW, true);
            g.press(Escape, true);
            g.press(Escape, true);
            assert_eq!(g.pane, Pane::Play);
            assert!(!g.keys.down.contains(&KeyW));
        }
    }
}
