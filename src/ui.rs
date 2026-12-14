//! The field journal and pilot's dial. Layout uses game-space points derived
//! from the actual drawable, so small windows and Retina use identical hits.
use crate::{
    catalogue::{
        ALL,
        Kind::{self, *},
        RECIPES,
    },
    pack::{BELT, CAPACITY, Stack},
    sim::{Action, Game, Pane},
    terrain::Realm,
    tiles,
};
use egui::{
    Align2 as A, Color32 as C, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2 as pt,
    vec2 as v,
};
use std::cell::RefCell;

#[path = "almanac.rs"]
mod almanac;
#[path = "belt.rs"]
mod belt;
#[path = "chart.rs"]
mod chart;
#[cfg(test)]
#[path = "enamel_tests.rs"]
mod enamel_tests;
#[path = "inlay.rs"]
mod inlay;
#[path = "portrait.rs"]
mod portrait;
#[path = "press.rs"]
mod press;
#[path = "root_card.rs"]
mod root_card;
#[path = "score.rs"]
mod score;
#[path = "supply_book.rs"]
mod supply_book;
#[path = "tray.rs"]
mod tray;
#[path = "watch_card.rs"]
mod watch_card;
#[path = "winding_card.rs"]
mod winding_card;
const PAPER: C = C::from_rgb(248, 240, 211);
const AMBER: C = C::from_rgb(251, 187, 86);
const INK: C = C::from_rgb(19, 38, 44);
const MUTED: C = C::from_rgb(159, 180, 176);
const PALE: C = C::from_rgb(204, 222, 210);
const JADE: C = C::from_rgb(127, 221, 182);
const SOOT: C = C::from_rgb(31, 53, 59);
const DARK: C = C::from_rgb(13, 28, 34);
fn rgb(u: u32) -> C {
    let [r, g, b] = tiles::rgb(u);
    C::from_rgb(r, g, b)
}
fn alpha(c: C, n: u8) -> C {
    C::from_rgba_unmultiplied(c.r(), c.g(), c.b(), n)
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pt(x, y), v(w, h))
}
fn box_at(p: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(p, v(w, h))
}
fn diamond(pt0: Pos2, r: f32) -> [Pos2; 4] {
    [
        pt0 - v(0., r),
        pt0 + v(r, 0.),
        pt0 + v(0., r),
        pt0 - v(r, 0.),
    ]
}
#[derive(Default)]
pub struct Journal {
    sea: Option<((u32, crate::terrain::Edition), egui::TextureHandle)>,
    mirror: Option<portrait::Portrait>,
    cuts: Option<egui::TextureHandle>,
    pub pointer: [f32; 2],
    pub fps: f32,
    pub tris: usize,
    pub calls: usize,
    pub pending_meshes: usize,
    pub hits: Vec<(Rect, Action)>,
    pub scale: f32,
    pub size: [f32; 2],
}
impl Journal {
    pub fn hit(&self) -> Action {
        let at = pt(self.pointer[0] / self.scale, self.pointer[1] / self.scale);
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(at))
            .map_or(Action::None, |p| {
                if p.1 == Action::ChartSurface {
                    Action::Pin(chart::cell(p.0, at))
                } else {
                    p.1
                }
            })
    }
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        g: &mut Game,
        [w, h]: [u32; 2],
    ) -> egui::FullOutput {
        let scale = (h as f32 / 870.)
            .max(1.)
            .min(w as f32 / 940.)
            .min(h as f32 / 600.)
            .max(0.15);
        self.scale = scale;
        if g.in_kit() {
            g.dismiss_invalid_pattern_notice();
        }
        let (w, h) = (w as f32 / scale, h as f32 / scale);
        self.size = [w, h];
        let mut input = egui::RawInput {
            screen_rect: Some(rect(0., 0., w, h)),
            time: Some(g.time as f64),
            max_texture_side: Some(4096),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let mut hits = vec![];
        let result = ctx.run_pass(input, |ctx| {
            let p = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("cairncurrent"),
            ));
            let mirror = g.dressing().then(|| {
                let gaze = tray::gaze(
                    g,
                    pt(w * 0.5, h * 0.5),
                    pt(self.pointer[0] / scale, self.pointer[1] / scale),
                    ctx.pixels_per_point(),
                );
                portrait::prepare(ctx, &mut self.mirror, g, gaze)
            });
            let ui = Canvas {
                p,
                g,
                mid: pt(w * 0.5, h * 0.5),
                cursor: pt(self.pointer[0] / scale, self.pointer[1] / scale),
                mirror,
                cuts: self.cuts.get_or_insert_with(|| inlay::cuts(ctx)).id(),
                areas: RefCell::new(vec![]),
            };
            match g.pane {
                Pane::Play => {
                    if !g.map_off {
                        ui.hud(self.fps, self.tris, self.calls, self.pending_meshes);
                    }
                }
                Pane::Title => ui.title(),
                Pane::Desk => ui.chart_house(),
                Pane::Watch => ui.watch_card(),
                Pane::Almanac => ui.almanac(),
                Pane::Atlas => ui.provisioner(),
                Pane::Pack | Pane::Storage | Pane::Index => ui.inventory(),
                Pane::Chart => {
                    let seed = g.world.seed;
                    let chart_id = (seed, g.world.edition);
                    if self.sea.as_ref().is_none_or(|(s, _)| *s != chart_id) {
                        self.sea = Some((chart_id, chart::print(ctx, seed, g.world.edition)));
                    }
                    if let Some((_, plate)) = &self.sea {
                        ui.chart(plate.id());
                    }
                }
                Pane::Journal if g.page != 0 => ui.score(),
                Pane::Journal => ui.guide(),
                Pane::Settings => ui.settings(),
                Pane::Pause | Pane::Lost => ui.pause(),
            }
            if g.notice > 0.
                && !matches!(
                    g.pane,
                    Pane::Play | Pane::Chart | Pane::Pack | Pane::Index | Pane::Storage
                )
            {
                ui.label(pt(w * 0.5, h - 25.), &g.toast, AMBER);
            }
            hits = ui.areas.into_inner();
        });
        self.hits = hits;
        if g.pane == Pane::Desk
            && let Some(d) = &mut g.desk
        {
            d.visible = d.ready();
        }
        g.hover = self.hit();
        result
    }
}
struct Canvas<'a> {
    p: Painter,
    g: &'a Game,
    mid: Pos2,
    cursor: Pos2,
    mirror: Option<portrait::Print>,
    cuts: egui::TextureId,
    areas: RefCell<Vec<(Rect, Action)>>,
}
impl Canvas<'_> {
    fn text(&self, x: f32, y: f32, align: A, s: impl ToString, sz: f32, c: C) {
        self.p.text(pt(x, y), align, s, FontId::proportional(sz), c);
    }
    fn mono(&self, x: f32, y: f32, align: A, s: impl ToString, sz: f32, c: C) {
        self.p.text(pt(x, y), align, s, FontId::monospace(sz), c);
    }
    fn line(&self, a: Pos2, b: Pos2, width: f32, c: C) {
        self.p.line_segment([a, b], (width, c));
    }
    fn fill(&self, r: Rect, c: C) {
        self.p.rect_filled(r, 2., c);
    }
    fn outline(&self, r: Rect, c: C) {
        self.p.rect_stroke(r, 2., (1., c), StrokeKind::Inside);
    }
    fn poly(&self, pts: &[Pos2], c: C) {
        self.p
            .add(Shape::convex_polygon(pts.to_vec(), c, Stroke::NONE));
    }
    fn action(&self, r: Rect, a: Action) -> bool {
        self.areas.borrow_mut().push((r, a));
        self.g
            .nav
            .map_or_else(|| r.contains(self.cursor), |n| n == a)
    }
    fn button(&self, r: Rect, a: Action, s: impl ToString, active: bool) {
        let hover = self.action(r, a);
        self.fill(r, if active || hover { AMBER } else { SOOT });
        self.outline(r, if hover { PAPER } else { alpha(MUTED, 67) });
        self.text(
            r.center().x,
            r.center().y - 0.5,
            A::CENTER_CENTER,
            s,
            15.,
            if active || hover { DARK } else { PAPER },
        );
    }
    fn shade(&self) {
        self.fill(
            rect(0., 0., self.mid.x * 2., self.mid.y * 2.),
            alpha(DARK, 148),
        )
    }
    fn panel(&self, r: Rect) {
        self.fill(r.translate(v(0., 8.)), alpha(DARK, 85));
        self.fill(r, INK);
        self.outline(r, alpha(PALE, 125));
        self.line(
            r.left_top() + v(17., 0.),
            r.left_top() + v(87., 0.),
            2.,
            AMBER,
        );
    }
    fn label(&self, center: Pos2, s: &str, c: C) {
        let galley = self
            .p
            .layout_no_wrap(s.to_owned(), FontId::proportional(15.), c);
        let r = box_at(center, galley.size().x + 28., 31.);
        self.fill(r, alpha(DARK, 222));
        self.p.galley(center - galley.size() * 0.5, galley, c);
    }
    fn crest(&self, p: Pos2, r: f32, c: C) {
        self.p.circle_stroke(p, r, (1.2, c));
        self.p.circle_stroke(p, r * 0.85, (0.75, alpha(c, 135)));
        for i in 0..16 {
            let t = i as f32 * std::f32::consts::TAU / 16.;
            let d = v(t.sin(), -t.cos());
            self.line(
                p + d * r * if i % 4 == 0 { 0.78 } else { 0.87 },
                p + d * r * if i % 4 == 0 { 1.13 } else { 0.98 },
                1.15,
                c,
            );
        }
        let d = diamond(p, r * 0.25);
        self.poly(&[p - v(0., r * 0.8), d[1], p, d[3]], c);
        self.poly(&[p + v(0., r * 0.8), d[1], p, d[3]], alpha(c, 135));
        self.poly(&[p - v(r * 0.73, 0.), d[0], p, d[2]], alpha(c, 186));
        self.poly(&[p + v(r * 0.73, 0.), d[0], p, d[2]], c);
        self.poly(&diamond(p, r * 0.135), DARK);
    }
    fn icon(&self, c: Pos2, k: Kind, r: f32) {
        self.cut(box_at(c, r * 2., r * 2.), k, C::WHITE);
    }
    fn wordmark(&self, x: f32, y: f32, width: f32) {
        // Wide shipyard lettering. The chamfers echo the angles of the
        // eight-point tidal compass; a brass pair spells out the initials.
        let letters = [
            (0.735, "0900 0040 4062 6263 6345 4505 3569"),
            (0.766, "0007 0729 2949 4967 6760"),
            (0.715, "6010 1001 0103 0314 1454 5465 6568 6859 5909"),
            (0.776, "0060 3039"),
            (0.882, "0900 0035 3560 6069"),
            (0.764, "6150 5020 2002 0207 0729 2959 5968"),
        ];
        let spacing = 0.246;
        let space = 0.415;
        let size = letters.iter().map(|(w, _)| w).sum::<f32>()
            + (letters.len() - 1) as f32 * spacing
            + space;
        let h = (width / (size + 0.12)).min(58.);
        let mut left = x + h * 0.06;
        for (index, (advance, segments)) in letters.into_iter().enumerate() {
            if index == 4 {
                left += h * space;
            }
            let at = |a: u8, b: u8| {
                pt(
                    left + (a - b'0') as f32 * h * advance / 6.,
                    y + (b - b'0') as f32 * h / 9.,
                )
            };
            let ink = if index >= 4 { AMBER } else { PAPER };
            // Tessellate a continuous stroke through each corner. Extending
            // separate strokes left small spurs on diagonal/gable joins.
            let stroke = Stroke::new(h * 0.109, ink);
            let mut path = vec![];
            for segment in segments.split_whitespace() {
                let v = segment.as_bytes();
                let a = at(v[0], v[1]);
                if path.last() != Some(&a) {
                    if !path.is_empty() {
                        self.p.add(Shape::line(std::mem::take(&mut path), stroke));
                    }
                    path.push(a);
                }
                path.push(at(v[2], v[3]));
            }
            self.p.add(Shape::line(path, stroke));
            left += h * (advance + spacing);
        }
    }
    fn title(&self) {
        let w = self.mid.x * 2.;
        let h = self.mid.y * 2.;
        let left = (w * 0.068).min(135.);
        let y = self.mid.y - 179.;
        let cover = (w * 0.49).max(550.);
        // Continuous, left-to-right sea-ink wash.
        let mut wash = egui::Mesh::default();
        for (x, a) in [
            (0., 226),
            (cover * 0.56, 186),
            (cover * 0.86, 86),
            (cover * 1.35, 0),
        ] {
            wash.colored_vertex(pt(x, 0.), alpha(DARK, a));
            wash.colored_vertex(pt(x, h), alpha(DARK, a));
        }
        for i in [0u32, 2, 4] {
            wash.indices.extend([i, i + 1, i + 2, i + 1, i + 2, i + 3]);
        }
        self.p.add(Shape::mesh(wash));
        self.crest(pt(left + 18., y), 17., AMBER);
        self.mono(
            left + 52.,
            y,
            A::LEFT_CENTER,
            format!("CAIRNCURRENT     /     PLAYTEST  {}", crate::playtest()),
            12.,
            PALE,
        );
        self.wordmark(left, y + 50., (w - left * 2.).min(488.));
        let early = self.g.classic_menu;
        self.mono(left, y + 138., A::LEFT_CENTER, "SAVE SHELF", 14., PALE);
        for n in 0..4 {
            let r = rect(left + 114. + 56. * n as f32, y + 122., 49., 32.);
            let active = self.g.shelf == n;
            let hover = self.action(r, Action::Shelf(n));
            self.fill(
                r,
                if active {
                    JADE
                } else if hover {
                    PAPER
                } else {
                    alpha(INK, 206)
                },
            );
            if !active && !hover {
                self.outline(r, alpha(PALE, 84));
            }
            self.mono(
                r.center().x,
                r.center().y,
                A::CENTER_CENTER,
                format!("{:02}", n + 1),
                15.,
                if active || hover { INK } else { PAPER },
            );
        }
        let importing = early || self.g.upgrade_from.iter().any(Option::is_some);
        self.text(
            left,
            y + 171.,
            A::LEFT_CENTER,
            if early {
                "Early charts  /  Originals stay untouched."
            } else if importing {
                "Keep this chart or try a fresh shelf for new terrain."
            } else if self.g.shelf == 0 {
                "One landing. Three shores. A bell between them."
            } else {
                "Each shelf holds its own expedition and workshop."
            },
            14.,
            if importing { JADE } else { PAPER },
        );
        for (j, a, title, help) in [
            (
                0,
                Action::Start(false),
                if self.g.available[0] {
                    "Continue expedition"
                } else {
                    "Begin expedition"
                },
                "ENTER",
            ),
            (
                1,
                Action::Start(true),
                if self.g.available[1] {
                    "Continue workshop"
                } else {
                    "Open workshop"
                },
                "B",
            ),
        ] {
            let r = rect(left, y + 191. + j as f32 * 64., 331., 52.);
            let label;
            let title = if early {
                match (j, self.g.classic_slots[j]) {
                    (_, None) => {
                        self.fill(r, alpha(INK, 154));
                        self.text(
                            r.left() + 19.,
                            r.center().y,
                            A::LEFT_CENTER,
                            if j == 0 {
                                "No early expedition"
                            } else {
                                "No early workshop"
                            },
                            16.,
                            MUTED,
                        );
                        continue;
                    }
                    (0, Some(false)) => "Import expedition copy",
                    (_, Some(false)) => "Import workshop copy",
                    (0, Some(true)) => "Continue early expedition",
                    (_, Some(true)) => "Continue early workshop",
                }
            } else if let Some(revision) = self.g.upgrade_from[j] {
                let mode = if j == 0 { "expedition" } else { "workshop" };
                // The two slots may point at completely different versions.
                // This is the same per-mode offer that save::start rechecks.
                label = format!("Copy {mode} from {revision}");
                label.as_str()
            } else {
                title
            };
            let hover = self.action(r, a);
            let fg = if j == 0 || hover { INK } else { PAPER };
            self.fill(
                r,
                if hover {
                    PAPER
                } else if j == 0 {
                    AMBER
                } else {
                    alpha(INK, 221)
                },
            );
            if j == 1 {
                self.outline(r, alpha(PALE, 125));
            }
            let record = self.g.records[j].as_ref().filter(|_| !early);
            let fresh = !early && self.g.upgrade_from[j].is_none() && !self.g.available[j];
            if fresh || record.is_some() {
                let detail = record.map_or_else(
                    || {
                        format!(
                            "QUICK START   /   SEED {}",
                            crate::chart_house::SEEDS[self.g.shelf]
                        )
                    },
                    |r| r.name.clone(),
                );
                self.text(
                    r.left() + 19.,
                    r.center().y - 9.,
                    A::LEFT_CENTER,
                    title,
                    17.,
                    fg,
                );
                self.mono(
                    r.left() + 19.,
                    r.center().y + 11.,
                    A::LEFT_CENTER,
                    detail,
                    12.,
                    fg,
                );
                let a = Action::Desk(crate::chart_house::Cmd::Begin(j == 1));
                let button = rect(r.right() + 8., r.top(), 149., r.height());
                let on = self.action(button, a);
                self.fill(button, if on { PAPER } else { alpha(INK, 230) });
                self.outline(button, if on { PAPER } else { alpha(JADE, 143) });
                self.text(
                    button.left() + 15.,
                    button.center().y,
                    A::LEFT_CENTER,
                    if fresh { "Customize" } else { "Rename" },
                    16.,
                    if on { DARK } else { PAPER },
                );
                self.mono(
                    button.right() - 14.,
                    button.center().y,
                    A::RIGHT_CENTER,
                    if j == 0 { "C" } else { "V" },
                    13.,
                    if on { INK } else { JADE },
                );
            } else {
                self.text(
                    r.left() + 19.,
                    r.center().y - 1.,
                    A::LEFT_CENTER,
                    title,
                    19.,
                    fg,
                );
            }
            self.mono(
                r.right() - 18.,
                r.center().y,
                A::RIGHT_CENTER,
                help,
                13.,
                fg,
            );
        }
        self.mono(
            left,
            y + 329.,
            A::LEFT_CENTER,
            if early {
                "EARLY MAP   /   Original shore layouts"
            } else {
                "WORKSHOP   /   All materials, free flight"
            },
            12.,
            PALE,
        );
        if self.g.classic_slots.iter().any(Option::is_some) {
            let h = self.action(rect(left + 182., y + 355., 183., 40.), Action::EarlyCharts);
            self.text(
                left + 186.,
                y + 375.,
                A::LEFT_CENTER,
                if early {
                    "L   Current voyages"
                } else {
                    "L   Earlier saves"
                },
                16.,
                if h { AMBER } else { JADE },
            );
        }
        for (x, a, s) in [
            (0., Action::Settings, "Options"),
            (111., Action::Quit, "Quit"),
        ] {
            let hover = self.action(rect(left + x - 4., y + 355., 95., 40.), a);
            self.text(
                left + x,
                y + 375.,
                A::LEFT_CENTER,
                s,
                16.,
                if hover { AMBER } else { PAPER },
            );
        }
        if self.g.notice <= 0. {
            self.mono(
                left,
                h - 27.,
                A::LEFT_CENTER,
                "IMPORT    /    DROP A VOYAGE JSON HERE TO COPY",
                11.,
                alpha(PALE, 216),
            );
        }
    }
    fn hud(&self, fps: f32, tri: usize, calls: usize, pending: usize) {
        let g = self.g;
        let center = self.mid;
        let h = center.y * 2.;
        let w = center.x * 2.;
        let building = g.has_reel();
        if building {
            if g.show_target() {
                self.winding_card();
            }
        } else {
            self.provision_card();
        }
        self.quick_bar();
        if g.prefs.hints && g.intro > 0. && !g.log.aboard && !building {
            let r = rect(21., 22., 228., 92.);
            self.fill(r, alpha(DARK, 189));
            self.mono(
                r.left() + 14.,
                r.top() + 15.,
                A::LEFT_CENTER,
                "FIELD NOTES    /    G",
                12.,
                AMBER,
            );
            for (i, line) in [
                "WASD   Move    ·    Space   Jump",
                "Hold left   Mine    ·    Right   Use",
                "E   Field kit    ·    F   Interact",
            ]
            .iter()
            .enumerate()
            {
                self.text(
                    r.left() + 14.,
                    r.top() + 36. + i as f32 * 20.,
                    A::LEFT_CENTER,
                    line,
                    13.4,
                    PAPER,
                );
            }
        }
        if g.prefs.hints
            || g.log.aboard
            || g.post.is_some()
            || g.log.pin.is_some()
            || g.bearings.abroad
            || g.world.realm != Realm::Sound
        {
            let dial = pt(w - 66., 66.);
            self.p.circle_filled(dial, 41., alpha(DARK, 178));
            self.p.circle_stroke(dial, 36., (1., alpha(PALE, 110)));
            for i in 0..24 {
                let angle = i as f32 * std::f32::consts::TAU / 24. - g.player.yaw;
                let n = v(angle.sin(), -angle.cos());
                self.line(
                    dial + n * 31.,
                    dial + n * 35.,
                    1.,
                    if i % 6 == 0 { PAPER } else { alpha(PALE, 108) },
                );
                if i % 6 == 0 {
                    let c = dial + n * 23.;
                    self.mono(
                        c.x,
                        c.y,
                        A::CENTER_CENTER,
                        ["N", "E", "S", "W"][i / 6],
                        11.,
                        if i == 0 { AMBER } else { PAPER },
                    );
                }
            }
            let to = g.world.gate().as_vec3() - g.player.p;
            let angle = to.x.atan2(-to.z) - g.player.yaw;
            let d = v(angle.sin(), -angle.cos());
            self.poly(&diamond(dial + d * 31., 4.), AMBER);
            self.pilot_hud(dial);
            self.post_dial(dial);
            self.poly(
                &[
                    dial - v(0., 10.),
                    dial + v(-5., 6.),
                    dial + v(0., 3.),
                    dial + v(5., 6.),
                ],
                PAPER,
            );
        }
        if g.prefs.hints && g.arrivals > 0. {
            let r = box_at(pt(center.x, 67.), 246., 60.);
            self.fill(r, alpha(DARK, 199));
            self.mono(
                r.center().x,
                r.top() + 16.,
                A::CENTER_CENTER,
                format!("S H O R E    {}", g.world.realm.ordinal()),
                11.,
                AMBER,
            );
            self.text(
                center.x,
                r.top() + 38.,
                A::CENTER_CENTER,
                g.world.realm.name(),
                20.,
                PAPER,
            );
            if !g.world.legacy() {
                self.label(
                    pt(center.x, r.bottom() + 19.),
                    if g.world.realm == Realm::Sound && g.world.edition.southern(g.world.seed) {
                        let district = crate::terrain::Trail::new(g.world.seed).district;
                        if (34.0..=58.0).contains(&g.player.p.z) && g.player.p.x.abs() <= 25. {
                            district.name()
                        } else if !g.bearings.abroad
                            && g.player.p.z.abs() < 34.
                            && g.player.p.x.abs() <= 25.
                        {
                            district.hint()
                        } else {
                            g.world.realm.landmark()
                        }
                    } else {
                        g.world.realm.landmark()
                    },
                    JADE,
                );
            }
        }
        if g.arrivals <= 0. && g.player.p.abs().max_element() > (crate::meridian::LIMIT - 24) as f32
        {
            self.label(
                pt(center.x, 46.),
                "Chart edge    /    Turn back or recall from pause",
                AMBER,
            );
        }
        self.navigation_hud();
        if g.navigator() {
            return;
        }
        let pet_offer = if !g.keys.left && !g.keys.right {
            g.offer()
        } else {
            None
        };
        if !g.log.aboard {
            self.cross(pet_offer.is_some());
        }
        if let Some(prompt) = pet_offer
            && g.prefs.hints
        {
            // Keep the companion unobscured, including in the spyglass.
            let caption = prompt.caption();
            let command = caption.strip_prefix("P   ");
            let message = command.unwrap_or(caption);
            let galley = self
                .p
                .layout_no_wrap(message.into(), FontId::proportional(14.), PAPER);
            let y = h * 0.57;
            let x = if command.is_some() { 60. } else { 33. };
            self.fill(
                rect(21., y - 18., x - 9. + galley.size().x, 36.),
                alpha(DARK, 220),
            );
            if command.is_some() {
                self.fill(rect(28., y - 11., 22., 22.), JADE);
                self.mono(39., y, A::CENTER_CENTER, "P", 14., DARK);
            }
            self.p
                .galley(pt(x, y - galley.size().y * 0.5), galley, PAPER);
        } else if g.show_target()
            && !g.keys.left
            && !building
            && let Some(hit) = g.focus
            && matches!(hit.k, Seedling | BerryBloom)
            && g.garden.contains_key(&g.site(hit.p))
        {
            self.root_card(hit, center, h);
        } else if g.prefs.hints
            && g.show_target()
            && (!building || g.keys.left)
            && let Some(hit) = g.focus
        {
            let machine;
            let subtitle = match hit.k {
                _ if crate::soundings::fixed(g.world.edition, g.world.realm, hit.p) => {
                    "Survey dial    /    N    Almanac"
                }
                k if k.device() => {
                    machine = g.device_action(hit.p, k);
                    machine.as_str()
                }
                Bunk => "RMB   Mark berth   ·   Choose a watch",
                Hearth if g.ready_basket(hit.p) => "RMB   Take batch   ·   or pulse outlet",
                _ if g.pack.active().kind == Grips && !g.keys.left => {
                    "W + Space   Climb rock and soil"
                }
                k if k.needs_pick() && !g.creative && g.pack.active().kind != Pick => {
                    "Equip a pick to mine"
                }
                Beacon => "F   Ring tidebell",
                Bush => "RMB   Pick roseberries",
                Bellglass => "Bellglass   ·   Sheds rain, lets light in",
                k if g.pack.active().kind == Berry
                    && hit.normal == glam::IVec3::Y
                    && crate::tending::soil(k) =>
                {
                    "Shift + right-click   ·   Plant berry"
                }
                Store => "RMB   Open coffer",
                Loom => "RMB   Use spindle",
                Hearth => "RMB   Use kiln",
                _ => hit.k.name(),
            };
            let offset = if hit.k.sprig() {
                (h * 0.134).clamp(72., 105.)
            } else {
                39.
            };
            let r = box_at(
                center + v(0., offset),
                (subtitle.len() as f32 * 7. + 27.).max(92.),
                24.,
            );
            self.fill(r, alpha(DARK, 186));
            self.text(
                r.center().x,
                r.center().y,
                A::CENTER_CENTER,
                subtitle,
                13.,
                PAPER,
            );
            if g.progress > 0. {
                self.fill(
                    rect(r.left(), r.bottom() - 2., r.width() * g.progress, 2.),
                    AMBER,
                );
            }
        } else if g.prefs.hints && g.near_bell() && !building {
            self.label(
                center + v(0., 41.),
                if g.can_ring() {
                    "F   Ring tidebell"
                } else {
                    "E   Craft a tuning fork"
                },
                PAPER,
            );
        }
        if !g.log.aboard
            && !building
            && let Some((_, fire)) = g.local_firing()
        {
            let offset = if let Some(id) = g.atlas.pin.filter(|_| !g.stats) {
                73. + 22. * RECIPES[usize::from(id)].parts.len() as f32
            } else {
                0.
            };
            let r = rect(
                21.,
                (if g.prefs.hints && g.intro > 0. {
                    123.
                } else {
                    22.
                }) + offset,
                253.,
                49.,
            );
            self.fill(r, alpha(DARK, 215));
            let note = if fire.left > 0. {
                format!("Kiln   ·   {}   {:.1} s", fire.stock.kind.name(), fire.left)
            } else if fire.automated {
                "Ready   ·   Pulse exit or F at kiln".into()
            } else {
                "Batch ready   ·   Free a slot".into()
            };
            self.text(
                r.left() + 11.,
                r.top() + 16.,
                A::LEFT_CENTER,
                note,
                14.,
                PAPER,
            );
            self.fill(rect(r.left() + 11., r.bottom() - 13., 231., 3.), SOOT);
            self.fill(
                rect(r.left() + 11., r.bottom() - 13., 231. * fire.fraction(), 3.),
                AMBER,
            );
        }
        if g.stats {
            let pos = g.player.p;
            let lines = [
                format!(
                    "{fps:0.1} fps   ·   {}k tris   ·   {calls} calls",
                    tri / 1000
                ),
                format!(
                    "{} patches   ·   {} dirty   ·   {:0.0} / {:0.0} / {:0.0}",
                    g.world.chunks.len(),
                    g.world.dirty.len() + pending,
                    pos.x,
                    pos.y,
                    pos.z
                ),
            ];
            for (i, line) in lines.iter().enumerate() {
                self.label(
                    pt(180., if building { 224. } else { 146. } + i as f32 * 34.),
                    line,
                    PAPER,
                );
            }
        }
    }
    fn post_dial(&self, dial: Pos2) {
        use crate::leaf::{Order, Sling};
        let g = self.g;
        let Some(s) = &g.post else {
            return;
        };
        let local = s.shore == g.world.realm;
        let at = s.at(g.player.p) - g.player.carry;
        let dist = at.length();
        let ink = if s.stuck { AMBER } else { rgb(0xff9f9e) };
        if local && dist > 0.6 {
            let angle = at.x.atan2(-at.z) - g.player.yaw;
            let arrow = v(angle.sin(), -angle.cos());
            let east = v(-arrow.y, arrow.x);
            let p = dial + arrow * 45.;
            self.poly(
                &[p - east * 4., p + arrow * 7., p + east * 4., p - arrow * 3.],
                DARK,
            );
            self.poly(
                &[p - east * 3., p + arrow * 6., p + east * 3., p - arrow * 2.],
                ink,
            );
        }
        let state = if !local {
            s.shore.name()
        } else if s.stuck {
            "Dry path needed"
        } else if g.log.aboard {
            "Ashore"
        } else if dist > 41. {
            "Come closer"
        } else {
            match s.order {
                Order::Stay => "Waiting",
                Order::Stow { .. } => "Packing",
                Order::Gather { reached, .. } => {
                    if reached > 0 {
                        "Picking"
                    } else {
                        "Harvesting"
                    }
                }
                Order::Heel if s.sling == Sling::Full => "Carrying three",
                Order::Heel if s.sling == Sling::None => "Needs two braids",
                Order::Heel => "Following",
            }
        };
        let r = rect(dial.x - 213., dial.y - 26., 154., 52.);
        self.fill(r, alpha(DARK, 207));
        let p = r.left_top() + v(11., 16.);
        self.mono(p.x, p.y, A::LEFT_CENTER, "P U R L", 12., ink);
        if local {
            let d = if dist >= 1000. {
                format!("{:.1} km", dist / 1000.)
            } else {
                format!("{dist:.1} m")
            };
            self.mono(r.right() - 10., p.y, A::RIGHT_CENTER, d, 11., PAPER);
        }
        self.text(p.x, p.y + 19., A::LEFT_CENTER, state, 12.5, PALE);
        if s.sling != Sling::None {
            for j in 0..3 {
                let b = pt(r.right() - 33. + 10. * j as f32, p.y + 19.);
                self.p.circle_stroke(b, 3.8, (1., rgb(0xd18075)));
                if s.sling == Sling::Full {
                    self.p.circle_filled(b, 3., ink);
                }
            }
        }
        if s.job_progress() > 0. {
            self.fill(
                rect(r.left(), r.bottom() - 2., r.width() * s.job_progress(), 2.),
                JADE,
            );
        }
    }
    fn guide(&self) {
        let g = self.g;
        self.shade();
        let r = box_at(self.mid, 834., 486.);
        self.panel(r);
        let x = r.left() + 29.;
        let y = r.top() + 28.;
        self.crest(pt(x + 18., y + 18.), 17., AMBER);
        self.text(x + 53., y + 15., A::LEFT_CENTER, "Field notes", 26., PAPER);
        self.button(
            rect(r.right() - 142., y, 113., 31.),
            Action::Resume,
            "G   Close",
            false,
        );
        self.button(
            rect(r.right() - 422., y, 134., 31.),
            Action::Plans,
            "J    Copper choir",
            false,
        );
        if g.world.realm == Realm::Sound {
            self.button(
                rect(r.right() - 279., y, 128., 31.),
                Action::Chart,
                "M    Pilot chart",
                false,
            );
        }
        self.button(
            rect(r.right() - 559., y, 128., 31.),
            Action::OpenAlmanac,
            "N    Almanac",
            false,
        );
        let dx = g.world.gate().as_vec3() - g.player.p;
        self.mono(
            x,
            y + 63.,
            A::LEFT_CENTER,
            format!(
                "TIDEBELL  ·  {:0.0} m     {} m {}     {} m {}   /   THE GOLD MARK ON YOUR DIAL",
                dx.length(),
                dx.x.abs().round(),
                if dx.x < 0. { "W" } else { "E" },
                dx.z.abs().round(),
                if dx.z < 0. { "N" } else { "S" }
            ),
            12.,
            AMBER,
        );
        let steps = [
            (
                g.pack.count(Reed) > 0 || g.visits != 1,
                "01    Make the tuning fork",
                "Salvage skiff cedar and cut three limestone for a pick.",
                "Make timber, braid rush fibre and mine sunstone.",
            ),
            (
                g.visits == 7,
                "02    Walk the seam",
                "Use F at a bell. Follow the stair west to the crystal organ,",
                if g.world.edition.repaired() {
                    "Bring six blocks. Build across the broken orchard bridge."
                } else {
                    "Then climb east past the little bridge to the orchard."
                },
            ),
            (
                g.pack.count(Prism) + g.pack.count(Flute) > 0 || g.solved,
                "03    Join the voices",
                "Bring a sunstone, blue crystal and wind opal to a spindle.",
                "Use E to combine them into a prism.",
            ),
            (
                g.solved,
                "04    Call the long flight",
                "Fire native copper beside a kiln. Bring the strip and prism",
                "to a spindle, make the whistle and play it with right-click.",
            ),
        ];
        for (i, (ok, title, a, b)) in steps.into_iter().enumerate() {
            let v0 = y + 108. + i as f32 * 78.;
            self.poly(&diamond(pt(x + 6., v0), 5.), if ok { JADE } else { AMBER });
            self.text(
                x + 22.,
                v0,
                A::LEFT_CENTER,
                title,
                17.,
                if ok { JADE } else { PAPER },
            );
            self.text(x + 22., v0 + 21., A::LEFT_CENTER, a, 14., PALE);
            self.text(x + 22., v0 + 39., A::LEFT_CENTER, b, 14., PALE);
        }
        self.mono(
            x,
            y + 399.,
            A::LEFT_CENTER,
            "THE LEAF POST   /   P WITH A NEARBY SKIPPER",
            11.6,
            JADE,
        );
        self.text(
            x,
            y + 417.,
            A::LEFT_CENTER,
            "Offer a berry, then two braids. P on fruit sends Purl to pick.",
            13.,
            PAPER,
        );
        self.text(
            x,
            y + 435.,
            A::LEFT_CENTER,
            "P to collect. Shift + P to wait or follow. Keep a dry path.",
            13.,
            PALE,
        );
        let right = x + 459.;
        self.line(
            pt(right - 20., y + 93.),
            pt(right - 20., y + 410.),
            1.,
            alpha(MUTED, 72),
        );
        for (i, realm) in Realm::all().into_iter().enumerate() {
            let v0 = y + 110. + i as f32 * 40.;
            self.icon(pt(right + 14., v0), realm.gem(), 13.);
            self.text(right + 41., v0, A::LEFT_CENTER, realm.name(), 16., PAPER);
            self.mono(
                r.right() - 26.,
                v0,
                A::RIGHT_CENTER,
                if g.world.realm == realm {
                    "HERE"
                } else if g.visits & (1 << i) > 0 {
                    "VISITED"
                } else {
                    "UNHEARD"
                },
                11.,
                if g.world.realm == realm { JADE } else { MUTED },
            );
        }
        if matches!(g.world.edition, crate::terrain::Edition::Districts(_)) {
            self.text(
                right,
                y + 211.,
                A::LEFT_CENTER,
                if g.world.realm == Realm::Sound {
                    "Beyond the east lamps: a working mill."
                } else {
                    "Read the charge. Aim and right-click to repel."
                },
                13.,
                JADE,
            );
        }
        let controls = if g.pack.active().kind == Bunk
            || g.focus
                .is_some_and(|h| h.k == Bunk && g.pack.active().kind != Reel)
        {
            [
                ("BERTH", "Build on firm ground"),
                ("LAMP", "Next to the berth"),
                ("ROOF", "Cover both squares"),
                ("STAND", "One tile beside it"),
                ("F", "Check the shelter"),
                ("ENTER", "Mark your return tile"),
                ("1 / 2", "Dawn or evening"),
                ("DELETE", "Release this mark"),
                ("ESC", "Cancel a watch"),
            ]
        } else if g.pack.active().kind == Reel {
            [
                ("REEL", "Joiner’s reel in hand"),
                ("F", "Turn the line"),
                ("SHIFT F", "Stand it upright"),
                ("X", "Timber, birch or stone"),
                ("WHEEL", "Length   ·   or [ and ]"),
                ("ENTER", "Lay   ·   or right click"),
                ("BKSP", "Lift   ·   or Shift + right"),
                ("LEFT", "Cut to break the tie"),
                ("1–9", "Return to ordinary tools"),
            ]
        } else {
            [
                ("WASD", "Move    ·    Space  Jump"),
                ("CTRL", "Sprint    ·    Shift  Crouch"),
                ("LEFT / U", "Mine   ·   Match / Shift+U refill"),
                ("RIGHT", "Use   ·   Shift  Place"),
                ("E / TAB", "Field kit    ·    Q  Drop"),
                ("C / H", "Zoom   ·   Hide HUD   /   F2 Tips"),
                ("L / N", "Recipe atlas    ·    Almanac"),
                ("F3 / F5", "Statistics    ·    Save"),
                ("ESC", "Pause, settings and recall"),
            ]
        };
        for (i, (key, label)) in controls.into_iter().enumerate() {
            let v0 = y + 238. + i as f32 * 23.;
            self.mono(right, v0, A::LEFT_CENTER, key, 12., AMBER);
            self.text(right + 93., v0, A::LEFT_CENTER, label, 14., PALE);
        }
    }
    fn pause(&self) {
        let g = self.g;
        let lost = g.pane == Pane::Lost;
        let (hint, choice) = if lost {
            g.return_caption()
        } else {
            (g.world.realm.name(), "")
        };
        self.shade();
        let r = box_at(self.mid, 415., if lost { 315. } else { 432. });
        self.panel(r);
        let c = self.mid.x;
        let y = r.top() + 35.;
        self.crest(pt(c, y + 12.), 22., AMBER);
        self.text(
            c,
            y + 71.,
            A::CENTER_CENTER,
            if lost { "The way back" } else { "At anchor" },
            31.,
            PAPER,
        );
        self.text(c, y + 108., A::CENTER_CENTER, hint, 15., PALE);
        let entries: &[(Action, &str)] = if lost {
            &[(Action::Recover, choice), (Action::Return, "Main menu")]
        } else {
            &[
                (Action::Resume, "Resume"),
                (Action::Journal, "Field notes"),
                (Action::Settings, "Options"),
                (Action::Recall, "Recall to landing"),
                (Action::Return, "Save and return to menu"),
            ]
        };
        for (i, &(a, t)) in entries.iter().enumerate() {
            self.button(
                rect(c - 148., y + 148. + 47. * i as f32, 296., 40.),
                a,
                t,
                i == 0,
            );
        }
    }
    fn settings(&self) {
        let g = self.g;
        let s = &g.prefs;
        self.shade();
        let r = box_at(self.mid, 576., 534.);
        self.panel(r);
        let x = r.left() + 27.;
        let y = r.top() + 23.;
        self.text(x, y + 14., A::LEFT_CENTER, "Options", 26., PAPER);
        self.button(
            rect(r.right() - 123., y, 96., 31.),
            if g.during_title {
                Action::Return
            } else {
                Action::Resume
            },
            "Done",
            true,
        );
        self.mono(x, y + 68., A::LEFT_CENTER, "RENDERING", 12., AMBER);
        self.mono(
            x + 522.,
            y + 68.,
            A::RIGHT_CENTER,
            format!(
                "DISTANT SCENERY    {} CHUNKS   /   LOD",
                crate::render::VISTA_CHUNKS
            ),
            12.,
            PALE,
        );
        for (i, mode) in ["Field", "Balanced", "Fine", "Native"]
            .into_iter()
            .enumerate()
        {
            self.button(
                rect(x + 132. * i as f32, y + 86., 126., 39.),
                Action::Quality(i as u8),
                mode,
                s.quality as usize == i,
            );
        }
        for (i, (text, num, dec, inc)) in [
            (
                "Near detail radius",
                format!("{} chunks", s.radius),
                Action::Radius(-2),
                Action::Radius(2),
            ),
            (
                "Vertical field of view",
                format!("{}°", s.fov),
                Action::Fov(-2),
                Action::Fov(2),
            ),
            (
                "Look sensitivity",
                format!("{}%", s.sensitivity),
                Action::Sensitivity(-5),
                Action::Sensitivity(5),
            ),
            (
                "Game volume",
                format!("{}%", s.volume),
                Action::Volume(-5),
                Action::Volume(5),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let t = y + 154. + i as f32 * 48.;
            self.text(x, t + 16., A::LEFT_CENTER, text, 16., PAPER);
            self.button(rect(x + 294., t, 41., 34.), dec, "−", false);
            self.button(rect(x + 481., t, 41., 34.), inc, "+", false);
            self.mono(x + 407., t + 16., A::CENTER_CENTER, num, 14., PALE);
        }
        self.text(x, y + 358., A::LEFT_CENTER, "Passing squalls", 16., PAPER);
        let forecast = if !s.weather {
            "Off · use tidewater to irrigate".to_owned()
        } else if g.during_title || g.world.realm != Realm::Sound {
            "Rain feeds open beds in Lantern Sound".to_owned()
        } else {
            let until = crate::squall::next_change(g.played);
            let label = if g.storm > crate::squall::SOAK {
                "Soaking rain ends"
            } else {
                "Open beds watered"
            };
            format!("{label} in {}:{:02} of play", until / 60, until % 60)
        };
        self.text(x, y + 377., A::LEFT_CENTER, forecast, 12.5, PALE);
        self.button(
            rect(x + 294., y + 349., 228., 34.),
            Action::Weather,
            if s.weather { "On" } else { "Off" },
            s.weather,
        );
        self.text(
            x,
            y + 415.,
            A::LEFT_CENTER,
            "Controls and suggestions",
            16.,
            PAPER,
        );
        self.text(
            x,
            y + 434.,
            A::LEFT_CENTER,
            "F2   Show tips while exploring",
            12.5,
            PALE,
        );
        self.button(
            rect(x + 294., y + 406., 228., 34.),
            Action::Hints,
            if s.hints { "On" } else { "Off" },
            s.hints,
        );
        self.mono(
            x,
            y + 469.,
            A::LEFT_CENTER,
            "FIELD: 700p    BALANCED: 960p    FINE: 1440p    NATIVE: FULL",
            11.,
            MUTED,
        );
    }
}
