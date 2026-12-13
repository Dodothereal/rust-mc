//! A cutaway watch card, painted from the same six tests as the return.
use super::*;
use crate::sim::first_light::{Cmd, Survey};
use std::f32::consts::TAU;

fn dial(day: f32) -> String {
    let minutes = (day.rem_euclid(1.) * 1440.).floor() as u32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
impl Canvas<'_> {
    fn sun_arc(&self, x: f32, y: f32, w: f32, h: f32, clock: f32) {
        let now = clock.rem_euclid(1.);
        let at = |t: f32| pt(x + w * t, y + ((t - 0.25) * TAU).sin() * -h);
        let point = at(now);
        self.line(pt(x, y), pt(x + w, y), 1., alpha(PALE, 78));
        for n in 0..=24 {
            let at = x + n as f32 * w / 24.;
            let tall = if n % 6 == 0 { 4. } else { 1.5 };
            self.line(pt(at, y - tall), pt(at, y + tall), 1., MUTED);
        }
        let c = if point.y <= y { AMBER } else { PALE };
        for n in 0..108 {
            let t = n as f32 / 108.;
            let col = if (0.25..0.75).contains(&t) {
                AMBER
            } else {
                PALE
            };
            self.line(
                at(t),
                at((n + 1) as f32 / 108.),
                1.4,
                alpha(col, if t < now { 200 } else { 77 }),
            );
        }
        self.p.circle_filled(point, 9., alpha(c, 35));
        self.p.circle_filled(point, 5., c);
        if point.y > y {
            self.p.circle_filled(point + v(2.4, -1.7), 4.3, INK);
        }
    }
    fn shelter_diagram(&self, x: f32, y: f32, report: Option<Survey>) {
        let on = |f: fn(Survey) -> bool| report.is_some_and(f);
        let sx = |a: f32| x + a;
        let sy = |b: f32| y + b;
        let line = |a: f32, b: f32, c: f32, d: f32, col: C| {
            self.line(pt(sx(a), sy(b)), pt(sx(c), sy(d)), 1.6, col)
        };
        let timber = |a: f32, b: f32, w: f32, h: f32, good: bool| {
            let r = rect(sx(a), sy(b), w, h);
            self.fill(r, if good { C::from_rgb(151, 88, 49) } else { SOOT });
            self.outline(r, if good { AMBER } else { MUTED });
            for i in [3., w - 4.] {
                self.p.circle_filled(
                    pt(sx(a + i), sy(b + h * 0.5)),
                    1.,
                    if good { PAPER } else { MUTED },
                );
            }
        };
        let open = on(|s| s.clear && s.exit.is_some());
        let shelter = on(|s| s.roof);
        let ready = on(|s| s.lamp);
        let col = if open { JADE } else { MUTED };
        self.fill(rect(x, y, 271., 174.), DARK);
        for j in 1..8 {
            for i in 1..13 {
                self.p.circle_filled(
                    pt(sx(20. * i as f32), sy(20. * j as f32)),
                    0.85,
                    alpha(MUTED, 61),
                );
            }
        }
        timber(65., 35., 65., 13., shelter);
        timber(132., 35., 65., 13., shelter);
        timber(65., 142., 65., 13., on(|s| s.bunk));
        timber(132., 142., 65., 13., on(|s| s.footing));
        timber(199., 142., 53., 13., on(|s| s.exit.is_some()));
        let hinge = if ready { AMBER } else { MUTED };
        if ready {
            for i in [18., 29., 40.] {
                self.p
                    .circle_filled(pt(sx(50.), sy(88.)), i, alpha(AMBER, 19));
            }
        }
        self.fill(
            rect(sx(39.), sy(77.), 22., 22.),
            if ready { AMBER } else { SOOT },
        );
        self.outline(rect(sx(39.), sy(77.), 22., 22.), hinge);
        for b in [78., 97.] {
            line(36., b, 64., b, hinge);
        }
        if ready {
            self.p.circle_filled(pt(sx(50.), sy(88.)), 5., PAPER);
        }
        self.fill(rect(sx(68.), sy(101.), 59., 39.), C::from_rgb(101, 58, 50));
        self.fill(rect(sx(68.), sy(98.), 59., 15.), C::from_rgb(180, 79, 51));
        self.fill(rect(sx(68.), sy(98.), 18., 15.), PAPER);
        for a in [87., 111.] {
            line(a, 98., a, 139., AMBER);
        }
        for b in [120., 128.] {
            line(70., b, 125., b, alpha(AMBER, 107));
        }
        self.p.circle_filled(pt(sx(163.), sy(80.)), 9., col);
        line(163., 92., 163., 114., col);
        line(163., 114., 153., 138., col);
        line(163., 114., 173., 138., col);
        line(163., 96., 149., 111., col);
        line(163., 96., 177., 111., col);
        line(194., 108., 235., 108., col);
        line(224., 97., 235., 108., col);
        line(224., 119., 235., 108., col);
        self.mono(
            sx(131.),
            sy(18.),
            A::CENTER_CENTER,
            "CROSS SECTION   /   2–3 HIGH",
            11.,
            MUTED,
        );
    }
    pub(super) fn watch_card(&self) {
        let g = self.g;
        let clock = g.watch_clock();
        if let Some(target) = g.watch.turn {
            let r = box_at(pt(self.mid.x, self.mid.y * 2. - 72.), 438., 104.);
            self.panel(r);
            let x = r.left() + 20.;
            let y = r.top() + 21.;
            self.mono(
                x,
                y,
                A::LEFT_CENTER,
                if target == Cmd::Dawn {
                    "DAWN WATCH"
                } else {
                    "EVENING WATCH"
                },
                13.,
                AMBER,
            );
            self.mono(x, y + 30., A::LEFT_CENTER, dial(clock), 24., PAPER);
            self.mono(x, y + 61., A::LEFT_CENTER, "ESC   CANCEL", 11., PALE);
            self.sun_arc(x + 125., y + 21., 260., 22., clock);
            self.fill(rect(x + 125., y + 62., 260., 2.), SOOT);
            self.fill(rect(x + 125., y + 62., 260. * g.watch.progress, 2.), AMBER);
            return;
        }
        self.shade();
        let card = box_at(self.mid, 680., 495.);
        self.panel(card);
        let x = card.left() + 27.;
        let y = card.top() + 23.;
        self.crest(pt(x + 18., y + 16.), 18., AMBER);
        self.text(x + 54., y + 15., A::LEFT_CENTER, "First Light", 28., PAPER);
        self.mono(
            x + 230.,
            y + 17.,
            A::LEFT_CENTER,
            format!("{}  /  LANTERN BERTH", dial(clock)),
            12.,
            AMBER,
        );
        self.button(
            rect(x + 512., y, 114., 32.),
            Action::Watch(Cmd::Back),
            "Esc   Close",
            false,
        );
        self.line(pt(x, y + 52.), pt(x + 626., y + 52.), 1., alpha(MUTED, 60));
        let state = g.proposed_berth().map(|(_, status)| status);
        self.shelter_diagram(x, y + 71., state);
        self.mono(
            x + 295.,
            y + 80.,
            A::LEFT_CENTER,
            "SHELTER CHECK",
            12.,
            AMBER,
        );
        for (i, (name, yes)) in [
            ("Firm block under the berth", state.is_some_and(|s| s.bunk)),
            ("Level tile beside it", state.is_some_and(|s| s.footing)),
            (
                if g.post.is_some() {
                    "Two air spaces clear of Purl"
                } else {
                    "Two air spaces on your tile"
                },
                state.is_some_and(|s| s.clear),
            ),
            ("Lantern beside the berth", state.is_some_and(|s| s.lamp)),
            ("Built roof over both tiles", state.is_some_and(|s| s.roof)),
            ("A level way out", state.is_some_and(|s| s.exit.is_some())),
        ]
        .into_iter()
        .enumerate()
        {
            let row = y + 106. + i as f32 * 25.25;
            let col = if yes { JADE } else { MUTED };
            self.mono(
                x + 296.,
                row,
                A::LEFT_CENTER,
                if yes { "OK" } else { "--" },
                12.,
                col,
            );
            self.text(
                x + 330.,
                row,
                A::LEFT_CENTER,
                name,
                15.,
                if yes { PAPER } else { PALE },
            );
        }
        let ok = state.is_some_and(Survey::good);
        let reason = state.map_or(
            "Stand on level ground one square beside the berth.",
            Survey::reason,
        );
        self.text(
            x,
            y + 269.,
            A::LEFT_CENTER,
            reason,
            16.,
            if ok { JADE } else { AMBER },
        );
        let action = |offset, width, cmd, label, enabled, highlight| {
            let r = rect(x + offset, y + 295., width, 40.);
            if enabled {
                self.button(r, Action::Watch(cmd), label, highlight)
            } else {
                self.outline(r, alpha(MUTED, 55));
                self.text(
                    r.center().x,
                    r.center().y,
                    A::CENTER_CENTER,
                    label,
                    15.,
                    alpha(MUTED, 149),
                );
            }
        };
        action(
            0.,
            222.,
            Cmd::Moor,
            if g.marked_here() {
                "Enter   Reset return"
            } else {
                "Enter   Mark return"
            },
            ok,
            true,
        );
        action(230., 126., Cmd::Dawn, "1   Dawn", ok, false);
        action(364., 126., Cmd::Dusk, "2   Evening", ok, false);
        action(
            498.,
            128.,
            Cmd::Clear,
            "Del   Unmark",
            g.marked_here(),
            false,
        );
        self.line(
            pt(x, y + 355.),
            pt(x + 626., y + 355.),
            1.,
            alpha(MUTED, 60),
        );
        self.mono(
            x,
            y + 379.,
            A::LEFT_CENTER,
            if let Some(b) = g.berth {
                let t = b.feet();
                format!(
                    "{}   /   {}   /   {}  {}  {}",
                    if g.marked_here() {
                        "MARKED HERE"
                    } else {
                        "MARKED ELSEWHERE"
                    },
                    b.shore.name().to_ascii_uppercase(),
                    t.x,
                    t.y,
                    t.z
                )
            } else {
                "NO MARK".to_string()
            },
            12.,
            AMBER,
        );
        self.text(
            x,
            y + 404.,
            A::LEFT_CENTER,
            "Set one return tile for this chart. It only works on this shore after a loss.",
            15.,
            PALE,
        );
        self.text(
            x,
            y + 428.,
            A::LEFT_CENTER,
            "A watch turns the sky only. No new crops, healing or extra kiln time.",
            15.,
            PALE,
        );
    }
}
