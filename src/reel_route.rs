//! The toll bridge. An empty expedition, not the native control fixture.
//! Only drawn controls, pointer motion and the real gamepad-free client
//! path. The pathfinder has no knowledge of the filming coordinates.
use super::*;
use crate::{
    chart_house::SEEDS,
    leaf::{Offer, Order, Sling},
    reel::Span,
    save,
    terrain::focus_box,
};
use glam::ivec3;

impl Voyage {
    fn receipt(&mut self, label: &str) -> Result<()> {
        let kit = self.c.g.pack.slots.clone();
        let runs = self.c.g.joinery.clone();
        let skipper = self.purl()?;
        let shelf = self.c.g.shelf;
        let place = save::shelf_path(&self.folder.join("charted-shelves"), shelf);
        self.close_chart()?;
        let path = save::file(&place, false);
        let bytes = std::fs::read(path)?;
        let disk: serde_json::Value = serde_json::from_slice(&bytes)?;
        ensure!(
            disk["revision"] == save::SCHEMA
                && disk["joinery"] == serde_json::to_value(&runs)?
                && disk["pack"]["slots"] == serde_json::to_value(&kit)?
                && serde_json::from_value::<crate::leaf::Post>(disk["post"].clone())? == skipper,
            "Save did not include both stock and span or the same skipper"
        );
        std::fs::write(self.folder.join(format!("{label}.json")), bytes)?;
        self.still(label)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(13)?;
        let g = &self.c.g;
        ensure!(
            g.pane == Pane::Play
                && g.shelf == shelf
                && g.pack.slots == kit
                && g.joinery == runs
                && self.purl()?.sling == skipper.sling
        );
        ensure!(
            runs.iter()
                .all(|s| s.cells().all(|p| g.world.get(p) == s.material))
        );
        self.note(&format!(
            "Reloaded {} ties and {} timber from shelf 04",
            runs.len(),
            g.pack.count(Boards)
        ));
        Ok(())
    }
    fn aim_edge(&mut self, p: IVec3) -> Result<()> {
        let edge = if p.x == 4 { 0.92 } else { 0.5 };
        self.turn(p.as_vec3() + vec3(edge, -0.01, 0.5), 21)?;
        self.rest(10)?;
        let aim = self.c.g.focus.context("No face in reach")?;
        ensure!(aim.p + aim.normal == p, "Wrong face at {p:?}: {aim:?}");
        Ok(())
    }
    fn step_up(&mut self, x: f32, z: f32) -> Result<()> {
        self.turn(vec3(x, self.c.g.player.eye().y - 0.39, z), 16)?;
        self.c.physical_key(KeyW, true);
        self.tap(Space)?;
        for _ in 0..28 {
            let at = self.c.g.player.p;
            if vec2(at.x - x, at.z - z).length() < 0.31 {
                break;
            }
            self.tick()?;
        }
        self.c.physical_key(KeyW, false);
        self.rest(13)?;
        let at = self.c.g.player.p;
        self.note(&format!("Step up to {x} / {z}"));
        ensure!(
            vec2(at.x - x, at.z - z).length() < 0.57 && self.c.g.player.floor,
            "Could not reach an upper run {x} / {z} from {at:?}"
        );
        Ok(())
    }
    fn wind_line(&mut self, label: &str, mouse: bool, lift: bool) -> Result<Span> {
        let v = self.c.g.line_view().context("No visible line")?;
        ensure!(
            v.warning.is_none() && v.recover == lift && v.span.material == Boards,
            "Not a paid timber line: {v:?}"
        );
        let line = v.span;
        let count = self.c.g.pack.count(Boards);
        let stamp = self.c.g.world.stamp;
        let action = |c: &mut Client, down| {
            if mouse {
                c.button(Right, down)
            } else {
                c.physical_key(Enter, down)
            }
        };
        action(&mut self.c, true);
        self.rest(17)?;
        ensure!(
            self.c.g.spindle.held()
                && self.c.g.pack.count(Boards) == count
                && self.c.g.world.stamp == stamp,
            "Press moved stock or terrain"
        );
        self.still(&format!("wind-{label}"))?;
        action(&mut self.c, false);
        let change = i32::from(line.len) * if lift { 1 } else { -1 };
        ensure!(
            i32::from(self.c.g.pack.count(Boards)) == i32::from(count) + change
                && self.c.g.world.stamp == stamp + u64::from(line.len)
                && self.c.g.joinery.contains(&line) != lift
                && line
                    .cells()
                    .all(|p| self.c.g.world.get(p) == if lift { Air } else { Boards }),
            "Stock and terrain did not settle together"
        );
        self.note(&format!(
            "{label}  / {:?}  / timber {} → {}",
            line,
            count,
            self.c.g.pack.count(Boards)
        ));
        self.rest(7)?;
        self.still(&format!("stroke-{label}"))?;
        self.rest(23)?;
        Ok(line)
    }
    fn plot_messenger(&mut self) -> Result<()> {
        // Observe the actual simulated crossing and save all positions, not
        // selected frames. The camera follows with bounded *relative* look.
        let mut trace =
            String::from("frame,time,x,y,z,foot_x,foot_y,foot_z,order,sling,metres_per_frame\n");
        let mut furthest = 0.0_f32;
        let mut old = self.purl()?.at(Vec3::ZERO);
        let mut outbound = 0_u8;
        let mut inbound = 0_u8;
        let mut singled = false;
        let mut packed = false;
        let mut reached = false;
        let mut returning = false;
        for _ in 0..780 {
            let s = self.purl()?;
            let pos = s.at(Vec3::ZERO);
            let delta = old.distance(pos);
            ensure!(
                delta < 0.324,
                "Purl moved discontinuously at {}: {old:?}→{pos:?}",
                self.frame
            );
            furthest = furthest.max(delta);
            old = pos;
            let [x, y, z] = s.feet;
            let phase = match s.order {
                Order::Stay => "stay",
                Order::Heel => "heel",
                Order::Gather { .. } => "gather",
                Order::Stow { .. } => "stow",
            };
            trace.push_str(&format!(
                "{},{:.5},{:.7},{:.7},{:.7},{x},{y},{z},{phase},{:?},{delta:.7}\n",
                self.frame,
                self.frame as f32 * DT,
                pos.x,
                pos.y,
                pos.z,
                s.sling
            ));
            if (5..=8).contains(&x) && z == 33 && y == 6 {
                ensure!(
                    self.c.g.world.get(ivec3(x, 5, z)) == Boards
                        && self.c.g.world.get(ivec3(x, 4, z)) == Tide,
                    "Path not actually over water"
                );
                if s.sling == Sling::Full {
                    inbound |= 1 << (x - 5);
                    if x == 7 && !returning {
                        self.log_post("cargo-over-the-water")?;
                        returning = true;
                    }
                } else {
                    outbound |= 1 << (x - 5);
                    if x == 6 && !singled {
                        self.log_post("crossing-the-channel")?;
                        singled = true;
                    }
                }
            }
            if !reached && matches!(s.order, Order::Gather { reached: 5.., .. }) {
                reached = true;
                self.log_post("the-far-bank")?;
            }
            if !packed && matches!(s.order, Order::Stow { tick: 38.., .. }) {
                packed = true;
                self.log_post("loading-the-panniers")?;
            }
            if s.sling == Sling::Full && !s.moving() && pos.distance(self.c.g.player.p) < 2.4 {
                break;
            }
            let player = &self.c.g.player;
            let mut next = player.clone();
            next.face(pos + Vec3::Y * 0.34);
            let azimuth = (next.yaw - player.yaw + PI).rem_euclid(TAU) - PI;
            let pitch = next.pitch - player.pitch;
            let scale = self.c.g.prefs.sensitivity as f32 * 0.000023;
            self.c.g.look(
                (azimuth * 0.24).clamp(-0.087, 0.087) / scale,
                (-pitch * 0.24).clamp(-0.057, 0.057) / scale,
            );
            self.c
                .physical_key(KeyC, pos.distance(self.c.g.player.p) > 5.5);
            self.tick()?;
        }
        self.c.physical_key(KeyC, false);
        std::fs::write(self.folder.join("steps.csv"), trace)?;
        self.note(&format!("Four submerged cells: out {outbound:04b} / back {inbound:04b} / largest step {furthest:.7} m at 30 Hz"));
        ensure!(
            outbound == 15
                && inbound == 15
                && reached
                && packed
                && self.purl()?.sling == Sling::Full,
            "Not a complete round trip: {:?}",
            self.purl()?
        );
        self.greet(16)?;
        self.rest(18)?;
        self.log_post("back-with-the-harvest")?;
        ensure!(self.c.g.offer() == Some(Offer::Take), "Purl not in reach");
        let berry = self.c.g.pack.count(Berry);
        self.tap(KeyP)?;
        self.rest(21)?;
        ensure!(self.c.g.pack.count(Berry) == berry + 3 && self.purl()?.sling == Sling::Woven);
        self.log_post("one-full-basket")?;
        Ok(())
    }
    pub(super) fn reel_route(&mut self) -> Result<()> {
        self.note("The Joiner’s Reel · fresh fourth shelf · stock taken from the wreck, real movement and UI only.");
        self.rest(25)?;
        self.choose(Action::Shelf(3), Left)?;
        self.tap(KeyC)?;
        self.rest(24)?;
        self.still("chart-four")?;
        let marsh = self.take_chart(SEEDS[3])?;
        self.still("empty-belt")?;
        self.tap(KeyG)?;
        self.rest(33)?;
        self.still("field-notes")?;
        self.tap(KeyG)?;
        self.welcome_purl(ivec3(2, 16, 0))?;
        self.tap(Digit8)?;
        self.walk(-1.35, 2.1)?;
        self.turn(vec3(-6.5, 18.3, 3.5), 21)?;
        self.still("the-wreck")?;
        for z in [2, 3, 4] {
            self.harvest(ivec3(-3, 16, z), Rush)?;
        }
        for (x, at) in [(-4, -2.6), (-5, -4.2), (-6, -3.0)] {
            self.harvest(ivec3(x, 16, 2), Cedar)?;
            self.walk(at, 2.5)?;
        }
        self.craft(&[(0, 3), (3, 3)])?;
        ensure!(self.c.g.pack.count(Boards) == 12 && self.c.g.pack.count(Ribbon) == 3);
        self.equip(Ribbon)?;
        self.walk(0.5, 2.05)?;
        self.greet(21)?;
        self.rest(16)?;
        ensure!(
            self.c.g.offer() == Some(Offer::Tie),
            "Sling: {:?} position {:?}",
            self.c.g.offer(),
            self.purl()?
        );
        self.tap(KeyP)?;
        self.rest(20)?;
        self.log_post("leaving-the-yard")?;
        self.post_whistle()?;
        self.tap(Digit8)?;
        self.walk(0.5, 5.5)?;
        for z in [13, 18, 24, 36, 40, 43] {
            self.step_south(marsh, z)?;
        }
        self.log_post("the-marsh-has-a-spindle")?;
        let (mx, my) = marsh.track(43);
        self.walk((mx + 3 * marsh.hand) as f32 + 0.5, 43.5)?;
        self.turn(
            vec3(
                (mx + 3 * marsh.hand) as f32 + 0.5,
                (my + 1) as f32 + 0.6,
                45.5,
            ),
            21,
        )?;
        self.still("in-the-loft")?;
        self.craft(&[(44, 1)])?;
        ensure!(
            self.c.g.pack.count(Reel) == 1
                && self.c.g.pack.count(Boards) == 10
                && self.c.g.pack.count(Ribbon) == 0
        );
        self.equip(Reel)?;
        self.tap(KeyG)?;
        self.rest(35)?;
        self.still("the-joiners-handbook")?;
        self.tap(KeyG)?;
        for z in [43, 40, 36] {
            self.step_south(marsh, z)?;
        }
        self.rest(40)?;
        self.post_whistle()?;
        self.log_post("stay-at-the-near-bank")?;
        ensure!(
            self.purl()?.order == Order::Stay
                && self.purl()?.at(Vec3::ZERO).distance(self.c.g.player.p) < 3.,
            "Lost Purl {:?}",
            self.purl()?
        );
        self.step_south(marsh, 33)?;
        self.walk(2.23, 33.48)?;
        let toe = ivec3(4, 5, 33);
        self.aim_edge(toe)?;
        self.tap(KeyF)?;
        for _ in 0..2 {
            self.c.scroll(1.0);
            self.rest(7)?;
        }
        self.tap(KeyX)?;
        self.rest(27)?;
        self.still("not-paid-in-birch")?;
        ensure!(
            self.c
                .g
                .line_view()
                .is_some_and(|p| p.warning == Some("Not enough in your kit")),
            "Wrong stock case {:?}",
            self.c.g.line_view()
        );
        self.tap(Enter)?;
        ensure!(self.c.g.pack.count(Boards) == 10 && self.c.g.joinery.is_empty());
        self.tap(KeyX)?;
        self.tap(KeyX)?;
        self.rest(34)?;
        self.still("first-five")?;
        let span = self.wind_line("tideway", true, false)?;
        ensure!(span.len == 5 && span.start == toe.to_array() && span.heading == 1);
        self.receipt("paid-bridge")?;
        self.turn(vec3(4.5, 5.6, 33.5), 13)?;
        self.c.physical_key(ShiftLeft, true);
        self.rest(14)?;
        ensure!(self.wind_line("recovered", true, true)? == span);
        self.c.physical_key(ShiftLeft, false);
        self.rest(19)?;
        ensure!(self.c.g.joinery.is_empty() && self.c.g.pack.count(Boards) == 10);
        self.receipt("empty-channel")?;
        self.aim_edge(toe)?;
        self.tap(KeyF)?;
        self.tap(BracketRight)?;
        self.tap(BracketRight)?;
        self.rest(12)?;
        ensure!(self.wind_line("keyboard-run", false, false)? == span);
        self.walk(0.53, 34.46)?;
        self.aim_edge(ivec3(1, 6, 33))?;
        self.tap(BracketLeft)?;
        self.tap(BracketLeft)?;
        self.wind_line("approach", true, false)?;
        ensure!(self.c.g.pack.count(Boards) == 2 && self.c.g.joinery.len() == 2);
        self.tap(Digit8)?;
        self.turn(vec3(6.6, 5.8, 33.6), 16)?;
        self.rest(18)?;
        self.still("two-joined-runs")?;
        self.walk(0.48, 33.25)?;
        // The wild bush is on a knoll, one metre higher than *every*
        // adjacent tile. Give the courier a perch, using our ninth board.
        self.step_up(2.69, 33.49)?;
        self.walk(8.27, 33.48)?;
        self.walk(9.46, 34.88)?;
        self.rest(17)?;
        self.step_up(10.54, 37.28)?;
        self.harvest(ivec3(11, 7, 36), Rush)?;
        self.equip(Boards)?;
        self.place(ivec3(11, 6, 37), Boards)?;
        self.still("a-step-for-the-skipper")?;
        self.tap(Digit8)?;
        self.walk(10.39, 35.27)?;
        self.walk(9.51, 33.49)?;
        self.step_up(7.46, 33.49)?;
        self.walk(4.49, 33.49)?;
        self.step_up(2.35, 33.49)?;
        let bank = (5..11)
            .map(|y| ivec3(12, y, 37))
            .find(|&p| self.c.g.world.get(p) == Bush)
            .context("No roseberry on the far bank")?;
        let (pos, extent) = focus_box(bank, Bush);
        self.turn(pos + Vec3::Y * extent.y * 0.78, 24)?;
        self.rest(12)?;
        self.log_post("dispatch-over-the-bridge")?;
        ensure!(
            self.c.g.offer() == Some(Offer::Send(bank)),
            "Dispatch failed at {bank:?}: {:?} / {:?} / {:?}",
            self.c.g.offer(),
            self.purl()?,
            self.c
                .g
                .world
                .ray(self.c.g.player.eye(), self.c.g.player.look(), 16.)
        );
        self.tap(KeyP)?;
        self.plot_messenger()?;
        self.receipt("both-runs-home")?;
        self.tap(KeyE)?;
        self.rest(27)?;
        self.still("final-kit")?;
        self.tap(KeyE)?;
        self.turn(vec3(7.5, 6.1, 33.5), 29)?;
        self.rest(30)?;
        self.still("the-joiners-reel")?;
        self.note(
            "Paid certified crossings: both intact · one perch · one timber left · Purl back with three fruit.",
        );
        Ok(())
    }
}
