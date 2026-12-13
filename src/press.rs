//! The Chart House. A measured block relief, independently rotatable
//! from the pinned trading chart, above a dark quadrille ruling.
use super::*;
use crate::chart_house::{Cmd, Draft, N, Survey, X, Z};
use crate::terrain::bits;
const COPPER: C = C::from_rgb(248, 156, 94);
const PAGE: C = C::from_rgb(15, 35, 42);
const LABELS: [&str; 4] = ["Landing", "Timber", "Forage", "Stone"];
fn shade(c: C, f: f32) -> C {
    C::from_rgb(
        (c.r() as f32 * f) as u8,
        (c.g() as f32 * f) as u8,
        (c.b() as f32 * f) as u8,
    )
}
fn quad(m: &mut egui::Mesh, points: [Pos2; 4], c: C) {
    let i = m.vertices.len() as u32;
    for p in points {
        m.colored_vertex(p, c);
    }
    m.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
}
/// All faces in the relief wind clockwise in screen coordinates. Use the
/// same polygon as the renderer for side faces, top faces and small plants.
/// Painter order gives the last fully visible surface under the pointer.
fn covers(points: [Pos2; 4], cursor: Pos2) -> bool {
    (0..4).all(|i| {
        let v = points[(i + 1) % 4] - points[i];
        let offset = cursor - points[i];
        v.x * offset.y - v.y * offset.x >= -0.001
    })
}
fn world(a: i32, b: i32, turn: i32) -> (i32, i32) {
    let (u, w) = match turn {
        1 => (b, N - 1 - a),
        2 => (N - 1 - a, N - 1 - b),
        3 => (N - 1 - b, a),
        _ => (a, b),
    };
    (X + u, Z + w)
}
fn screen(x: i32, z: i32, turn: i32) -> (i32, i32) {
    let (u, w) = (x - X, z - Z);
    match turn {
        1 => (N - 1 - w, u),
        2 => (N - 1 - u, N - 1 - w),
        3 => (w, N - 1 - u),
        _ => (u, w),
    }
}
impl Canvas<'_> {
    fn relief(&self, d: &Draft, r: Rect, sheet: &Survey, mark: (i32, i32)) {
        let paint = self.p.with_clip_rect(r);
        let (mx, mz) = mark;
        let (ma, mb) = screen(mx, mz, d.turn);
        // Fit the unzoomed table to the tallest projected silhouette,
        // not an assumed mountain height. A high seed cannot shear its peak.
        let mut roof = 0f32;
        for z in Z..Z + N {
            for x in X..X + N {
                let (a, b) = screen(x, z, d.turn);
                roof =
                    roof.max((N - 1 - a - b) as f32 * 0.49 + (sheet.at(x, z).h - 13) as f32 * 0.94);
            }
        }
        let floor = (N - 1) as f32 * 0.49 + 14. * 0.94;
        let scale = (r.height() - 54.) / (floor + roof);
        let pitch = scale.min(3.92) * [1., 1.4, 2., 3.12][d.zoom as usize];
        let flat = pitch * 0.49;
        let up = pitch * 0.94;
        let h0 = sheet.at(mx, mz).h;
        let center = if d.zoom == 0 {
            r.center() + v(0., (roof - floor) * pitch * 0.5 - 2.)
        } else {
            r.center()
                - v(
                    (ma - mb) as f32 * pitch,
                    (ma + mb - N + 1) as f32 * flat - (h0 - 13) as f32 * up,
                )
        };
        let position = |a: i32, b: i32, h: i16| {
            center
                + v(
                    (a - b) as f32 * pitch,
                    (a + b - N + 1) as f32 * flat - (h - 13) as f32 * up,
                )
        };
        // Paint back-to-front, with two side faces for exposed risers.
        let mut blocks = egui::Mesh::default();
        let mut picked = None;
        let inside = r.contains(self.cursor);
        let mut pick = |x: i32, z: i32, h: i16, k: Kind, face: [Pos2; 4]| {
            if inside
                && (face[0].x - self.cursor.x).abs() <= 2. * pitch
                && covers(face, self.cursor)
            {
                picked = Some((x, z, h, k, face));
            }
        };
        for diagonal in 0..2 * N - 1 {
            for a in (diagonal - N + 1).max(0)..=diagonal.min(N - 1) {
                let b = diagonal - a;
                let (x, z) = world(a, b, d.turn);
                let top = sheet.at(x, z);
                let pos = position(a, b, top.h);
                if pos.x < r.left() - pitch
                    || pos.x > r.right() + pitch
                    || pos.y > r.bottom() + flat
                {
                    continue;
                }
                let u = bits(x, z, sheet.seed);
                let shadow = if a > 0 && b > 0 {
                    let (w, n) = world(a - 1, b - 1, d.turn);
                    sheet.at(w, n).h
                } else {
                    0
                };
                let light = 0.93 + (u % 17) as f32 * 0.008;
                let col = sheet.column(x, z);
                let neighbor = |a: i32, b: i32| -> Option<&[Kind]> {
                    if a >= N || b >= N {
                        return None;
                    }
                    let (x, z) = world(a, b, d.turn);
                    Some(sheet.column(x, z))
                };
                let margins = [(neighbor(a + 1, b), 1, 0.64), (neighbor(a, b + 1), 2, 0.82)];
                let empty = |k: Kind| k == Air || k.sprig();
                // Faces from actual y=0…sky cells: air under a canopy or
                // bridge remains air, and the exposed base carries real strata.
                for h in 0..=top.h {
                    let index = (h as i32 - crate::terrain::BASE) as usize;
                    let k = col[index];
                    if k == Air {
                        continue;
                    }
                    let above = col.get(index + 1).copied().unwrap_or(Air);
                    let is_top = empty(above);
                    if !is_top
                        && margins
                            .iter()
                            .all(|(m, _, _)| m.is_some_and(|n| !empty(n[index])))
                    {
                        continue;
                    }
                    let level = position(a, b, h);
                    if level.y < r.top() - up - flat || level.y > r.bottom() + flat {
                        continue;
                    }
                    let color = shade(rgb(if k == Tide { 0x3c9bad } else { k.color() }), light);
                    let diamond = [
                        level - v(0., flat),
                        level + v(pitch, 0.),
                        level + v(0., flat),
                        level - v(pitch, 0.),
                    ];
                    if k.sprig() {
                        let shift = v(0., up * 0.6);
                        let herb = [
                            level + shift - v(0., flat),
                            level + shift + v(0.52 * pitch, 0.),
                            level + shift + v(0., flat * 0.58),
                            level + shift - v(0.52 * pitch, 0.),
                        ];
                        quad(
                            &mut blocks,
                            herb,
                            if k == Bush { rgb(0xea5650) } else { color },
                        );
                        pick(x, z, h, k, herb);
                        continue;
                    }
                    for (n, l, shade_by) in margins {
                        if n.is_some_and(|m| !empty(m[index])) {
                            continue;
                        }
                        let gap = v(0., up);
                        let (p, q) = (diamond[l], diamond[l + 1]);
                        let band = if n.is_none() && !is_top { 0.84 } else { 1. };
                        let wall = [p, q, q + gap, p + gap];
                        quad(&mut blocks, wall, shade(color, shade_by * band));
                        // Side quads face outwards, opposite to the diamond.
                        pick(x, z, h, k, [p, p + gap, q + gap, q]);
                    }
                    if is_top {
                        quad(
                            &mut blocks,
                            diamond,
                            if shadow > h + 1 || top.h > h + 1 {
                                shade(color, 0.82)
                            } else {
                                color
                            },
                        );
                        pick(x, z, h, k, diamond);
                    }
                }
            }
        }
        paint.add(Shape::mesh(blocks));
        let p = position(ma, mb, h0);
        let flag = p - v(0., 30.);
        paint.line_segment([p, flag], (2.4, DARK));
        paint.line_segment([p - v(0., 3.), flag], (1.3, PAPER));
        paint.circle_filled(p, 4.6, DARK);
        paint.circle_filled(p, 2.4, AMBER);
        paint.add(Shape::convex_polygon(
            vec![flag, flag + v(19., 5.), flag + v(0., 11.)],
            AMBER,
            Stroke::new(1., DARK),
        ));
        let name = if (mx, mz) == (0, 5) {
            "LANDING".to_owned()
        } else {
            sheet.at(mx, mz).k.name().to_uppercase()
        };
        let size = name.chars().count() as f32 * 7. + 18.;
        let tag = box_at(
            pt(
                (flag.x + 7.).clamp(r.left() + size * 0.5 + 3., r.right() - size * 0.5 - 3.),
                (flag.y - 13.).max(r.top() + 14.),
            ),
            size,
            20.,
        );
        paint.rect_filled(tag, 1., alpha(DARK, 236));
        paint.text(
            tag.center(),
            A::CENTER_CENTER,
            name,
            FontId::monospace(11.5),
            PAPER,
        );
        let north = match d.turn {
            0 => v(1., -0.49),
            1 => v(1., 0.49),
            2 => v(-1., 0.49),
            _ => v(-1., -0.49),
        }
        .normalized();
        let cross = v(-north.y, north.x);
        let origin = r.right_top() + v(-52., 50.);
        paint.circle_filled(origin, 35., alpha(PAGE, 215));
        paint.circle_stroke(origin, 30., (1., alpha(MUTED, 150)));
        for f in [-1., 1.] {
            self.poly(
                &[
                    origin + cross * 5.,
                    origin + north * (20. * f),
                    origin - cross * 5.,
                ],
                if f > 0. { AMBER } else { MUTED },
            );
        }
        paint.text(
            origin + north * 30.,
            A::CENTER_CENTER,
            "N",
            FontId::monospace(12.),
            PAPER,
        );
        let (x, z, h, k) = if let Some((x, z, h, k, face)) = picked {
            paint.add(Shape::closed_line(face.to_vec(), Stroke::new(1.35, PAPER)));
            (x, z, h, k)
        } else {
            let t = sheet.at(mark.0, mark.1);
            (mark.0, mark.1, t.h, t.k)
        };
        let legend = format!("X {x:+03}    Z {z:+03}    Y {:02}    /    {}", h, k.name());
        let strip = rect(r.left() + 13., r.bottom() - 32., 351., 24.);
        self.fill(strip, alpha(PAGE, 232));
        self.mono(
            strip.left() + 9.,
            strip.center().y,
            A::LEFT_CENTER,
            legend,
            11.8,
            PAPER,
        );
    }
    fn desk_field(&self, d: &Draft, action: Cmd, box_: Rect) {
        let enabled = action == Cmd::Name || !d.renaming();
        let here = action == d.field;
        let hot = enabled && self.action(box_, Action::Desk(action));
        let val = if action == Cmd::Name {
            &d.name
        } else {
            &d.seed_text
        };
        self.fill(box_, DARK);
        self.outline(
            box_,
            if here {
                JADE
            } else if hot {
                PAPER
            } else {
                alpha(MUTED, 76)
            },
        );
        let x = box_.left() + 11.;
        let y = box_.center().y;
        let f = FontId::monospace(if val.chars().count() > 21 { 15.5 } else { 16. });
        if here && d.selected {
            let bounds = self.p.layout_no_wrap(val.clone(), f.clone(), PAPER).size();
            self.fill(rect(x - 2., y - 11., bounds.x + 4., 22.), rgb(0x356057));
        }
        self.p.text(
            pt(x, y),
            A::LEFT_CENTER,
            val,
            f.clone(),
            if enabled { PAPER } else { MUTED },
        );
        if here && !d.selected && (self.g.time * 2.) as i32 % 2 == 0 {
            let offset = self
                .p
                .layout_no_wrap(val.chars().take(d.cursor).collect(), f, PAPER)
                .size()
                .x;
            self.line(pt(x + offset, y - 9.), pt(x + offset, y + 9.), 1.3, JADE);
        }
    }
    pub(super) fn chart_house(&self) {
        let Some(d) = &self.g.desk else { return };
        self.fill(
            rect(0., 0., self.mid.x * 2., self.mid.y * 2.),
            alpha(DARK, 204),
        );
        let body = box_at(self.mid, 902., 536.);
        self.panel(body);
        let (l, t) = (body.left(), body.top());
        let left = rect(l + 12., t + 12., 564., 512.);
        self.fill(left, PAGE);
        for i in 0..22 {
            let x = left.left() + 16. + i as f32 * 25.;
            self.line(
                pt(x, left.top() + 8.),
                pt(x, left.bottom() - 8.),
                1.,
                alpha(PALE, 12),
            );
        }
        for i in 0..20 {
            let y = left.top() + 17. + i as f32 * 25.;
            self.line(
                pt(left.left() + 8., y),
                pt(left.right() - 8., y),
                1.,
                alpha(PALE, 12),
            );
        }
        self.outline(left, alpha(MUTED, 73));
        self.mono(
            left.left() + 18.,
            t + 37.,
            A::LEFT_CENTER,
            "SOUTHERN SURVEY    /    64 × 64",
            12.5,
            JADE,
        );
        let view = rect(left.left() + 3., left.top() + 39., left.width() - 6., 414.);
        if let Some(sheet) = &d.sheet {
            let mark = sheet.landmarks()[d.mark].unwrap_or((0, 5));
            self.relief(d, view, sheet, mark);
        } else {
            self.mono(
                view.center().x,
                view.center().y,
                A::CENTER_CENTER,
                if d.seed().is_some() {
                    "READING HEIGHTS…"
                } else {
                    "ENTER A VALID SEED"
                },
                15.,
                MUTED,
            );
        }
        self.mono(
            left.right() - 16.,
            t + 37.,
            A::RIGHT_CENTER,
            if d.renaming() {
                "ORIGINAL TERRAIN"
            } else {
                "NEW LANDING"
            },
            12.,
            PALE,
        );
        self.line(
            pt(l + 29., t + 468.),
            pt(l + 558., t + 468.),
            1.,
            alpha(MUTED, 84),
        );
        for (x, w, a, text) in [
            (29., 45., Cmd::Rotate(-1), "["),
            (151., 45., Cmd::Rotate(1), "]"),
            (395., 45., Cmd::Zoom(-1), "−"),
            (513., 45., Cmd::Zoom(1), "+"),
        ] {
            self.button(rect(l + x, t + 480., w, 32.), Action::Desk(a), text, false);
        }
        self.mono(l + 112., t + 496., A::CENTER_CENTER, "TURN", 12., PALE);
        self.mono(
            l + 476.,
            t + 496.,
            A::CENTER_CENTER,
            format!("{} %", [100, 140, 200, 312][d.zoom as usize]),
            12.,
            PALE,
        );
        self.mono(
            l + 295.,
            t + 496.,
            A::CENTER_CENTER,
            "F3   NEXT FIND",
            11.,
            MUTED,
        );
        let x = l + 600.;
        self.mono(
            x,
            t + 33.,
            A::LEFT_CENTER,
            format!(
                "SHELF {:02}   /   {}",
                d.shelf + 1,
                if d.creative { "WORKSHOP" } else { "EXPEDITION" }
            ),
            12.5,
            JADE,
        );
        self.text(
            x - 1.,
            t + 66.,
            A::LEFT_CENTER,
            if d.renaming() {
                "Rename chart"
            } else {
                "The Chart House"
            },
            30.,
            PAPER,
        );
        self.mono(x, t + 106., A::LEFT_CENTER, "CHART NAME", 12., PALE);
        self.mono(
            x + 275.,
            t + 106.,
            A::RIGHT_CENTER,
            format!("{} / 24", d.name.chars().count()),
            11.5,
            MUTED,
        );
        self.desk_field(d, Cmd::Name, rect(x, t + 120., 276., 41.));
        self.mono(
            x,
            t + 186.,
            A::LEFT_CENTER,
            if d.renaming() {
                "SEED   /   LOCKED"
            } else {
                "WORLD SEED"
            },
            12.,
            PALE,
        );
        self.mono(
            x + 275.,
            t + 186.,
            A::RIGHT_CENTER,
            if d.renaming() { "" } else { "TAB  SWITCH" },
            11.5,
            MUTED,
        );
        self.desk_field(
            d,
            Cmd::Seed,
            rect(x, t + 199., if d.renaming() { 276. } else { 159. }, 41.),
        );
        if !d.renaming() {
            self.button(
                rect(x + 167., t + 199., 109., 41.),
                Action::Desk(Cmd::Roll),
                "F2   Reroll",
                false,
            );
        }
        self.line(
            pt(x, t + 259.),
            pt(x + 276., t + 259.),
            1.,
            alpha(MUTED, 84),
        );
        if let Some(sheet) = &d.sheet {
            let places = sheet.landmarks();
            self.text(x, t + 285., A::LEFT_CENTER, sheet.district(), 19., PAPER);
            let water = sheet.cells.iter().filter(|c| c.k == Tide).count();
            self.mono(
                x + 275.,
                t + 286.,
                A::RIGHT_CENTER,
                format!("{}% WATER", 100 * water / sheet.cells.len()),
                11.,
                JADE,
            );
            for (i, p) in places.into_iter().enumerate() {
                let Some((a, b)) = p else { continue };
                let box_ = rect(
                    x + (i % 2) as f32 * 142.,
                    t + 308. + (i / 2) as f32 * 42.,
                    134.,
                    35.,
                );
                let hot = self.action(box_, Action::Desk(Cmd::Target(i)));
                let tint = if i == 0 {
                    AMBER
                } else {
                    rgb(sheet.at(a, b).k.color())
                };
                self.fill(box_, if hot { alpha(PALE, 65) } else { SOOT });
                if d.mark == i {
                    self.outline(box_, AMBER)
                }
                self.poly(&diamond(box_.left_center() + v(16., 0.), 4.), tint);
                self.text(
                    box_.left() + 31.,
                    box_.center().y,
                    A::LEFT_CENTER,
                    LABELS[i],
                    14.,
                    PAPER,
                );
            }
        }
        self.text(
            x,
            t + 409.,
            A::LEFT_CENTER,
            if d.renaming() {
                "Only the name changes."
            } else if d.creative {
                "All materials and free flight."
            } else {
                "Empty pack. Gather what you need."
            },
            14.,
            PALE,
        );
        let issue = d.issue();
        self.text(
            x,
            t + 434.,
            A::LEFT_CENTER,
            issue.unwrap_or(if d.renaming() {
                "Your progress stays in this slot."
            } else {
                "This saves a new chart on this shelf."
            }),
            13.,
            if issue.is_some() { COPPER } else { JADE },
        );
        self.button(
            rect(x, t + 466., 88., 44.),
            Action::Desk(Cmd::Cancel),
            "Esc   Back",
            false,
        );
        let submit = rect(x + 96., t + 466., 180., 44.);
        if issue.is_none() {
            self.button(
                submit,
                Action::Desk(Cmd::Confirm),
                if d.renaming() {
                    "Enter    Rename"
                } else {
                    "Enter    Save & play"
                },
                true,
            );
        } else {
            self.fill(submit, SOOT);
            self.mono(
                submit.center().x,
                submit.center().y,
                A::CENTER_CENTER,
                if d.renaming() {
                    "RENAME"
                } else {
                    "SAVE & PLAY"
                },
                12.,
                MUTED,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chart_house::{SEEDS, Studio},
        save,
        terrain::SEED,
    };
    use winit::keyboard::KeyCode::{self, *};
    fn tap(g: &mut Game, k: KeyCode) {
        g.press(k, true);
        g.press(k, false);
    }
    fn probe(
        j: &mut Journal,
        g: &mut Game,
        ctx: &egui::Context,
        size: [u32; 2],
        dx: f32,
        dy: f32,
        cmd: Cmd,
    ) {
        j.draw(ctx, g, size).drop_without_applying_deltas();
        j.pointer = [
            size[0] as f32 / 2. + dx * j.scale,
            size[1] as f32 / 2. + dy * j.scale,
        ];
        g.hover = j.hit();
        assert_eq!(g.hover, Action::Desk(cmd), "{size:?} at {dx},{dy}");
        g.click(true, true);
        g.click(true, false);
    }
    #[test]
    fn relief_picks_the_same_top_and_reversed_side_quads_that_are_drawn() {
        let diamond = [pt(0., -5.), pt(10., 0.), pt(0., 5.), pt(-10., 0.)];
        assert!(covers(diamond, pt(2., 2.)));
        assert!(!covers(diamond, pt(3., 4.)));
        let gap = v(0., 9.);
        for (i, s) in [(1, 1.), (2, -1.)] {
            let (p, q) = (diamond[i], diamond[i + 1]);
            let side = [p, p + gap, q + gap, q];
            assert!(covers(side, pt(s * 7., 5.)));
            assert!(!covers(side, pt(s * 7., 0.)));
            assert!(!covers(side, pt(-s * 7., 5.)));
        }
    }
    #[test]
    fn relief_rotation_roundtrips_all_world_coordinates() {
        for n in 0..4 {
            for a in 0..N {
                for b in 0..N {
                    let (x, z) = world(a, b, n);
                    assert!((X..X + N).contains(&x) && (Z..Z + N).contains(&z));
                    assert_eq!(screen(x, z, n), (a, b));
                }
            }
        }
    }
    #[test]
    fn chart_house_real_layout_edit_rotate_cancel_create_and_rename_at_five_sizes()
    -> anyhow::Result<()> {
        use std::{fs, path::PathBuf};
        let base = PathBuf::from("target").join(format!(
            "desk-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        for size in [
            [600, 350],
            [1280, 720],
            [1920, 1080],
            [3456, 2234],
            [5120, 1440],
        ] {
            let dir = base.join(size[0].to_string());
            let mut j = Journal::default();
            let ctx = egui::Context::default();
            let mut g = Game::new(SEED, false);
            let mut studio = Studio::default();
            g.title();
            j.draw(&ctx, &mut g, size).drop_without_applying_deltas();
            let title_offset = (j.size[0] * 0.068).min(135.) + 413. - j.size[0] / 2.;
            let mut click =
                |g: &mut Game, x: f32, y: f32, cmd| probe(&mut j, g, &ctx, size, x, y, cmd);
            click(&mut g, title_offset, 102., Cmd::Begin(true));
            studio.advance(&mut g, 0., Some(&dir));
            g.chart_text("123");
            click(&mut g, 367., -47., Cmd::Roll);
            assert_ne!(g.desk.as_ref().unwrap().seed(), Some(123));
            click(&mut g, 185., 219., Cmd::Cancel);
            assert!(!dir.exists() && g.desk.is_none() && g.pane == Pane::Title);
            save::scan(&dir, &mut g);
            g.shelf_dirty = false;
            click(&mut g, title_offset, 38., Cmd::Begin(false));
            assert_eq!(g.desk.as_ref().unwrap().seed(), Some(SEEDS[0]));
            click(&mut g, 218., -46., Cmd::Seed);
            g.chart_text("4294967296");
            assert!(g.desk.as_ref().unwrap().seed().is_none());
            tap(&mut g, Enter);
            studio.advance(&mut g, 0.2, Some(&dir));
            assert!(!dir.exists());
            tap(&mut g, Backspace);
            g.chart_text("5");
            assert_eq!(g.desk.as_ref().unwrap().seed(), Some(u32::MAX));
            studio.advance(&mut g, 0.2, Some(&dir));
            tap(&mut g, KeyA);
            tap(&mut g, Tab);
            g.chart_text("Chart 1");
            tap(&mut g, Tab);
            g.chart_text("3606");
            tap(&mut g, Enter);
            studio.settle(&mut g)?;
            let d = g.desk.as_ref().unwrap();
            assert!(d.ready() && !d.visible && d.sheet.as_ref().unwrap().seed == 3606);
            tap(&mut g, Enter);
            studio.advance(&mut g, 0.2, Some(&dir));
            assert!(!dir.exists(), "Keyboard created an unseen chart");
            click(&mut g, -385., 223., Cmd::Rotate(-1));
            click(&mut g, 84., 229., Cmd::Zoom(1));
            click(&mut g, 207., 59., Cmd::Target(0));
            let d = g.desk.as_ref().unwrap();
            assert!(d.visible && d.zoom == 1 && d.turn == 3 && d.name == "Chart 1");
            click(&mut g, 213., -132., Cmd::Name);
            assert!(g.desk_typing(Some("Übersee")));
            assert_eq!(g.desk.as_ref().unwrap().name, "Übersee");
            assert_eq!(g.desk.as_ref().unwrap().turn, 3);
            assert!(g.desk_typing(Some("]")));
            assert_eq!(g.desk.as_ref().unwrap().turn, 0);
            click(&mut g, 213., -132., Cmd::Name);
            g.chart_text("Möwe 1");
            tap(&mut g, ArrowLeft);
            tap(&mut g, Delete);
            g.chart_text("2");
            assert_eq!(g.desk.as_ref().unwrap().name, "Möwe 2");
            click(&mut g, 328., 217., Cmd::Confirm);
            studio.advance(&mut g, 0.2, Some(&dir));
            assert!(
                g.pane == Pane::Play && !g.creative && g.world.seed == 3606 && g.name == "Möwe 2"
            );
            assert!(g.keys.down.is_empty());
            let saved = save::file(&dir, false);
            let old = fs::read(&saved)?;
            g.title();
            save::scan(&dir, &mut g);
            click(&mut g, title_offset, 38., Cmd::Begin(false));
            studio.settle(&mut g)?;
            assert!(
                g.desk
                    .as_ref()
                    .is_some_and(|d| d.renaming() && d.field == Cmd::Name)
            );
            tap(&mut g, F2);
            tap(&mut g, Tab);
            g.chart_text("Pine");
            assert_eq!(g.desk.as_ref().unwrap().seed(), Some(3606));
            click(&mut g, 328., 217., Cmd::Confirm);
            studio.advance(&mut g, 0.2, Some(&dir));
            assert_eq!(g.pane, Pane::Title);
            assert_eq!(g.records[0].as_ref().unwrap().name, "Pine");
            assert_eq!(
                String::from_utf8(fs::read(&saved)?)?,
                String::from_utf8(old)?.replacen("Möwe 2", "Pine", 1)
            );
            assert!(!save::file(&dir, true).exists());
        }
        fs::remove_dir_all(base)?;
        Ok(())
    }
}
