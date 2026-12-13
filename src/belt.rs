//! Nine quick pockets and two distinct cut-metal gauges. These are native
//! pixel designs drawn in the same point coordinate space as the field kit.
use super::*;
const HEART: [&[u8; 9]; 8] = [
    b".##...##.",
    b"#++#.#++#",
    b"#+@+#+@+#",
    b"#+++++++#",
    b".#+++++#.",
    b"..#+++#..",
    b"...#+#...",
    b"....#....",
];
const LOAF: [&[u8; 9]; 8] = [
    b"....####.",
    b"...#+@@+#",
    b"..#++#++#",
    b".#+@++#+#",
    b"#+++#++#.",
    b"#++++##..",
    b".###++#..",
    b"...###...",
];

impl Canvas<'_> {
    fn badge(mesh: &mut egui::Mesh, start: Pos2, f: f32, ration: bool, pixel: f32) {
        let data = if ration { &LOAF } else { &HEART };
        let pigment = if ration { rgb(0xf4ac45) } else { rgb(0xf66555) };
        let base = if ration { rgb(0xad622b) } else { rgb(0xb13738) };
        let lit = if ration { rgb(0xffeb9a) } else { rgb(0xffb69b) };
        // Solid spans, rather than a separate draw for every unlit pixel.
        for (row, line) in data.iter().enumerate() {
            let color = |index: usize| match line[index] {
                b'.' => C::TRANSPARENT,
                b'#' => rgb(0x161e23),
                _ if index as f32 >= (7. * f).round() + 1. => rgb(0x504140),
                b'@' => lit,
                _ if row > 4 => base,
                _ => pigment,
            };
            let mut first = 0;
            while first < 9 {
                let c = color(first);
                let mut end = first + 1;
                while end < 9 && color(end) == c {
                    end += 1;
                }
                if c != C::TRANSPARENT {
                    mesh.add_colored_rect(
                        rect(
                            start.x + pixel * first as f32,
                            start.y + pixel * row as f32,
                            pixel * (end - first) as f32,
                            pixel,
                        ),
                        c,
                    );
                }
                first = end;
            }
        }
    }

    pub(super) fn quick_bar(&self) {
        let g = self.g;
        let native = self.p.ctx().pixels_per_point();
        let q = tray::pitch(self.mid, native);
        let snap = |f: f32| (f * native).round() / native;
        let at = pt(snap(self.mid.x - 90. * q), snap(self.mid.y * 2. - 23. * q));
        let base = |x: f32, y: f32| at + v(x, y) * q;
        let fill = |x: f32, y: f32, w: f32, h: f32, c: C| {
            self.flat(Rect::from_min_size(base(x, y), v(w, h) * q), c)
        };
        let charcoal = rgb(0x191c24);
        let rails = |x: f32, n: f32| {
            fill(x - 2., -2., n + 4., 24., alpha(charcoal, 228));
            fill(x - 1., -1., n + 2., 22., rgb(0xafaead));
            fill(x, 0., n, 20., rgb(0x525354));
            fill(x, 1., n, 19., rgb(0x858781));
            fill(x, 19., n, 1., rgb(0xd0cec1));
            for i in [x - 1., x + n] {
                fill(i, 0., 1., 20., rgb(0xa6a7a4));
            }
        };
        let socket = |x: f32, s: Stack, active: bool| {
            fill(x, 0., 20., 20., charcoal);
            fill(
                x + 1.,
                1.,
                18.,
                18.,
                if active { rgb(0x475c59) } else { rgb(0x34383b) },
            );
            if active {
                // Enamel corner caps close in the instant the slot changes.
                // The old prop's wrist can still travel out independently.
                fill(x - 2., -2., 24., 24., charcoal);
                fill(x - 1., -1., 22., 22., rgb(0x9da7a4));
                fill(x - 1., -1., 21., 21., rgb(0xfcf9e1));
                fill(x + 1., 1., 18., 18., rgb(0x465955));
                for edge in [x - 1., x + 16.] {
                    fill(edge, -2., 5., 1., rgb(0xc8f4dd));
                    fill(edge, 21., 5., 1., rgb(0x69b59c));
                }
            }
            self.parcel(base(x + 10., 10.), s, q);
        };
        rails(0., 180.);
        for (i, &item) in g.pack.slots[..BELT].iter().enumerate() {
            if i == g.pack.selected {
                continue;
            }
            socket(i as f32 * 20., item, false);
            if i > 0 {
                fill(i as f32 * 20. - 1., 1., 1., 18., rgb(0x777d7c));
            }
        }
        let x = g.pack.selected as f32 * 20.;
        socket(x, g.pack.active(), true);
        let left = g.pack.gear[crate::wardrobe::LEFT];
        if !left.empty() {
            rails(-28., 20.);
            socket(-28., left, false);
        }
        let diving = !g.creative && g.player.air < 11.95;
        let armour = g.pack.protection();
        if !g.creative {
            // Batch the pips, including isolated glints. A one-pixel square
            // sent as a strokeless UI rect can tessellate to an empty line.
            let mut marks = egui::Mesh::default();
            let span_budget = 20 * 36;
            marks.reserve_triangles(span_budget * 2);
            marks.reserve_vertices(span_budget * 4);
            for i in 0..10 {
                let x = i as f32 * 9.;
                let jitter = if g.player.health < 6. && (g.time * 10. + i as f32 * 1.6).cos() > 0.68
                {
                    -1.
                } else {
                    0.
                };
                Self::badge(
                    &mut marks,
                    base(-1. + x, -12. + jitter),
                    (g.player.health * 0.5 - i as f32).clamp(0., 1.),
                    false,
                    q,
                );
                Self::badge(
                    &mut marks,
                    base(172. - x, -12.),
                    (g.player.food * 0.5 - i as f32).clamp(0., 1.),
                    true,
                    q,
                );
                if armour > 0 {
                    let lit = i < armour;
                    let face = if lit { rgb(0xa8d8ca) } else { rgb(0x44464b) };
                    fill(x, -21., 7., 6., charcoal);
                    fill(x + 1., -15., 5., 1., charcoal);
                    fill(x + 1., -20., 5., 4., face);
                    fill(x + 2., -16., 3., 1., face);
                    if lit {
                        fill(x + 1., -20., 4., 1., C::WHITE);
                        fill(x + 3., -19., 2., 3., rgb(0x53817d));
                    }
                }
                if diving && g.player.air > 1.2 * i as f32 {
                    fill(174. - x, -21., 5., 7., charcoal);
                    fill(173. - x, -20., 7., 5., charcoal);
                    fill(174. - x, -20., 5., 5., rgb(0x66afdd));
                    fill(175. - x, -20., 2., 2., rgb(0xe6ffff));
                }
            }
            self.p.add(Shape::mesh(marks));
        } else if g.prefs.hints {
            self.label(
                base(90., -11.),
                if g.player.flying {
                    "Flying    V  Land     B  Materials"
                } else {
                    "Workshop    V  Fly     B  Materials"
                },
                JADE,
            )
        }
        let caption = if diving || armour > 0 {
            -29.
        } else if g.creative && !g.prefs.hints {
            -9.
        } else {
            -20.
        };
        if g.notice > 0. {
            self.label(base(90., caption), &g.toast, PAPER);
        } else if g.lift > 0.01 && !g.pack.active().empty() {
            let name = g.pack.active().kind.name();
            let x = (90. - inlay::len(name) * 0.5).round();
            self.lettering(base(x + 1., caption - 3.), name, q, charcoal);
            self.lettering(base(x, caption - 4.), name, q, C::WHITE);
        }
        if g.progress > 0. && !g.prefs.hints {
            let at = self.mid + v(0., 6. * q);
            self.flat(box_at(at, 16. * q, 2. * q), alpha(DARK, 174));
            self.flat(
                rect(
                    at.x - 7. * q,
                    at.y - 0.5 * q,
                    (14. * g.progress).ceil() * q,
                    q,
                ),
                rgb(0x8be4c4),
            );
        }
    }
    pub(super) fn cross(&self, pet: bool) {
        let px = self.p.ctx().pixels_per_point();
        let n = (tray::pitch(self.mid, px) * px * 0.73).round().max(1.) / px;
        let c = pt(
            (self.mid.x * px).round() / px,
            (self.mid.y * px).round() / px,
        );
        let colour = if pet { JADE } else { C::WHITE };
        for direction in [v(1., 0.), v(-1., 0.), v(0., 1.), v(0., -1.)] {
            let pos = c + direction * 3.5 * n;
            let size = v(1. + direction.x.abs() * 3., 1. + direction.y.abs() * 3.) * n;
            let r = Rect::from_center_size(pos, size);
            self.flat(r.expand(1. / px), alpha(rgb(0x16212a), 155));
            self.flat(r, colour);
        }
        self.flat(box_at(c, 2. / px, 2. / px), colour);
    }
}
