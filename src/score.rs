//! Two leaves of the engineering book: illustrated building plans, and
//! a player-edit-aware, keyboard and mouse operated circuit inspection sheet.
use super::*;
use glam::{IVec3, ivec3};
use std::collections::BTreeSet;

impl Canvas<'_> {
    pub(super) fn score(&self) {
        let g = self.g;
        self.shade();
        let sheet = box_at(self.mid, 872., 534.);
        self.panel(sheet);
        let x = sheet.left() + 27.;
        let y = sheet.top() + 23.;
        let live = g.page == 1;
        self.crest(pt(x + 14., y + 17.), 16., AMBER);
        self.text(
            x + 44.,
            y + 15.,
            A::LEFT_CENTER,
            "The Copper Choir",
            27.,
            PAPER,
        );
        self.button(
            rect(x + 359., y, 174., 32.),
            Action::Sheet,
            if live {
                "Tab    Building plans"
            } else {
                "Tab    Circuit survey"
            },
            false,
        );
        self.button(
            rect(x + 546., y, 144., 32.),
            Action::Journal,
            "G    Field notes",
            false,
        );
        self.button(
            rect(x + 703., y, 115., 32.),
            Action::Resume,
            "J    Close",
            false,
        );
        let q = &g.choir;
        let nearby = g.circuits_nearby();
        self.mono(
            x,
            y + 62.,
            A::LEFT_CENTER,
            if live {
                "02  /  SURVEY   ·   PAUSED   ·   NORTH UP"
            } else {
                "01  /  NOTES FROM THE CLOCKMAKER"
            },
            12.,
            JADE,
        );
        self.mono(
            x + 817.,
            y + 62.,
            A::RIGHT_CENTER,
            format!(
                "{} HERE   /   {} NOTES   /   {} PICKED   /   {} SENT",
                nearby.len(),
                q.heard,
                q.picked,
                q.shipped
            ),
            11.,
            AMBER,
        );
        self.line(pt(x, y + 82.), pt(x + 818., y + 82.), 1., alpha(MUTED, 78));
        if live && let Some(cell) = q.selected {
            self.wire_map(x, y, cell, &nearby);
        } else {
            self.plans(x, y);
        }
    }
    fn plans(&self, x: f32, y: f32) {
        let rows = [
            (
                "01",
                "Lamplight",
                "F flips a switch. Connect touching faces.",
                [Tap, Coil, Coil, Lens],
            ),
            (
                "02",
                "A safe doorway",
                "Step on the pedal. Stack both lift sections.",
                [Tread, Coil, Iris, Iris],
            ),
            (
                "03",
                "A melody",
                "F tunes a pipe. Shift + F delays its note.",
                [Rotor, Coil, Pipe, Pipe],
            ),
            (
                "04",
                "The picking garden",
                "Set by a coffer, with air above.",
                [Rotor, Coil, Picker, Store],
            ),
            (
                "05",
                "The supply line",
                "Pulse the head. F turns. Shift F sorts.",
                [Store, Chute, Chute, Hearth],
            ),
        ];
        for (i, (id, name, line, items)) in rows.into_iter().enumerate() {
            let at = y + 124. + i as f32 * 71.;
            self.fill(rect(x, at - 31., 441., 63.), alpha(SOOT, 187));
            self.mono(x + 12., at - 13., A::LEFT_CENTER, id, 11., AMBER);
            self.text(x + 42., at - 13., A::LEFT_CENTER, name, 17., PAPER);
            self.text(x + 12., at + 15., A::LEFT_CENTER, line, 13., PALE);
            let start = pt(x + 291., if i == 1 || i == 2 { at + 15. } else { at });
            for (n, item) in items.into_iter().enumerate() {
                let mut p = start + v(n as f32 * 42., 0.);
                let mut end = p + v(42., 0.);
                if i == 1 && n == 3 {
                    p -= v(42., 30.);
                }
                if i == 1 && n == 2 {
                    end = p - v(0., 30.);
                }
                if i == 2 && n == 3 {
                    p -= v(84., 30.);
                }
                if i == 2 && n == 1 {
                    self.line(p, p - v(0., 30.), 2., JADE);
                }
                if n < 3 && !(i == 2 && n == 2) {
                    self.line(p, end, 2., JADE);
                }
                self.icon(p, item, 14.);
            }
        }
        let x1 = x + 468.;
        let notes = [
            (
                "A    /    WIND THE COPPER",
                "Fire a copper vein in a kiln. At a spindle,",
                "turn one strip into 16 coils. A source can",
                "carry across twelve coils, even around bends.",
            ),
            (
                "B    /    PLAY A ROUND",
                "F changes the clock period from 1 to 8 s.",
                "A new pulse plays every connected pipe.",
                "Set delays 125 ms apart to roll a chord.",
            ),
            (
                "C    /    HARVEST ON THE BEAT",
                "Each pulse picks one ripe bush within 3 m,",
                "stores two berries in a touching coffer and",
                "replants one. Full bin? The bush stays ripe.",
            ),
            (
                "D    /    THE PROVISIONER",
                "Run 1 to 8 chutes between two coffers.",
                "For a kiln, sort by product. The output",
                "needs its own line and pulse, or F to take.",
            ),
        ];
        for (i, (head, a, b, c)) in notes.into_iter().enumerate() {
            let at = y + 105. + i as f32 * 88.;
            self.mono(x1, at, A::LEFT_CENTER, head, 12., AMBER);
            for (n, s) in [a, b, c].into_iter().enumerate() {
                self.text(x1, at + 19. + n as f32 * 18., A::LEFT_CENTER, s, 14., PALE);
            }
        }
        self.line(
            pt(x, y + 452.),
            pt(x + 818., y + 452.),
            1.,
            alpha(MUTED, 72),
        );
        self.text(
            x,
            y + 476.,
            A::LEFT_CENTER,
            "Inspect a build within 32 m with Tab. Circuits stop while your journal is open.",
            14.,
            JADE,
        );
    }
    fn route_preview(&self, p: IVec3, x: f32, y: f32) {
        let g = self.g;
        let route = g.route_at(p);
        let head = route.map(|line| line.cells[1]).unwrap_or(p);
        let mode = crate::supply::goods(g.choir.unit(g.site(head)));
        self.mono(
            x,
            y + 258.,
            A::LEFT_CENTER,
            if p == head {
                "LINE   /   F TURN    SHIFT F FILTER"
            } else {
                "RELAY   /   SET FILTER AT THE HEAD"
            },
            11.,
            AMBER,
        );
        if let Some(line) = route {
            for (i, &pos) in line.path().iter().enumerate() {
                let at = pt(x + 14. + i as f32 * 34., y + 291.);
                if i + 1 < line.len {
                    self.line(at, at + v(34., 0.), 1.8, JADE);
                    self.poly(&[at + v(21., 0.), at + v(15., -3.), at + v(15., 3.)], JADE);
                }
                self.icon(at, g.world.get(pos), 11.);
                if p == pos {
                    self.outline(box_at(at, 27., 27.), AMBER);
                }
            }
            let terminal = |at: IVec3| {
                let key = g.site(at);
                if g.world.get(at) == Store {
                    let stock = g
                        .lockers
                        .get(&key)
                        .map(|items| items.iter().map(|s| s.n as u32).sum::<u32>())
                        .unwrap_or_default();
                    format!("Coffer: {stock}")
                } else if let Some(job) = g.fires.get(&key) {
                    if job.left > 0. {
                        format!("Kiln: {:.1} s", job.left)
                    } else {
                        format!("Kiln: {} ready", job.stock.n)
                    }
                } else {
                    "Kiln: empty".into()
                }
            };
            self.mono(
                x,
                y + 322.,
                A::LEFT_CENTER,
                format!("{}  >  {}", terminal(line.source()), terminal(line.sink())),
                11.7,
                JADE,
            );
            let advice = if g.world.get(line.sink()) == Hearth {
                if let Some(recipe) = RECIPES
                    .iter()
                    .find(|r| r.near == Hearth && r.product == mode)
                {
                    let stock = g.lockers.get(&g.site(line.source()));
                    let needs = recipe
                        .parts
                        .iter()
                        .map(|&(k, n)| {
                            let found = stock.map_or(0, |items| {
                                items
                                    .iter()
                                    .filter(|s| s.kind == k)
                                    .map(|s| s.n)
                                    .sum::<u16>()
                            });
                            format!("{} {found}/{n}", k.name())
                        })
                        .collect::<Vec<_>>()
                        .join("   +   ");
                    format!("{needs}    >    {} out", recipe.count)
                } else {
                    "Shift F: choose what to fire.".into()
                }
            } else if g.world.get(line.source()) == Hearth {
                "Pulse after cooling, or take it with F.".into()
            } else {
                "One item per pulse, from the first match.".into()
            };
            self.text(x, y + 358., A::LEFT_CENTER, advice, 13.2, PALE);
        } else {
            for (i, label) in [
                "Place a coffer or kiln behind the head.",
                "Face the arrow toward a receiving station.",
                "Up to eight connected chutes can turn.",
                "Only the head needs a pulse.",
            ]
            .iter()
            .enumerate()
            {
                self.text(
                    x,
                    y + 287. + 24. * i as f32,
                    A::LEFT_CENTER,
                    label,
                    13.6,
                    PALE,
                );
            }
        }
    }
    fn wire_map(&self, x: f32, y: f32, cell: [i32; 3], nearby: &[[i32; 3]]) {
        let g = self.g;
        let selected = IVec3::from_array(cell);
        let q = &g.choir;
        let center = pt(x + 225., y + 266.);
        let sheet = box_at(center, 450., 330.);
        self.fill(sheet, DARK);
        self.outline(sheet, alpha(MUTED, 123));
        let slots = nearby.iter().copied().collect::<BTreeSet<_>>();
        let mut hover = None;
        for i in -7..=7 {
            for j in -5..=5 {
                let p = selected + ivec3(i, 0, j);
                let k = g.world.get(p);
                let at = center + v(i as f32 * 30., j as f32 * 30.);
                let here = p.to_array();
                let enabled = slots.contains(&here);
                let colour = if q.live.contains_key(&here) {
                    JADE
                } else {
                    MUTED
                };
                self.fill(
                    box_at(at, 29., 29.),
                    if cell == here {
                        alpha(AMBER, 68)
                    } else if enabled {
                        alpha(colour, 26)
                    } else {
                        alpha(SOOT, 72)
                    },
                );
                self.p.circle_filled(at, 1.1, alpha(MUTED, 68));
                if !enabled {
                    if matches!(k, Store | Seedling | BerryBloom | Bush | Loom | Hearth) {
                        self.icon(at, k, 8.5);
                    }
                    continue;
                }
                for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    let n = (p + d).to_array();
                    if slots.contains(&n) {
                        let connected = if q.live.contains_key(&n) {
                            colour
                        } else {
                            MUTED
                        };
                        self.line(
                            at,
                            at + v(d.x as f32 * 15., d.z as f32 * 15.),
                            2.3,
                            connected,
                        );
                    }
                }
                let over = self.action(box_at(at, 29., 29.), Action::Inspect(here));
                if over {
                    hover = Some((p, k));
                }
                self.icon(at, k, 11.);
                if k == Chute {
                    let d = crate::supply::direction(q.unit(g.site(p)));
                    let f = v(d.x as f32, d.z as f32);
                    let n = v(-f.y, f.x);
                    self.line(at - f * 6., at + f * 7., 3., DARK);
                    self.poly(
                        &[at + f * 12., at + f * 2. + n * 5., at + f * 2. - n * 5.],
                        DARK,
                    );
                    self.line(at - f * 5., at + f * 6., 1.7, PAPER);
                    self.poly(
                        &[at + f * 10., at + f * 3. + n * 3.5, at + f * 3. - n * 3.5],
                        PAPER,
                    );
                }
                if cell == here || over {
                    self.outline(box_at(at, 28., 28.), if over { PAPER } else { AMBER });
                }
                if q.live.contains_key(&here) {
                    self.p.circle_filled(at + v(10., -10.), 2.75, JADE);
                }
                for sign in [-1, 1] {
                    if slots.contains(&(p + IVec3::Y * sign).to_array()) {
                        self.poly(&diamond(at + v(-10., -sign as f32 * 10.), 2.7), PAPER);
                    }
                }
            }
        }
        let right = x + 473.;
        let (p, k) = hover.unwrap_or((selected, g.world.get(selected)));
        let unit = q.unit(g.site(p));
        let hot = q.live.contains_key(&p.to_array());
        let rank = nearby
            .iter()
            .position(|&at| at == cell)
            .map_or(0, |i| i + 1);
        self.mono(
            right,
            y + 116.,
            A::LEFT_CENTER,
            format!("DECK  {:+}     /     X {:+}    Z {:+}", p.y, p.x, p.z),
            12.,
            PALE,
        );
        self.icon(pt(right + 22., y + 170.), k, 21.);
        self.text(right + 58., y + 158., A::LEFT_CENTER, k.name(), 19., PAPER);
        self.mono(
            right + 58.,
            y + 183.,
            A::LEFT_CENTER,
            if hot { "POWERED" } else { "QUIET" },
            12.,
            if hot { JADE } else { MUTED },
        );
        let description = match k {
            Coil if hot => format!("{} more coils in reach.", q.live[&p.to_array()] - 1),
            Pipe => format!(
                "{}    /    {} ms delay",
                crate::choir::NOTES[unit.dial as usize],
                crate::choir::delay_ms(unit.delay)
            ),
            Rotor if unit.period() == 8 => "One pulse per second.".into(),
            Rotor => format!("One pulse every {} seconds.", unit.period() / 8),
            IrisOpen => "Open. Will not close on a traveller.".into(),
            Tap => if unit.dial == 1 {
                "Switch closed. Sending power."
            } else {
                "Switch open. Press F to close."
            }
            .into(),
            Picker => g.device_action(p, k),
            Chute if g.chute_state(p) == "Relay" => {
                format!("{}   /   Relay from the head", crate::supply::heading(unit))
            }
            Chute => format!(
                "{}   /   {}   /   {}",
                crate::supply::heading(unit),
                crate::supply::filter(unit),
                g.chute_state(p)
            ),
            _ => k.hint().to_string(),
        };
        self.text(right, y + 227., A::LEFT_CENTER, description, 13.7, PALE);
        if k == Chute {
            self.route_preview(p, right, y);
        } else {
            self.mono(
                right,
                y + 275.,
                A::LEFT_CENTER,
                "LOCAL VOICES   /   DELAY IN MS",
                11.,
                AMBER,
            );
            for beat in 0..8 {
                let at = pt(right + 16. + beat as f32 * 43., y + 336.);
                self.line(at - v(0., 28.), at + v(0., 16.), 1., alpha(MUTED, 96));
                self.mono(
                    at.x,
                    at.y + 31.,
                    A::CENTER_CENTER,
                    format!("{:03}", crate::choir::delay_ms(beat)),
                    10.,
                    MUTED,
                );
                for &n in nearby {
                    if g.world.devices.get(&n) == Some(&Pipe) {
                        let note = q.unit(g.site(IVec3::from_array(n)));
                        if note.delay == beat {
                            let ny = at.y + 14. - note.dial as f32 * 6.;
                            self.fill(
                                box_at(pt(at.x, ny), 23., 5.),
                                if n == p.to_array() { AMBER } else { JADE },
                            );
                        }
                    }
                }
            }
        }
        self.button(
            rect(right, y + 398., 94., 31.),
            Action::Component(-1),
            "<    Prev",
            false,
        );
        self.button(
            rect(right + 250., y + 398., 94., 31.),
            Action::Component(1),
            "Next    >",
            false,
        );
        self.mono(
            right + 172.,
            y + 413.,
            A::CENTER_CENTER,
            format!("{rank:02}  /  {:02}", nearby.len()),
            12.,
            PALE,
        );
        self.mono(
            x,
            y + 470.,
            A::LEFT_CENTER,
            "CLICK TO CENTRE   ·   ARROWS CHANGE PART   ·   GREEN IS LIVE   ·   WHITE IS A RISER",
            11.,
            MUTED,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode::*;
    #[test]
    fn inspect_real_cells_on_every_drawable_and_return_to_game() {
        let mut g = Game::new(crate::terrain::SEED, false);
        let ctx = egui::Context::default();
        let mut j = Journal::default();
        let tap = |g: &mut Game, k| {
            g.press(k, true);
            g.press(k, false);
        };
        tap(&mut g, KeyJ);
        assert!(g.pane == Pane::Journal && g.page == 2);
        tap(&mut g, KeyJ);
        for (x, k) in [
            (0, Tap),
            (1, Coil),
            (2, Pipe),
            (3, Store),
            (4, Chute),
            (5, Hearth),
        ] {
            assert!(g.world.edit(ivec3(x, 32, 1), k));
        }
        g.player.p = glam::vec3(0.5, 33., 1.5);
        for size in [
            [600, 350],
            [1280, 720],
            [1920, 1080],
            [3456, 2234],
            [5120, 1440],
        ] {
            tap(&mut g, KeyJ);
            assert_eq!(g.choir.selected, Some([0, 32, 1]));
            j.draw(&ctx, &mut g, size).drop_without_applying_deltas();
            // The neighboring coil is 30 points east of the centre cross.
            j.pointer = [
                size[0] as f32 * 0.5 + (-436. + 27. + 225. + 30.) * j.scale,
                size[1] as f32 * 0.5 + (-267. + 23. + 266.) * j.scale,
            ];
            g.hover = j.hit();
            assert_eq!(g.hover, Action::Inspect([1, 32, 1]));
            g.click(true, true);
            g.click(true, false);
            assert_eq!(g.choir.selected, Some([1, 32, 1]));
            tap(&mut g, ArrowRight);
            assert_eq!(g.choir.selected, Some([2, 32, 1]));
            tap(&mut g, ArrowRight);
            assert_eq!(g.choir.selected, Some([4, 32, 1]));
            j.draw(&ctx, &mut g, size).drop_without_applying_deltas();
            assert_eq!(g.chute_state(ivec3(4, 32, 1)), "Select a kiln recipe");
            tap(&mut g, Tab);
            assert_eq!(g.page, 2);
            j.draw(&ctx, &mut g, size).drop_without_applying_deltas();
            tap(&mut g, Tab);
            assert_eq!(g.page, 1);
            tap(&mut g, KeyG);
            assert_eq!(g.page, 0);
            tap(&mut g, KeyG);
            assert_eq!(g.pane, Pane::Play);
        }
    }
}
