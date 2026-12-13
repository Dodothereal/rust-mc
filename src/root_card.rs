//! The player's target, not a crop timer of its own. Read the actual root
//! sample that decides the next growth pulse, including cover under a pane.
use super::*;
use crate::{
    tending::{FLOWER, FRUIT},
    world::Hit,
};

impl Canvas<'_> {
    pub(super) fn root_card(&self, target: Hit, center: Pos2, h: f32) {
        let g = self.g;
        let roots = g.roots(target.p);
        let stage = g.garden[&g.site(target.p)];
        let bloom = stage >= FLOWER;
        let water = roots.brine || roots.soaking;
        let tint = if water { rgb(0x84e1ff) } else { AMBER };
        let rate = roots.rate();
        let garden = box_at(center + v(0., (h * 0.136).clamp(76., 107.)), 239., 52.);
        self.fill(garden, alpha(DARK, 223));
        let x = garden.left() + 11.;
        let y = garden.top();
        let right = garden.right() - 11.;
        let root = if roots.brine {
            "Brine at roots".to_owned()
        } else if g.world.realm != Realm::Sound || !g.prefs.weather {
            "Dry soil".to_owned()
        } else if let Some(k) = roots.cover {
            if k == Bellglass {
                "Dry under Bellglass".to_owned()
            } else if k.canopy() {
                "Dry under leaves".to_owned()
            } else {
                "Dry under cover".to_owned()
            }
        } else {
            let until = crate::squall::next_change(g.played);
            let minutes = until / 60;
            let seconds = until % 60;
            if roots.soaking {
                format!("Rain-fed  ·  {minutes}:{seconds:02} left")
            } else {
                format!("Dry  ·  soak in {minutes}:{seconds:02}")
            }
        };
        let meter = rect(x, y + 40., right - x, 3.);
        self.fill(meter, SOOT);
        self.fill(
            rect(x, y + 40., meter.width() * stage as f32 / FRUIT as f32, 3.),
            tint,
        );
        self.poly(
            &diamond(
                pt(x + meter.width() * FLOWER as f32 / FRUIT as f32, y + 41.5),
                3.7,
            ),
            if bloom { PAPER } else { MUTED },
        );
        let status = if bloom {
            "In flower"
        } else {
            "Roseberry shoot"
        };
        self.text(x, y + 12.6, A::LEFT_CENTER, status, 14., PAPER);
        self.mono(
            right,
            y + 12.6,
            A::RIGHT_CENTER,
            format!("{rate}×"),
            13.,
            tint,
        );
        self.text(x, y + 28.6, A::LEFT_CENTER, root, 12.5, tint);
        let progress = stage as f32 / FRUIT as f32 * 100.;
        self.mono(
            right,
            y + 28.6,
            A::RIGHT_CENTER,
            if roots.moth {
                String::from("MOTH")
            } else {
                format!("{progress:.0}%")
            },
            11.7,
            PALE,
        );
    }
}
