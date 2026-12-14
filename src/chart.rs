//! A printed relief chart of the original Sound. The player, wind vane,
//! coverage rings, bearings and pencil marks belong to the live layer.
//! The paper never silently pretends to include the player's later edits.
use super::*;
use crate::{
    pilotage::{BUOYS, CALLSIGNS, PIGMENTS, planar, wind},
    terrain::{Edition, TOWER, Trail, WATER, unit},
};
use glam::{Vec2, vec2};
const EDGE: i32 = 109;
const WIDTH: usize = 4 * EDGE as usize;
const AMETHYST: C = C::from_rgb(170, 213, 218);
pub(super) fn cell(map: Rect, at: Pos2) -> [i32; 2] {
    let relative = (at - map.min) / map.width() * EDGE as f32;
    [
        (relative.x.floor() as i32 - 54).clamp(-54, 54),
        (relative.y.floor() as i32 - 91).clamp(-91, 17),
    ]
}
fn on_sheet(map: Rect, at: Vec2) -> Pos2 {
    map.left_top() + v(at.x + 54., at.y + 91.) * (map.width() / EDGE as f32)
}
fn at_cell([x, z]: [i32; 2]) -> Vec2 {
    vec2(x as f32 + 0.5, z as f32 + 0.5)
}
fn bearing(d: Vec2) -> i32 {
    (d.x.atan2(-d.y).to_degrees().round() as i32).rem_euclid(360)
}
pub(super) fn print(ctx: &egui::Context, seed: u32, edition: Edition) -> egui::TextureHandle {
    // Five relief families, a contour at every fourth unit of height,
    // a hand-ruled sixteen-block graticule and dry-brush paper grain.
    let stride = EDGE + 2;
    let heights = (0..stride * stride)
        .map(|i| {
            Trail::surface(
                i % stride - 55,
                i / stride - 92,
                Realm::Sound,
                seed,
                edition,
            )
            .h
        })
        .collect::<Vec<_>>();
    let height = |x: i32, z: i32| heights[((x + 55) + (z + 92) * stride) as usize];
    let mut px = vec![DARK; WIDTH * WIDTH];
    for z in -91..=17 {
        for x in -54..=54 {
            let h = height(x, z) - WATER;
            let north = height(x, z - 1) - WATER;
            let west = height(x - 1, z) - WATER;
            let east = height(x + 1, z) - WATER;
            let south = height(x, z + 1) - WATER;
            let lower = north.min(west).min(east).min(south);
            let ramp = (2 * h - north - west) - (2 * h - south - east);
            let land = h >= 0;
            let base = match h {
                ..=-13 => 0x133742,
                -12..=-9 => 0x1b4651,
                -8..=-5 => 0x245868,
                -4..=-3 => 0x306d76,
                -2..=-1 => 0x498c8b,
                0..=1 => 0xd5b883,
                2..=4 => 0xb0a974,
                5..=9 => 0x819765,
                10..=14 => 0x76926a,
                _ => 0xc5c09b,
            };
            for u in 0..4 {
                for v0 in 0..4 {
                    let dx = (x + 54) * 4 + u;
                    let dz = (z + 91) * 4 + v0;
                    let edge = if h % 4 == 0
                        && lower < h
                        && ((u == 0 && west < h) || (v0 == 0 && north < h))
                    {
                        -17.
                    } else {
                        0.
                    };
                    let light = if land {
                        ramp.clamp(-5, 5) as f32 * 6.
                    } else {
                        ramp.clamp(-4, 4) as f32 * 1.31
                    };
                    let rule = if u == 0 && x % 16 == 0 || v0 == 0 && z % 16 == 0 {
                        if land { -12. } else { 13. }
                    } else {
                        0.
                    };
                    let wash = if land && lower < 0 { 14. } else { 0. };
                    let d = light + rule + edge + wash + (unit(dx, dz, seed ^ 4230) - 0.5) * 12.;
                    let dye = |c: u8| (c as f32 + d).clamp(0., 255.) as u8;
                    let [r, g, b] = tiles::rgb(base);
                    px[(dx + WIDTH as i32 * dz) as usize] = C::from_rgb(dye(r), dye(g), dye(b));
                }
            }
        }
    }
    ctx.load_texture(
        "Original piloting survey",
        egui::ColorImage::new([WIDTH, WIDTH], px),
        egui::TextureOptions::NEAREST,
    )
}
fn arrow(ui: &Canvas<'_>, at: Pos2, d: Vec2, h: f32, c: C) {
    let n = v(d.x, d.y) * h;
    let a = v(-n.y, n.x) * 0.465;
    ui.poly(&[at + n, at + a - n * 0.62, at - n * 0.32], c);
    ui.poly(&[at + n, at - a - n * 0.62, at - n * 0.32], c);
}
impl Canvas<'_> {
    pub(super) fn chart(&self, id: egui::TextureId) {
        let g = self.g;
        let here = planar(g.player.p);
        let sheet = box_at(self.mid, 860., 554.);
        self.shade();
        self.panel(sheet);
        let x = sheet.left() + 24.;
        let y = sheet.top() + 23.;
        let map = rect(x, y + 47., 436., 436.);
        // Register the actual painted sheet first. Journal resolves regions
        // back-to-front, so later controls and the numbered medallions win.
        self.action(map, Action::ChartSurface);
        let at = |b: Vec2| on_sheet(map, b);
        let mut pointer_cell = map.contains(self.cursor).then(|| cell(map, self.cursor));
        let text = x + 465.;
        self.mono(
            x,
            y + 11.,
            A::LEFT_CENTER,
            "Nº  02    /    LANTERN SOUND",
            13.,
            AMBER,
        );
        self.mono(
            map.right(),
            y + 11.,
            A::RIGHT_CENTER,
            "ORIGINAL COAST    •    N ↑",
            12.,
            PALE,
        );
        self.button(
            rect(sheet.right() - 246., y - 4., 108., 32.),
            Action::Journal,
            "G   Notes",
            false,
        );
        self.button(
            rect(sheet.right() - 129., y - 4., 104., 32.),
            Action::Resume,
            "M   Close",
            false,
        );
        self.fill(map.expand(5.), DARK);
        self.p.image(id, map, rect(0., 0., 1., 1.), C::WHITE);
        self.outline(map.expand(1.), alpha(PAPER, 161));
        for n in 0..=21 {
            let d = n as f32 * 20.;
            let l = if n % 4 == 0 { 5. } else { 2. };
            for (p, s) in [(map.min, 1.), (map.max, -1.)] {
                self.line(p + v(d * s, 0.), p + v(d * s, l * s), 1., alpha(PAPER, 159));
                self.line(p + v(0., d * s), p + v(l * s, d * s), 1., alpha(PAPER, 159));
            }
        }
        let tower = at(TOWER.as_vec2() + Vec2::splat(0.5));
        self.line(tower, tower + v(0., 107.), 4., INK);
        self.line(tower, tower + v(0., 107.), 1.3, AMBER);
        self.fill(box_at(tower, 11., 11.), DARK);
        self.poly(&diamond(tower, 5.), if g.log.raised { AMBER } else { PALE });
        let cap = tower - v(0., 17.);
        self.fill(box_at(cap, 62., 16.), alpha(DARK, 204));
        self.mono(cap.x, cap.y, A::CENTER_CENTER, "BELFRY", 10., PAPER);
        let boat = tower + v(-20., 80.);
        self.line(boat - v(0., 15.), boat + v(0., 13.), 5., INK);
        self.line(boat - v(0., 16.), boat + v(0., 13.), 1., PAPER);
        let home = at(planar(crate::sim::HOME));
        self.poly(&diamond(home, 6.), INK);
        self.poly(&diamond(home, 4.), JADE);
        let label = home + v(0., 22.);
        self.fill(box_at(label, 68., 16.), alpha(DARK, 215));
        self.mono(label.x, label.y, A::CENTER_CENTER, "LANDING", 10.5, PAPER);
        // Engraver's windrose and a sixteen-block scale.
        let rose = map.min + v(35., 34.);
        self.p.circle_filled(rose, 24., alpha(DARK, 225));
        self.crest(rose, 18., PAPER);
        let scale = map.left_bottom() + v(11., -12.);
        self.fill(
            rect(scale.x - 5., scale.y - 14., 120., 20.),
            alpha(DARK, 210),
        );
        for i in 0..4 {
            let bar = rect(scale.x + i as f32 * 16., scale.y - 6., 16., 6.);
            self.fill(bar, if i % 2 == 0 { PAPER } else { DARK });
            self.outline(bar, PAPER);
        }
        self.mono(
            scale.x + 73.,
            scale.y - 4.,
            A::LEFT_CENTER,
            "16 m",
            11.,
            PAPER,
        );
        let you = at(here);
        let within = map.shrink(8.).contains(you);
        let now = if within {
            you
        } else {
            map.shrink(8.).clamp(you)
        };
        if let Some(b) = g.point_at_sea() {
            let dest = at(b);
            let segments = ((now - dest).length() / 8.).max(1.) as usize;
            for k in 0..segments {
                let p = now.lerp(dest, k as f32 / segments as f32);
                let q = now.lerp(dest, (k as f32 + 0.49) / segments as f32);
                self.line(p, q, 1.52, PAPER);
            }
            self.p.circle_stroke(dest, 15., (1.7, JADE));
            self.circle_pencil(dest, JADE);
        }
        self.text(
            text,
            y + 61.,
            A::LEFT_CENTER,
            "The passing lights",
            27.,
            PAPER,
        );
        self.mono(
            text,
            y + 93.,
            A::LEFT_CENTER,
            if g.log.raised {
                "BEACON LIT    /    FOLLOWING WIND".to_owned()
            } else {
                format!(
                    "{} / 3  TONES    ·    {:0.0} m SAILED",
                    g.log.marks.count_ones(),
                    g.log.sailed
                )
            },
            12.,
            if g.log.raised { JADE } else { AMBER },
        );
        for (i, &buoy) in BUOYS.iter().enumerate() {
            let p = at(buoy);
            let c = rgb(PIGMENTS[i]);
            let pin = buoy.floor().as_ivec2().to_array();
            let row = rect(text, y + 112. + i as f32 * 36., 346., 32.);
            // The central 14 × 14 points sit inside the inked 10pt radius.
            // Keep the 19.5pt halo available for precise neighbouring marks.
            let mark = box_at(p, 14., 14.);
            let row_hot = self.action(row, Action::Pin(pin));
            let mark_hot = self.action(mark, Action::Pin(pin));
            if mark.contains(self.cursor) {
                pointer_cell = Some(pin);
            }
            let active = row_hot || mark_hot || g.wake.cursor == Some(pin);
            let set = g.log.pin == Some(pin);
            self.fill(row, if active { rgb(0x425e64) } else { SOOT });
            if set {
                self.outline(row, JADE);
            }
            let ink = if g.log.lit(i) { JADE } else { c };
            let cy = row.center().y;
            self.poly(&diamond(pt(text + 17., cy), 5.), ink);
            self.mono(
                text + 31.,
                cy,
                A::LEFT_CENTER,
                format!("{:02}", i + 1),
                12.,
                ink,
            );
            self.text(text + 62., cy, A::LEFT_CENTER, CALLSIGNS[i], 15., PAPER);
            self.mono(
                row.right() - 90.,
                cy,
                A::RIGHT_CENTER,
                if g.log.lit(i) {
                    "LIT"
                } else if i == 3 && g.log.marks != 7 {
                    "RETURN"
                } else if set {
                    "PINNED"
                } else {
                    "MARK"
                },
                11.,
                if set || g.log.lit(i) { JADE } else { MUTED },
            );
            self.mono(
                row.right() - 12.,
                cy,
                A::RIGHT_CENTER,
                format!("{:0.0} m", here.distance(buoy)),
                13.,
                PAPER,
            );
            self.p
                .circle_stroke(p, 19.5, (1., alpha(c, if active { 250 } else { 104 })));
            self.p.circle_filled(p, 10., DARK);
            self.p.circle_stroke(p, 9., (1.5, ink));
            self.mono(p.x, p.y, A::CENTER_CENTER, i + 1, 12., PAPER);
        }
        self.p.circle_filled(now, 10., alpha(DARK, 226));
        arrow(
            self,
            now,
            if within {
                crate::pilotage::horizontal(g.player.yaw)
            } else {
                let d = (you - now).normalized();
                vec2(d.x, d.y)
            },
            9.,
            PAPER,
        );
        let pointer = g.wake.cursor.or(pointer_cell);
        if let Some(p) = pointer {
            let k = at(at_cell(p));
            self.circle_pencil(k, AMBER);
        }
        let col = sheet.right() - 25.;
        self.line(pt(text, y + 267.), pt(col, y + 267.), 1., alpha(MUTED, 65));
        let aim = g.log.pin.map(at_cell).or_else(|| g.point_at_sea());
        let wind0 = wind(g.time);
        self.mono(
            text,
            y + 288.,
            A::LEFT_CENTER,
            format!("WIND TO  {:03}°", bearing(wind0)),
            12.,
            PALE,
        );
        arrow(self, pt(text + 117., y + 288.), wind0, 9., AMETHYST);
        self.mono(
            col,
            y + 288.,
            A::RIGHT_CENTER,
            if within {
                format!(
                    "YOU   {:+} / {:+}",
                    here.x.floor() as i32,
                    here.y.floor() as i32
                )
            } else {
                "OFF CHART".to_owned()
            },
            12.,
            PAPER,
        );
        let details = if let Some(d) = aim {
            format!(
                "Course  {:03}°   ·   {:0.0} m",
                bearing(d - here),
                d.distance(here)
            )
        } else {
            "Select a course".to_owned()
        };
        self.text(text, y + 325., A::LEFT_CENTER, details, 18., JADE);
        self.button(
            rect(col - 97., y + 310., 97., 30.),
            Action::ClearPin,
            "X    Clear",
            false,
        );
        let lines = if !g.solved && !g.creative {
            [
                "First, learn the whistle in the field notes.",
                "At a spindle: 4 timber, 2 sailcloth, 1 copper strip.",
                "Hold the folding skiff. Swim to the open channel.",
                "Right-click at the surface to launch.",
            ]
        } else if !g.log.aboard {
            [
                "At a spindle: 4 timber, 2 sailcloth, 1 copper strip.",
                "Take the skiff into open water and right-click.",
                "Press F at signals 1–3, then at Pilot House.",
                "On foot or swimming, use Shift + F instead.",
            ]
        } else if g.log.raised {
            [
                "The light turns again. Your sail draws more wind.",
                "Space  Reef for the approach     Shift  Brake",
                "V  Change view     C  Spyglass     M  Return",
                "Right-click to fold the boat and swim ashore.",
            ]
        } else {
            [
                "Press F within 5 m of each of the first three.",
                "Return to the gold buoy to relight the belfry.",
                "W / S  Forward and back     A / D  Turn",
                "Shift  Brake     Space  Reef     V  Deck or chase",
            ]
        };
        for (i, line) in lines.into_iter().enumerate() {
            self.text(
                text,
                y + 366. + i as f32 * 23.,
                A::LEFT_CENTER,
                line,
                14.,
                if i == 0 { PAPER } else { PALE },
            );
        }
        self.mono(
            text,
            y + 472.,
            A::LEFT_CENTER,
            "TAB   NEXT SIGNAL     ENTER   PIN",
            12.,
            AMBER,
        );
        let [xx, zz] = pointer
            .or(g.log.pin)
            .unwrap_or_else(|| here.floor().as_ivec2().to_array());
        self.mono(
            x,
            y + 509.,
            A::LEFT_CENTER,
            format!(
                "X / Z   {:+} / {:+}      ARROWS   MOVE    SHIFT   ×8",
                xx, zz
            ),
            12.,
            PALE,
        );
        self.text(
            text,
            y + 508.,
            A::LEFT_CENTER,
            "Click a signal or map square. Right-click to clear.",
            14.,
            PALE,
        );
    }
    fn circle_pencil(&self, p: Pos2, c: C) {
        for n in [v(0., 1.), v(0., -1.), v(-1., 0.), v(1., 0.)] {
            self.line(p + n * 8., p + n * 14., 2., c);
        }
    }

    pub(super) fn pilot_hud(&self, dial: Pos2) {
        let g = self.g;
        let here = planar(g.player.p);
        if g.prefs.hints
            && g.world.realm == Realm::Orchard
            && g.world.edition.repaired()
            && (here.y + 16.5).abs() < 4.
            && (15.0..24.5).contains(&here.x)
            && g.arrivals <= 0.
        {
            let hint = if g.player.p.y < 20.99 {
                "Follow the saffron steps back up to the west bank."
            } else if self.g.world.get(glam::ivec3(23, 21, -17)) == Air {
                "Hold Shift. Back to the edge, then build against the side of the last plank."
            } else {
                ""
            };
            if !hint.is_empty() {
                self.label(pt(self.mid.x, 45.), hint, PAPER);
            }
        }
        // Keep a deliberate pilot pin visible when a sight is active, too.
        if !g.bearings.abroad
            && g.guidance().is_some()
            && g.log.pin.is_some()
            && let Some(marker) = g.point_at_sea()
        {
            let d = marker - here;
            let a = d.x.atan2(-d.y) - g.player.yaw;
            self.poly(&diamond(dial + v(a.sin(), -a.cos()) * 27., 3.8), PAPER);
            self.label(
                dial + v(-23., 102.),
                &format!("M   {:03}°  /  {:.0} m", bearing(d), d.length()),
                PAPER,
            );
        }
        let target = g.guidance().or_else(|| {
            if g.bearings.abroad {
                None
            } else {
                g.point_at_sea().map(|at| at - here)
            }
        });
        if let Some(delta) = target {
            let angle = delta.x.atan2(-delta.y) - g.player.yaw;
            self.poly(
                &diamond(dial + v(angle.sin(), -angle.cos()) * 37., 5.),
                JADE,
            );
            let distance = delta.length();
            let text = if distance >= 10000. {
                format!("{:03}°  /  {:.0} km", bearing(delta), distance / 1000.)
            } else {
                format!("{:03}°  /  {:.0} m", bearing(delta), distance)
            };
            self.label(
                dial + v(if distance >= 1000. { -28. } else { -13. }, 67.),
                &text,
                JADE,
            );
        }
        if !g.log.aboard {
            if g.prefs.hints
                && !g.creative
                && g.world.realm == Realm::Sound
                && !g.bearings.abroad
                && g.pack.active().kind == Skiff
                && g.notice <= 0.
            {
                self.label(
                    pt(self.mid.x, 49.),
                    "Swim out   ·   Right-click near the surface to launch   ·   M   Chart",
                    PAPER,
                );
            }
            return;
        }
        // Heading and underway state are navigation, not a tutorial. Keep
        // both readable when the optional controls strip is turned off.
        let r = rect(21., 22., 231., if g.prefs.hints { 119. } else { 62. });
        self.fill(r, alpha(DARK, 215));
        self.line(
            r.left_top() + v(11., 0.),
            r.left_top() + v(64., 0.),
            2.,
            AMBER,
        );
        let x = r.left() + 14.;
        let y = r.top() + 19.;
        self.mono(
            x,
            y,
            A::LEFT_CENTER,
            if g.log.reefed {
                "REEFED"
            } else if g.log.raised {
                "FAIR WIND"
            } else {
                "FULL SAIL"
            },
            12.,
            AMBER,
        );
        self.mono(
            r.right() - 13.,
            y,
            A::RIGHT_CENTER,
            format!("{:0.1} m/s", g.player.vel.length()),
            13.,
            PAPER,
        );
        self.text(
            x,
            y + 24.,
            A::LEFT_CENTER,
            if g.bearings.abroad {
                "Meridian   /   N  Chart".to_owned()
            } else if let Some(i) = g.near_marker() {
                format!("F   ·   Sound {}", CALLSIGNS[i])
            } else if g.log.pin.is_some() {
                "Course pinned".to_owned()
            } else if let Some(i) = g.log.next() {
                format!("Next   /   {}", CALLSIGNS[i])
            } else {
                "Lanterns alight".to_owned()
            },
            16.,
            JADE,
        );
        if !g.prefs.hints {
            return;
        }
        self.text(
            x,
            y + 48.,
            A::LEFT_CENTER,
            "W / S   Sail     A / D   Turn",
            13.,
            PALE,
        );
        self.text(
            x,
            y + 67.,
            A::LEFT_CENTER,
            "Shift   Brake    Space   Reef",
            13.,
            PALE,
        );
        self.text(
            x,
            y + 86.,
            A::LEFT_CENTER,
            "M   Chart     V   View     Right   Fold",
            13.,
            PALE,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode::*;
    struct Screen {
        ctx: egui::Context,
        j: Journal,
        size: [u32; 2],
    }
    impl Screen {
        fn new(size: [u32; 2]) -> Self {
            Self {
                ctx: Default::default(),
                j: Journal::default(),
                size,
            }
        }
        fn read(&mut self, g: &mut Game) -> Vec<String> {
            let frame = self.j.draw(&self.ctx, g, self.size);
            let labels = frame
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            frame.drop_without_applying_deltas();
            labels
        }
        fn click(&mut self, g: &mut Game, action: Action) {
            self.read(g);
            let centre = self
                .j
                .hits
                .iter()
                .find(|p| p.1 == action)
                .expect("painted control")
                .0
                .center();
            self.j.pointer = [centre.x * self.j.scale, centre.y * self.j.scale];
            g.hover = self.j.hit();
            assert_eq!(g.hover, action);
            g.click(true, true);
            g.click(true, false);
        }
        fn toggle(&mut self, g: &mut Game) {
            let before = g.prefs.hints;
            tap(g, Escape);
            assert_eq!(g.pane, Pane::Pause);
            self.click(g, Action::Settings);
            assert_eq!(g.pane, Pane::Settings);
            self.click(g, Action::Hints);
            assert_ne!(g.prefs.hints, before);
            tap(g, Escape);
            assert_eq!(g.pane, Pane::Pause);
            tap(g, Escape);
            assert_eq!(g.pane, Pane::Play);
        }
        fn sailing(&mut self, g: &mut Game, tips: bool, mode: &str, course: &str) {
            assert!(g.log.aboard);
            assert_eq!(g.prefs.hints, tips);
            let labels = self.read(g);
            for expected in [mode, course, "0.0 m/s", "N", "E", "S", "W"] {
                assert!(
                    labels.iter().any(|s| s == expected),
                    "missing {expected} in {labels:?}"
                );
            }
            assert!(labels.iter().any(|s| s.contains("°  /  ")));
            for controls in [
                "W / S",
                "A / D",
                "Shift   Brake",
                "Space   Reef",
                "V   View",
                "Right   Fold",
            ] {
                assert_eq!(
                    labels.iter().any(|s| s.contains(controls)),
                    tips,
                    "{controls}: {labels:?}"
                );
            }
            assert_eq!(g.pack.count(Skiff), 1);
        }
    }
    fn tap(g: &mut Game, code: winit::keyboard::KeyCode) {
        g.press(code, true);
        g.press(code, false);
    }
    fn secondary(g: &mut Game) {
        g.click(false, true);
        g.click(false, false);
    }
    #[test]
    fn quiet_voyage_keeps_the_compass_speed_and_real_course_after_reopen() -> anyhow::Result<()> {
        use crate::{pack::Pack, save, terrain::SEED};
        for size in [[640, 380], [1024, 640], [1920, 1080]] {
            let base = save::fixture("tips")?;
            let mut s = Screen::new(size);
            let mut g = Game::new(SEED, false);
            g.pack = Pack::blank();
            g.pack.slots[0] = Stack::new(Skiff, 1);
            g.player.p = glam::vec3(0.5, 4., -25.5);
            g.log.pin = Some([4, -17]);
            g.notice = 0.;
            for expected in [false, true] {
                assert_eq!(g.prefs.hints, expected);
                let labels = s.read(&mut g);
                assert_eq!(
                    labels.iter().any(|s| s.contains("Swim out")),
                    expected,
                    "{labels:?}"
                );
                if !expected {
                    tap(&mut g, F2);
                }
            }
            secondary(&mut g);
            s.sailing(&mut g, true, "FULL SAIL", "Course pinned");
            tap(&mut g, F2);
            assert!(g.notice > 0.);
            assert_eq!(g.toast, "Under sail");
            s.sailing(&mut g, false, "FULL SAIL", "Course pinned");
            for tips in [false, true, false] {
                save::write(&base, &mut g)?;
                let mut reloaded = Game::new(56, false);
                save::start(&base, &mut reloaded, false)?;
                assert_eq!(reloaded.log.pin, Some([4, -17]));
                assert_eq!(reloaded.pane, Pane::Play);
                g = reloaded;
                s.sailing(&mut g, tips, "FULL SAIL", "Course pinned");
                s.toggle(&mut g);
                s.sailing(&mut g, !tips, "FULL SAIL", "Course pinned");
            }
            tap(&mut g, F2);
            tap(&mut g, Space);
            s.sailing(&mut g, false, "REEFED", "Course pinned");
            g.player.p.x = BUOYS[0].x;
            g.player.p.z = BUOYS[0].y;
            s.sailing(&mut g, false, "REEFED", "F   ·   Sound East Spit");
            secondary(&mut g);
            assert!(!g.log.aboard);
            assert_eq!(g.toast, "Skiff folded.");
            assert_eq!(g.pack.count(Skiff), 1);
            std::fs::remove_dir_all(&base)?;
        }
        Ok(())
    }
    #[test]
    fn orchard_hint_never_leaks_into_navigation_only_mode() {
        let mut g = Game::new(crate::terrain::SEED, false);
        g.world.cross(Realm::Orchard, glam::ivec2(1, -2));
        g.arrivals = 0.;
        let mut s = Screen::new([640, 380]);
        for (height, instruction) in [(20., "saffron steps"), (21., "Hold Shift. Back")] {
            g.player.p = glam::vec3(17., height, -16.5);
            for visible in [false, true, false] {
                if visible != g.prefs.hints {
                    tap(&mut g, F2);
                }
                let labels = s.read(&mut g);
                assert_eq!(
                    labels.iter().any(|l| l.contains(instruction)),
                    visible,
                    "{labels:?}"
                );
                assert!(labels.iter().any(|l| l == "N"));
            }
        }
    }

    #[test]
    #[ignore = "Set CAIRNCURRENT_SAIL_DIR to a fresh folder for matched GPU controls."]
    fn helm_off_does_not_cover_the_water_or_remove_instruments() -> anyhow::Result<()> {
        use crate::{client::Client, pack::Pack, proof, render, terrain::SEED};
        use anyhow::{Context, ensure};
        use std::{fs, path::PathBuf};
        use winit::event::MouseButton;
        let dir = PathBuf::from(
            std::env::var_os("CAIRNCURRENT_SAIL_DIR").context("need a fresh fixture folder")?,
        );
        fs::create_dir(&dir)?;
        for (w, h) in [(640, 380), (1280, 720), (1920, 1080)] {
            let mut c = proof::memory(w, h)?;
            c.g = Game::new(SEED, false);
            c.g.pack = Pack::blank();
            c.g.pack.slots[0] = Stack::new(Skiff, 1);
            c.g.player.p = glam::vec3(0.5, 4., -25.5);
            c.g.log.pin = Some([4, -17]);
            c.g.notice = 0.;
            c.advance_hits();
            c.button(MouseButton::Right, true);
            c.button(MouseButton::Right, false);
            ensure!(c.g.log.aboard && !c.g.prefs.hints);
            proof::prewarm(&mut c);
            let capture = |c: &mut Client, name: &str| -> anyhow::Result<Vec<u8>> {
                let t = c.r.picture();
                c.draw(&t.create_view(&Default::default()));
                let frame = c.r.pixels(&t)?;
                render::png(&dir.join(format!("{w}-{name}.png")), w, h, &frame)?;
                Ok(frame)
            };
            let press = |c: &mut Client, key| {
                c.physical_key(key, true);
                c.physical_key(key, false);
            };
            let quiet = capture(&mut c, "quiet")?;
            press(&mut c, F2);
            ensure!(c.g.prefs.hints);
            let legend = capture(&mut c, "instructions")?;
            press(&mut c, F2);
            ensure!(!c.g.prefs.hints);
            let again = capture(&mut c, "off-again")?;
            press(&mut c, KeyH);
            ensure!(c.g.map_off);
            let bare = capture(&mut c, "hud-hidden")?;
            let delta = |a: &[u8], b: &[u8], x0: f32, x1: f32, y0: f32, y1: f32| -> usize {
                let px = |p: f32| (p * c.journal.scale).round() as u32;
                let mut n = 0;
                for y in px(y0)..px(y1) {
                    for x in px(x0)..px(x1) {
                        let j = ((y * w + x) * 4) as usize;
                        n += usize::from(a[j..j + 3] != b[j..j + 3]);
                    }
                }
                n
            };
            // Sample inside each slab, not over the one-pixel outer bevel.
            let slab = |a: &[u8], b: &[u8]| delta(a, b, 24., 248., 89., 138.);
            let status = |a: &[u8], b: &[u8]| delta(a, b, 24., 248., 27., 78.);
            let width = w as f32 / c.journal.scale;
            let dial = |a: &[u8], b: &[u8]| delta(a, b, width - 100., width - 32., 33., 96.);
            ensure!(
                slab(&quiet, &bare) == 0 && slab(&again, &bare) == 0,
                "overlay persists at {w}"
            );
            ensure!(slab(&legend, &bare) > 1000, "missing legend at {w}");
            ensure!(
                status(&quiet, &bare) > 900 && dial(&quiet, &bare) > 400,
                "instruments lost at {w}"
            );
            ensure!(
                status(&quiet, &legend) == 0 && dial(&quiet, &legend) == 0,
                "instruments changed at {w}"
            );
            ensure!(status(&quiet, &again) == 0 && dial(&quiet, &again) == 0);
            eprintln!(
                "{w}×{h}: covered water {} → {}; status {} compass {} pixels",
                slab(&legend, &bare),
                slab(&quiet, &bare),
                status(&quiet, &bare),
                dial(&quiet, &bare)
            );
        }
        Ok(())
    }

    #[test]
    fn actual_chart_draw_routes_rows_squares_and_overlapping_medallions_at_five_scales() {
        let mut game = Game::new(crate::terrain::SEED, false);
        game.press(KeyM, true);
        game.press(KeyM, false);
        let ctx = egui::Context::default();
        let mut j = Journal::default();
        for size in [
            [600, 350],
            [1280, 720],
            [1920, 1080],
            [3456, 2234],
            [5120, 1440],
        ] {
            // No renderer exists in this layout-only unit test.
            j.draw(&ctx, &mut game, size).drop_without_applying_deltas();
            assert_eq!(game.pane, Pane::Chart);
            assert_eq!(
                j.hits
                    .iter()
                    .filter(|h| h.1 == Action::ChartSurface)
                    .count(),
                1
            );
            // Coordinates below are independent of the hit list. Exercise the
            // painter’s real event rectangles, not a mock Journal with fake hits.
            let scale = j.scale;
            let point = |x: f32, y: f32| {
                [
                    size[0] as f32 * 0.5 + (x - 640.) * scale,
                    size[1] as f32 * 0.5 + (y - 360.) * scale,
                ]
            };
            let mut probe = |x: f32, y: f32, left: bool, expect: Option<[i32; 2]>, g: &mut Game| {
                j.pointer = point(x, y);
                g.hover = j.hit();
                g.click(left, true);
                g.click(left, false);
                assert_eq!(g.log.pin, expect, "{size:?} at {x},{y}, hit {:?}", g.hover);
                assert_eq!(g.pane, Pane::Chart);
                assert!(g.wake.cursor.is_none());
            };
            probe(872., 234., true, Some([11, -36]), &mut game);
            probe(404., 263., true, Some([-12, -64]), &mut game);
            probe(404., 263., false, None, &mut game);
            probe(488., 331., true, Some([9, -47]), &mut game);
            game.press(ArrowRight, true);
            game.press(ArrowRight, false);
            game.press(Enter, true);
            game.press(Enter, false);
            assert_eq!(game.log.pin, Some([10, -47]));
            probe(488., 331., false, None, &mut game);
            probe(409., 263., true, Some([-12, -64]), &mut game);
            probe(416., 263., true, Some([-9, -64]), &mut game);
            probe(681., 300., true, Some([-9, -64]), &mut game);
            probe(236., 155., true, Some([-54, -91]), &mut game);
            probe(668., 587., true, Some([54, 17]), &mut game);
            probe(994., 431., true, None, &mut game);
            probe(488., 331., true, Some([9, -47]), &mut game);
            probe(488., 331., false, None, &mut game);
            probe(406., 265., true, Some([-12, -64]), &mut game);
            game.press(Tab, true);
            game.press(Tab, false);
            game.press(Enter, true);
            game.press(Enter, false);
            assert_eq!(game.log.pin, Some([-34, -42]));
        }
    }
}
