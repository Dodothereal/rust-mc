//! A brass rule over the field of view. No miniature mock map: the division
//! labels are indices into the same validated span drawn in world space.
use super::*;
impl Canvas<'_> {
    pub(super) fn winding_badge(&self, c: Pos2, r: f32) {
        let d = |x: f32, y: f32| c + v(x * r, y * r);
        self.line(d(-0.03, 0.05), d(-0.67, 0.88), r * 0.27, rgb(0x9d5534));
        for j in 0..3 {
            let u = j as f32 * 0.124;
            self.line(
                d(-0.4 - u, 0.24 + u),
                d(-0.15 - u, 0.46 + u),
                r * 0.077,
                AMBER,
            );
        }
        let hub = d(0.015, -0.246);
        self.p.circle_filled(hub, r * 0.675, rgb(0x885336));
        self.p.circle_stroke(hub, r * 0.636, (r * 0.122, AMBER));
        self.p.circle_filled(hub, r * 0.49, rgb(0x184b52));
        for j in 0..6 {
            let a = std::f32::consts::TAU * j as f32 / 6. + 0.38;
            let u = v(a.cos(), a.sin());
            self.line(hub + u * r * 0.138, hub + u * r * 0.466, r * 0.092, JADE);
        }
        self.p.circle_filled(hub, r * 0.18, PAPER);
        self.line(hub, d(0.46, 0.22), r * 0.109, AMBER);
        self.p
            .circle_filled(d(0.46, 0.22), r * 0.137, rgb(0xffcc66));
        self.line(d(0.61, -0.32), d(0.82, 0.56), r * 0.162, rgb(0x40bca5));
        self.line(d(0.68, 0.57), d(0.93, 0.506), r * 0.115, PAPER);
    }
    pub(super) fn winding_card(&self) {
        let g = self.g;
        let tool = &g.spindle;
        let recent = g.joined();
        let plan = if recent.is_some() {
            None
        } else {
            g.line_view()
        };
        let back = recent.map_or_else(|| g.recovering(), |s| s.recover);
        let valid = recent.is_some() || plan.is_some_and(|p| p.warning.is_none());
        let shade = if valid {
            if back { AMBER } else { JADE }
        } else if plan.is_some() {
            rgb(0xff977e)
        } else {
            PALE
        };
        let span = recent.map(|s| s.span).or_else(|| plan.map(|p| p.span));
        let (stock, points, course) = span.map_or((tool.stock(), tool.len, tool.compass()), |s| {
            (s.material, s.len, s.compass())
        });
        let have = g.pack.count(stock);
        let x = 21.;
        let y = 22.;
        let w = 288.;
        let h = 180.;
        let a = rect(x, y, w, h);
        let left = x + 15.;
        let right = x + w - 15.;
        self.fill(a, alpha(DARK, 229));
        self.outline(a, alpha(PALE, 69));
        self.fill(rect(x, y, 3., h), shade);
        self.winding_badge(pt(x + 30., y + 27.), 15.);
        self.text(
            x + 54.,
            y + 20.,
            A::LEFT_CENTER,
            "Joiner’s reel",
            19.,
            PAPER,
        );
        self.mono(
            x + 54.,
            y + 38.,
            A::LEFT_CENTER,
            match (recent.is_some(), back) {
                (true, true) => "RECOVERED",
                (true, false) => "JOINED",
                (false, true) => "RECLAIM",
                (false, false) => "BUILD",
            },
            11.,
            shade,
        );
        self.mono(
            right,
            y + 20.,
            A::RIGHT_CENTER,
            format!("{}  /  {} m", course, points),
            12.,
            PAPER,
        );
        let bill = if g.creative {
            "Workshop".to_string()
        } else if back {
            format!("+{points}   /   {have} held")
        } else {
            format!("−{points}   /   {have} held")
        };
        self.mono(right, y + 38., A::RIGHT_CENTER, bill, 11., shade);
        let cell = (w - 30.) / 6.;
        for j in 0..6u8 {
            let at = left + f32::from(j) * cell;
            let ink = if j < points {
                if plan.is_some_and(|p| p.blocked != 0 && p.blocked & (1 << j) == 0) {
                    PALE
                } else {
                    shade
                }
            } else {
                rgb(0x4b6061)
            };
            self.fill(
                rect(at, y + 55., cell - 2., 12.),
                alpha(ink, if j < points { 218 } else { 64 }),
            );
            for tick in 0..4 {
                self.fill(
                    rect(
                        at + 4. + tick as f32 * (cell - 5.) / 4.,
                        y + 55.,
                        1.,
                        if tick == 0 { 7. } else { 3. },
                    ),
                    alpha(DARK, 200),
                );
            }
        }
        self.icon(pt(left + 8., y + 86.), stock, 10.);
        let first = match plan {
            Some(p) if p.warning.is_some() => p.warning.unwrap(),
            Some(_) if tool.held() => "Release to commit",
            Some(_) if back => "Intact · release to reclaim",
            Some(_) => stock.name(),
            None if recent.is_some() => stock.name(),
            None if back => "Aim at your intact line",
            None => "Aim at a solid edge",
        };
        self.text(
            left + 25.,
            y + 86.,
            A::LEFT_CENTER,
            first,
            14.,
            if valid { PAPER } else { shade },
        );
        if recent.is_none() && valid && !back && !tool.held() {
            self.mono(right, y + 86., A::RIGHT_CENTER, "X   Change", 11., JADE);
        }
        self.line(
            pt(left, y + 104.),
            pt(right, y + 104.),
            1.,
            alpha(MUTED, 62),
        );
        for (i, s) in [
            "F   Turn       Shift F   Upright",
            "Wheel   Length       X   Stock",
            "Right   Lay       Shift Right   Lift",
        ]
        .into_iter()
        .enumerate()
        {
            self.mono(
                left,
                y + 122. + i as f32 * 21.,
                A::LEFT_CENTER,
                s,
                11.8,
                if i == 2 { PAPER } else { PALE },
            );
        }
    }
}
