//! Navigator's almanac: a graphic chart, a station ledger and an optical
//! sight. Bearings below use chart north, not the avatar's body rotation.
use super::*;
use crate::{
    pilotage::planar,
    soundings::{ARCHES, DIALS, EMBARK, INKS, LENSES, MOOR, NAMES, SITES, bearing},
};
use glam::{Vec2, Vec3, vec2};
use std::f32::consts::TAU;

impl Canvas<'_> {
    fn sight_plate(&self, r: Rect) {
        self.fill(r, DARK);
        let point = |q: Vec2| r.center() + v(q.x, q.y - 6.) * 3.09;
        for i in -5..=5 {
            let d = i as f32 * 30.9;
            self.line(
                r.center_top() + v(d, 0.),
                r.center_bottom() + v(d, 0.),
                0.7,
                alpha(MUTED, 35),
            );
            self.line(
                r.left_center() + v(0., d),
                r.right_center() + v(0., d),
                0.7,
                alpha(MUTED, 35),
            );
        }
        let edge = |x: f32, z: f32, rx: f32, rz: f32| {
            for j in 0..3 {
                let b = 1.15 - j as f32 * 0.155;
                let path = (0..42)
                    .map(|k| {
                        let a = k as f32 * TAU / 42.;
                        let w = 1. + 0.102 * (3. * a + z).sin() + 0.057 * (5. * a + x).sin();
                        point(vec2(x + rx * a.cos() * b * w, z + rz * a.sin() * b * w))
                    })
                    .collect::<Vec<_>>();
                if j == 2 {
                    self.poly(&path, rgb(0x244d4a));
                }
                self.p.add(Shape::closed_line(
                    path,
                    Stroke::new(1., alpha(JADE, 63 + j * 23)),
                ));
            }
        };
        for (x, z, rx, rz) in [
            (-33., 41., 10., 10.),
            (34., 50., 13., 8.),
            (-23., 18., 9., 8.),
            (24., 22., 8., 8.),
            (-36., 1., 10., 9.),
            (36., 0., 12., 10.),
            (0., -11., 26., 10.),
            (0., -42., 8., 7.),
            (-40., -32., 7., 6.),
            (40., -32., 7., 6.),
        ] {
            edge(x, z, rx, rz);
        }
        let from = point(EMBARK);
        let moor = point(MOOR);
        let mut last = from;
        for (cx, z) in ARCHES {
            let at = point(vec2(cx as f32, z as f32));
            self.line(last, at, 1.3, AMBER);
            last = at;
            for k in [-1., 1.] {
                let end = at + v(k * 17., 0.);
                self.line(end + v(0., 6.), end - v(0., 6.), 3., PALE);
            }
        }
        self.line(last, moor, 1.3, AMBER);
        self.poly(&diamond(from, 4.), AMBER);
        self.mono(
            from.x + 9.,
            from.y,
            A::LEFT_CENTER,
            "SOUTH   /   IN",
            10.,
            AMBER,
        );
        let north = point(vec2(0., -11.));
        self.line(moor, north, 5., rgb(0xd2b083));
        self.line(north - v(56., 0.), north + v(56., 0.), 4., rgb(0xd2b083));
        self.mono(moor.x + 14., moor.y, A::LEFT_CENTER, "PIER", 10., PALE);
        for i in 0..3 {
            let tone = rgb(INKS[i]);
            let p = point(planar(SITES[i].as_vec3()));
            let target = point(planar(LENSES[i].as_vec3()));
            for n in 0..7 {
                let f = n as f32 / 7.;
                self.line(
                    p.lerp(target, f),
                    p.lerp(target, f + 0.07),
                    1.,
                    alpha(tone, 190),
                );
            }
            self.p.circle_filled(p, 9., DARK);
            self.p.circle_stroke(p, 9., (1., tone));
            self.mono(p.x, p.y, A::CENTER_CENTER, i + 1, 11., tone);
            self.crest(target, 11., tone);
            if self.g.bearings.done(i) {
                self.p.circle_filled(target, 4., PAPER);
            }
        }
        self.mono(
            r.left() + 14.,
            r.top() + 14.,
            A::LEFT_TOP,
            "N   /   000°",
            10.,
            MUTED,
        );
        self.mono(
            r.right() - 13.,
            r.top() + 14.,
            A::RIGHT_TOP,
            "10 m   /   SQ",
            10.,
            MUTED,
        );
        if let Some(here) = self.g.local_isle() {
            let loc = point(planar(here));
            if r.shrink(8.).contains(loc) {
                let yaw = self.g.player.yaw;
                let f = v(yaw.sin(), -yaw.cos());
                self.p.circle_filled(loc, 6., DARK);
                self.poly(
                    &[
                        loc + f * 10.,
                        loc - f * 5. + f.rot90() * 5.,
                        loc - f * 5. - f.rot90() * 5.,
                    ],
                    PAPER,
                );
            }
        }
        self.outline(r, alpha(MUTED, 78));
    }
    pub(super) fn almanac(&self) {
        let g = self.g;
        self.shade();
        let card = box_at(self.mid, 878., 493.);
        self.panel(card);
        let x = card.left() + 22.;
        let y = card.top();
        self.mono(
            x,
            y + 24.,
            A::LEFT_CENTER,
            "05   /   NAVIGATION",
            11.,
            AMBER,
        );
        self.text(x, y + 54., A::LEFT_CENTER, "The Far Meridian", 30., PAPER);
        self.mono(
            card.right() - 24.,
            y + 26.,
            A::RIGHT_CENTER,
            "CHART   /   N",
            12.,
            MUTED,
        );
        let position = if let Some(origin) = g.world.edition.observatory() {
            format!("X  {:+}    Z  {:+}", origin.x, origin.z)
        } else {
            "DISTANCE   /   OVER 2 MILLION METRES".to_string()
        };
        self.mono(
            card.right() - 24.,
            y + 54.,
            A::RIGHT_CENTER,
            position,
            12.,
            JADE,
        );
        self.sight_plate(rect(x, y + 85., 391., 380.));
        let x = x + 414.;
        let ready = g.passage_status();
        let caption = if g.bearings.complete() {
            "NAVIGATOR   /   EARNED"
        } else if g.bearings.abroad {
            "STAND ON EACH DIAL   /   C + F"
        } else {
            "PILOT HOUSE   /   LANTERN SOUND"
        };
        self.mono(x, y + 91., A::LEFT_CENTER, caption, 12., AMBER);
        let body = if g.bearings.complete() {
            [
                "Hold C and press F to mark a visible block up to 68 m",
                "away. The bearing stays on your compass in that realm.",
            ]
        } else if g.bearings.abroad {
            [
                "Sail through both arches. Fold with right-click and jump",
                "up the pier. On each dial, hold C and sight its bright lens.",
            ]
        } else {
            [
                "Light all four buoys, then bring your skiff to Pilot House.",
                "One sun cake opens the route. All later trips are free.",
            ]
        };
        for (i, s) in body.iter().enumerate() {
            self.text(x, y + 119. + i as f32 * 21., A::LEFT_CENTER, s, 15., PAPER);
        }
        for i in 0..3 {
            let h = y + 183. + i as f32 * 43.;
            let c = rgb(INKS[i]);
            let vector = (LENSES[i] - SITES[i]).as_vec3();
            self.line(pt(x, h - 21.), pt(x + 410., h - 21.), 1., alpha(MUTED, 54));
            self.crest(pt(x + 14., h), 10., c);
            self.text(x + 38., h, A::LEFT_CENTER, DIALS[i], 15., PAPER);
            self.text(x + 165., h, A::LEFT_CENTER, NAMES[i], 14., c);
            let log = if g.bearings.done(i) {
                "RECORDED".to_string()
            } else {
                format!(
                    "{:03}°  /  {:.0} m",
                    bearing(planar(vector)),
                    planar(vector).length()
                )
            };
            self.mono(
                x + 405.,
                h,
                A::RIGHT_CENTER,
                log,
                12.,
                if g.bearings.done(i) { JADE } else { PALE },
            );
        }
        self.line(
            pt(x, y + 291.),
            pt(x + 410., y + 291.),
            1.,
            alpha(MUTED, 54),
        );
        if let Some([r, a, b, c]) = g.bearings.mark {
            self.mono(
                x,
                y + 321.,
                A::LEFT_CENTER,
                format!(
                    "{}   {a} / {b} / {c}",
                    ["Sound", "Glassdeep", "Orchard"][r as usize]
                ),
                11.2,
                JADE,
            );
            self.button(
                rect(x + 300., y + 306., 110., 31.),
                Action::EraseFix,
                "X   Clear",
                false,
            );
        } else {
            self.text(
                x,
                y + 321.,
                A::LEFT_CENTER,
                if g.bearings.complete() {
                    "No bearing pinned."
                } else {
                    "Three sights unlock permanent long-range bearings."
                },
                14.8,
                PALE,
            );
        }
        let status = ready.err().unwrap_or(if g.bearings.abroad {
            "Travel home from anywhere, with or without the skiff."
        } else if g.world.edition.sector().is_none() {
            "First passage costs one sun cake. Return is always free."
        } else {
            "Your passage is paid. Sail again at no cost."
        });
        self.text(
            x,
            y + 375.,
            A::LEFT_CENTER,
            status,
            14.4,
            if ready.is_ok() { JADE } else { AMBER },
        );
        let action = if g.bearings.abroad {
            "Enter    Return home"
        } else if g.world.edition.sector().is_none() {
            "Enter    Pay 1 cake & sail"
        } else {
            "Enter    Sail again"
        };
        if ready.is_ok() {
            self.button(rect(x, y + 405., 264., 49.), Action::Passage, action, true);
        } else {
            self.fill(rect(x, y + 405., 264., 49.), alpha(SOOT, 194));
            self.mono(
                x + 132.,
                y + 430.,
                A::CENTER_CENTER,
                "NOT READY TO SAIL",
                12.,
                MUTED,
            );
        }
        self.button(
            rect(x + 275., y + 405., 135., 49.),
            Action::Resume,
            "N   Close",
            false,
        );
    }
    pub(super) fn navigation_hud(&self) {
        let g = self.g;
        let center = self.mid;
        if g.prefs.hints && g.arrivals > 0.
            || g.player.p.abs().max_element() > (crate::meridian::LIMIT - 24) as f32
        {
            return;
        }
        if !g.navigator() {
            let hint = if g.bearings.abroad {
                if g.bearings.complete() {
                    "C + F   Pin a landmark    /    N   Return home"
                } else if let Some(i) = g.on_dial()
                    && !g.bearings.done(i)
                {
                    [
                        "Pier    /    Hold C and press F on the north lens",
                        "West    /    Hold C and press F on the evening lens",
                        "East    /    Hold C and press F on the morning lens",
                    ][i]
                } else if g.log.aboard {
                    if g.local_isle()
                        .is_some_and(|p| planar(p).distance(MOOR) < 5.)
                    {
                        "Right-click to fold    /    W + Space onto pier"
                    } else {
                        "Sail through the arches    /    N   Almanac"
                    }
                } else {
                    [
                        "W + Space   Reach the pier dial    /    N   Chart",
                        "Find the west dial    /    N   Chart",
                        "Find the east dial    /    N   Chart",
                    ][g.bearings.next().unwrap_or(0)]
                }
            } else if g.log.raised && g.near_marker() == Some(3) && g.log.aboard {
                "N    /    Chart a passage to the Far Meridian"
            } else {
                ""
            };
            if !hint.is_empty() {
                self.label(pt(center.x, 46.), hint, PAPER);
            }
            return;
        }
        let hit = g.survey_ray();
        let can_pin = g.bearings.complete();
        let correct = if can_pin {
            hit.is_some()
        } else {
            g.on_dial().is_some_and(|i| {
                !g.bearings.done(i)
                    && hit.is_some_and(|h| {
                        g.world
                            .edition
                            .observatory()
                            .is_some_and(|o| o + LENSES[i] == h.p)
                    })
            })
        };
        let tone = if correct { JADE } else { AMBER };
        let r = (center.y * 0.53).clamp(128., 305.);
        for (n, width, c) in [
            (0., 3., alpha(DARK, 176)),
            (0., 1., alpha(PALE, 203)),
            (8., 1., alpha(DARK, 149)),
        ] {
            self.p.circle_stroke(center, r + n, (width, c));
        }
        for i in 0..96 {
            let a = i as f32 * TAU / 96.;
            let d = v(a.sin(), a.cos());
            let k = if i % 8 == 0 {
                16.
            } else if i % 2 == 0 {
                7.
            } else {
                3.
            };
            self.line(center + d * (r - k), center + d * r, 1.4, alpha(PAPER, 200));
        }
        for a in [v(1., 0.), v(-1., 0.), v(0., 1.), v(0., -1.)] {
            self.line(center + a * 11., center + a * 36., 3.2, alpha(DARK, 213));
            self.line(center + a * 11., center + a * 36., 1.4, tone);
        }
        self.p.circle_stroke(center, 7., (2., tone));
        self.p.circle_filled(center, 1.4, PAPER);
        let az = bearing(planar(g.player.look()));
        self.label(
            pt(center.x, 43.),
            &format!(
                "{az:03}°    /    {:+.1}°    /    N  Almanac",
                g.player.pitch.to_degrees()
            ),
            PAPER,
        );
        let q = if can_pin {
            hit.map_or_else(
                || "No sight   /   68 m range".to_string(),
                |h| format!("F  Pin    /    {}    {:.1} m", h.k.name(), h.dist),
            )
        } else if let Some(i) = g.on_dial() {
            if g.bearings.done(i) {
                "Sight recorded".to_string()
            } else if correct {
                format!("F   Record {}   /   {:.1} m", NAMES[i], hit.unwrap().dist)
            } else {
                let at = LENSES[i].as_vec3() + Vec3::splat(0.5);
                let eye = g.local_isle().unwrap() + Vec3::Y * (g.player.eye().y - g.player.p.y);
                let toward = at - eye;
                format!(
                    "{}   /   {:03}°    {:+.1}°",
                    NAMES[i],
                    bearing(planar(toward)),
                    toward.y.atan2(planar(toward).length()).to_degrees()
                )
            }
        } else {
            "Stand on a dial   /   N   Chart".to_string()
        };
        self.label(pt(center.x, center.y + 78.), &q, tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pilotage::{BUOYS, LEVEL},
        terrain::SEED,
    };
    use winit::keyboard::KeyCode::*;
    #[test]
    fn field_notes_fit_beside_the_real_almanac_button() {
        for size in [
            [600, 350],
            [940, 600],
            [1024, 640],
            [1280, 720],
            [1920, 1080],
            [3456, 2234],
            [5120, 1440],
        ] {
            let mut j = Journal::default();
            let ctx = egui::Context::default();
            let mut g = Game::new(SEED, false);
            g.press(KeyG, true);
            g.press(KeyG, false);
            let out = j.draw(&ctx, &mut g, size);
            let header = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Field notes" => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            });
            out.drop_without_applying_deltas();
            let button = j
                .hits
                .iter()
                .find(|(_, a)| *a == Action::OpenAlmanac)
                .unwrap()
                .0;
            let header = header.expect("field notes title missing");
            assert!(
                header.right() + 12. <= button.left(),
                "{size:?} header={header:?} button={button:?}"
            );
        }
    }
    #[test]
    fn actual_drawn_almanac_pays_once_clears_and_returns_at_five_scales() {
        for size in [
            [600, 350],
            [1280, 720],
            [1920, 1080],
            [3456, 2234],
            [5120, 1440],
        ] {
            let mut j = Journal::default();
            let ctx = egui::Context::default();
            let mut g = Game::new(SEED, false);
            let mut click = |g: &mut Game, x: f32, y: f32, expected: Action| {
                j.draw(&ctx, g, size).drop_without_applying_deltas();
                j.pointer = [
                    size[0] as f32 * 0.5 + x * j.scale,
                    size[1] as f32 * 0.5 + y * j.scale,
                ];
                g.hover = j.hit();
                assert_eq!(g.hover, expected, "size {size:?} at {x},{y}");
                g.click(true, true);
                g.click(true, false);
            };
            let tap = |g: &mut Game, c| {
                g.press(c, true);
                g.press(c, false);
            };
            tap(&mut g, KeyG);
            click(&mut g, -78., -200., Action::OpenAlmanac);
            assert_eq!(g.pane, Pane::Almanac);
            click(&mut g, 120., 180., Action::None);
            assert_eq!(g.pane, Pane::Almanac);
            click(&mut g, 350., 180., Action::Resume);
            assert_eq!(g.pane, Pane::Play);
            g.player.p = glam::vec3(BUOYS[3].x, LEVEL, BUOYS[3].y);
            g.pack.add(Stack::new(Skiff, 1));
            g.pack.add(Stack::new(Meal, 2));
            g.solved = true;
            g.log.raised = true;
            g.log.marks = 7;
            g.launch();
            tap(&mut g, KeyG);
            tap(&mut g, KeyN);
            click(&mut g, 120., 180., Action::Passage);
            assert!(g.bearings.abroad && g.log.aboard);
            assert_eq!(g.pack.count(Meal), 1);
            g.bearings.fixes = 7;
            g.bearings.mark = Some([0, 1_572_864, 6, -1_310_720]);
            tap(&mut g, KeyM);
            click(&mut g, 355., 72., Action::EraseFix);
            assert_eq!(g.bearings.mark, None);
            click(&mut g, 120., 180., Action::Passage);
            assert!(!g.bearings.abroad && !g.log.aboard && g.pane == Pane::Play);
            assert_eq!(g.pack.count(Meal), 1);
            assert_eq!(g.pack.count(Skiff), 1);
        }
    }
}
