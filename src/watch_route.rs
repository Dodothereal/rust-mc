//! Nothing up either sleeve: a fresh shelf, the actual unmodified wreck,
//! spindle and limestone bluff. Controls enter through the client. The
//! traveller builds a shelter and lookout, then tests both return paths.
use super::*;
use crate::{
    save,
    sim::{HOME, first_light::Cmd},
};
use glam::ivec3;
const BUNKSIDE: IVec3 = ivec3(1, 16, -2);
const MAT: IVec3 = ivec3(1, 16, -1);
const LANTERN: IVec3 = ivec3(0, 17, -2);
const TOWER: IVec3 = ivec3(0, 16, 2);
const LEVELS: i32 = 16;

impl Voyage {
    pub(super) fn adjacent_board(&mut self, from: IVec3, to: IVec3) -> Result<()> {
        let d = to - from;
        ensure!(d.length_squared() == 1);
        let point = from.as_vec3() + Vec3::splat(0.5) + d.as_vec3() * 0.49;
        if d == IVec3::Y {
            self.turn(point, 14)?;
            self.tap(Space)?;
            for _ in 0..9 {
                self.turn(point, 1)?;
            }
        } else {
            self.turn(point, 14)?;
            self.rest(2)?;
        }
        let h = self.c.g.focus.context("No face to join")?;
        ensure!(
            h.p == from && h.normal == d,
            "Could not reach {to:?} via {from:?}: {h:?} from {:?}",
            self.c.g.player.p
        );
        let n = self.c.g.pack.count(Boards);
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        ensure!(self.c.g.world.get(to) == Boards && self.c.g.pack.count(Boards) + 1 == n);
        self.note(&format!(
            "Join a timber at {to:?} onto face {d:?} of {from:?}"
        ));
        self.rest(if d == IVec3::Y { 16 } else { 8 })
    }

    fn ring_watch(&mut self) -> Result<()> {
        self.turn(BUNKSIDE.as_vec3() + Vec3::splat(0.5), 19)?;
        self.rest(8)?;
        ensure!(
            self.c
                .g
                .focus
                .is_some_and(|h| h.k == Bunk && h.p == BUNKSIDE),
            "Bunk hidden: {:?}",
            self.c.g.focus
        );
        self.tap(KeyF)?;
        self.rest(12)?;
        ensure!(self.c.g.pane == Pane::Watch);
        self.note(&format!("Survey {:?}", self.c.g.proposed_berth()));
        Ok(())
    }
    fn build_lodge(&mut self) -> Result<()> {
        self.harvest(ivec3(6, 16, -1), Amber)?;
        self.craft(&[(4, 1), (5, 1)])?;
        self.equip(Loom)?;
        self.place(ivec3(3, 16, -3), Loom)?;
        self.craft(&[(41, 1), (45, 1)])?;
        ensure!(self.c.g.pack.count(Bunk) == 1 && self.c.g.pack.count(Grips) == 1);
        self.walk(1.5, 1.55)?;
        self.equip(Bunk)?;
        self.place(BUNKSIDE, Bunk)?;
        self.equip(Boards)?;
        self.place(LANTERN - IVec3::Y, Boards)?;
        self.equip(Lamp)?;
        self.place(LANTERN, Lamp)?;
        self.walk(1.5, -0.5)?;
        self.ring_watch()?;
        ensure!(
            self.c
                .g
                .proposed_berth()
                .is_some_and(|(_, s)| s.footing && s.lamp && !s.roof)
        );
        self.tap(Enter)?;
        self.rest(34)?;
        self.still("open-to-the-rain")?;
        ensure!(self.c.g.pane == Pane::Watch && self.c.g.berth.is_none());
        self.tap(Escape)?;
        self.walk(1.5, 1.5)?;
        self.equip(Boards)?;
        let west = LANTERN + IVec3::Y;
        let middle = BUNKSIDE + 2 * IVec3::Y;
        let east = middle + IVec3::X;
        self.adjacent_board(LANTERN, west)?;
        self.walk(3.66, 0.54)?;
        self.adjacent_board(west, middle)?;
        self.adjacent_board(middle, east)?;
        self.walk(1.5, 1.55)?;
        for p in [east, middle, west] {
            self.adjacent_board(p, p + IVec3::Z)?;
        }
        self.place(east - IVec3::Y * 2, Boards)?;
        self.equip(Lamp)?;
        self.place(east - IVec3::Y, Lamp)?;
        self.equip(Grips)?;
        self.turn(vec3(1.5, 17.33, -1.48), 23)?;
        self.rest(24)?;
        self.still("the-twin-lights")?;
        self.walk(1.5, -0.5)?;
        self.ring_watch()?;
        self.rest(31)?;
        self.still("ready-to-moor")?;
        self.choose(Action::Watch(Cmd::Moor), Left)?;
        ensure!(self.c.g.pane == Pane::Play && self.c.g.berth.is_some_and(|b| b.feet() == MAT));
        self.rest(24)?;
        self.still("place-remembered")?;
        Ok(())
    }
    pub(super) fn archive_watch(&mut self, label: &str) -> Result<()> {
        let g = &self.c.g;
        let prior = g.pane;
        let kit = g.pack.slots.clone();
        let mark = g.berth;
        let where_ = g.player.p;
        let clock = g.clock;
        let elapsed = g.played;
        let edits = g.world.changes.clone();
        let path = save::file(
            &save::shelf_path(&self.folder.join("charted-shelves"), g.shelf),
            false,
        );
        if prior == Pane::Play {
            self.close_chart()?;
        } else {
            ensure!(prior == Pane::Lost);
            self.choose(Action::Return, Left)?;
            self.rest(15)?;
            ensure!(self.c.g.pane == Pane::Title);
        }
        let bytes = std::fs::read(path)?;
        let json: serde_json::Value = serde_json::from_slice(&bytes)?;
        ensure!(
            json["revision"] == save::SCHEMA
                && json["berth"] == serde_json::to_value(mark)?
                && json["pack"]["slots"] == serde_json::to_value(&kit)?
        );
        std::fs::write(self.folder.join(format!("{label}.json")), bytes)?;
        self.still(label)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(14)?;
        let g = &self.c.g;
        ensure!(
            g.pane == prior
                && g.berth == mark
                && g.world.changes == edits
                && g.pack.slots == kit
                && g.player.p.distance(where_) < 0.01,
            "Expected {prior:?} at {where_:?}, got {:?} at {:?}",
            g.pane,
            g.player.p
        );
        if prior == Pane::Lost {
            ensure!(clock == g.clock && elapsed == g.played && g.player.health == 0.);
        }
        self.note(&format!(
            "Disk round trip {label}: same edits, mark, body and kit; pane {prior:?}"
        ));
        Ok(())
    }
    fn keep_watch(&mut self, target: Cmd, finish: bool, log: &mut String) -> Result<()> {
        self.ring_watch()?;
        ensure!(self.c.g.marked_here());
        let g = &self.c.g;
        let clock = g.clock;
        let elapsed = g.played;
        let changes = g.world.changes.clone();
        let kit = g.pack.slots.clone();
        let name = if !finish {
            "interrupted"
        } else if target == Cmd::Dusk {
            "evening"
        } else {
            "dawn"
        };
        if target == Cmd::Dusk {
            self.tap(KeyN)?;
        } else {
            self.choose(Action::Watch(target), Left)?;
        }
        ensure!(self.c.g.watch.turn == Some(target));
        for n in 0..=185 {
            let g = &self.c.g;
            log.push_str(&format!(
                "{},{},{:.6},{:.6},{:.6},{:.6},{:.5}\n",
                self.frame,
                name,
                g.watch.progress,
                g.watch_clock(),
                g.clock,
                g.played,
                g.player.health
            ));
            if g.pane != Pane::Watch {
                break;
            }
            ensure!(
                g.played == elapsed
                    && g.clock == clock
                    && g.pack.slots == kit
                    && g.world.changes == changes
            );
            if [22, 58, 98, 142].contains(&n) {
                self.still(&format!("{name}-sky-{n:03}"))?;
            }
            if !finish && n == 74 {
                self.tap(Escape)?;
                break;
            }
            self.tick()?;
        }
        let g = &self.c.g;
        let end = if !finish {
            clock
        } else if target == Cmd::Dusk {
            0.795
        } else {
            0.27
        };
        ensure!(
            g.pane == Pane::Play
                && g.watch.turn.is_none()
                && g.berth.is_some()
                && (g.clock - end).abs() < 0.00005
                && g.played - elapsed < 0.04
        );
        self.note(&format!(
            "{name}: actual clock {clock:.5} to {:.5}; no accelerated work, inventory or play time",
            g.clock
        ));
        self.rest(32)?;
        self.still(&format!("{name}-return"))
    }
    fn lookout(&mut self) -> Result<()> {
        self.walk(-1.5, 2.52)?;
        self.walk(-1.5, -1.62)?;
        self.walk(-3.53, -2.16)?;
        self.equip(Pick)?;
        for x in [-3, -4] {
            self.harvest(ivec3(x, 16, -4), Limestone)?;
        }
        self.walk(-4.52, -2.93)?;
        for x in [-4, -5] {
            for y in [17, 16] {
                self.harvest(ivec3(x, y, -5), Limestone)?;
            }
        }
        self.walk(-6.48, -2.93)?;
        self.harvest(ivec3(-8, 16, -4), Limestone)?;
        for x in [-6, -7] {
            for y in [17, 16] {
                self.harvest(ivec3(x, y, -5), Limestone)?;
            }
        }
        self.still("second-course")?;
        self.walk(-1.58, -1.45)?;
        self.walk(-1.5, 2.55)?;
        self.walk(0.5, 2.5)?;
        self.equip(Limestone)?;
        ensure!(self.c.g.pack.count(Limestone) == LEVELS as u16);
        let at = self.c.g.player.p;
        self.turn(at + vec3(0., -1., -0.01), 17)?;
        self.c.physical_key(Space, true);
        for i in 0..LEVELS {
            let square = TOWER + IVec3::Y * i;
            for _ in 0..28 {
                self.tick()?;
                if !self.c.g.player.touches(square) && self.c.g.player.p.y > square.y as f32 + 1. {
                    break;
                }
            }
            ensure!(
                self.c.g.player.p.y > square.y as f32 + 1.
                    && self.c.g.focus.is_some_and(|h| h.p + IVec3::Y == square),
                "Lookout course {i} missing footing {:?}",
                self.c.g.focus
            );
            self.c.button(Right, true);
            self.tick()?;
            self.c.button(Right, false);
            ensure!(
                self.c.g.world.get(square) == Limestone
                    && self.c.g.pack.count(Limestone) == (LEVELS - i - 1) as u16,
                "Lookout block {square:?} at {:?}, focus {:?}",
                self.c.g.player.p,
                self.c.g.focus
            );
            self.note(&format!("Jump and lay course {} / {LEVELS}", i + 1));
            if i == 11 {
                self.still("above-the-trees")?;
            }
        }
        self.c.physical_key(Space, false);
        self.rest(25)?;
        let p = self.c.g.player.p;
        ensure!(self.c.g.player.floor && p.y > 31.99 && self.c.g.pack.count(Limestone) == 0);
        self.turn(vec3(13., 31., -52.), 26)?;
        self.rest(32)?;
        self.still("lookout")?;
        self.turn(vec3(-21., 31., -37.), 39)?;
        self.rest(17)?;
        self.still("over-the-sound")?;
        self.equip(Grips)
    }
    fn height_sample(&self, track: &mut String, label: &str) {
        let g = &self.c.g;
        let p = &g.player;
        track.push_str(&format!(
            "{},{},{:?},{:.4},{:.4},{:.4},{:.3},{},{:.4},{:.5},{:.4}\n",
            self.frame,
            label,
            g.pane,
            p.p.x,
            p.p.y,
            p.p.z,
            p.vel.y,
            p.floor,
            p.health,
            g.clock,
            g.played
        ));
    }
    fn scale_lookout(&mut self, track: &mut String) -> Result<()> {
        let pos = self.c.g.player.p;
        ensure!(
            pos.z > 3.32
                && pos.z < 6.
                && pos.x.floor() == 0.
                && self.c.g.pack.active().kind == Grips,
            "Approach climbing face: {pos:?}"
        );
        self.turn(vec3(pos.x, 28., 2.5), 19)?;
        self.c.physical_key(KeyW, true);
        self.c.physical_key(Space, true);
        let mut top = false;
        for i in 0..190 {
            self.tick()?;
            self.height_sample(track, "grips");
            let pos = self.c.g.player.p;
            if i == 54 {
                self.still("climbing-with-grips")?;
            }
            if pos.y >= 32. && pos.z < 2.86 {
                top = true;
                break;
            }
        }
        self.c.physical_key(Space, false);
        self.c.physical_key(KeyW, false);
        self.rest(16)?;
        self.height_sample(track, "summit");
        let p = self.c.g.player.p;
        ensure!(
            top && p.y > 31.99 && p.x.floor() == 0. && p.z.floor() == 2. && self.c.g.player.floor,
            "Failed to grip ledge, reached {p:?}"
        );
        self.note("Climbed sixteen real courses of limestone using the tidal grips");
        Ok(())
    }
    fn missed_step(&mut self, track: &mut String) -> Result<()> {
        let hp = self.c.g.player.health;
        let p = self.c.g.player.p;
        self.turn(vec3(p.x, 19., 6.), 29)?;
        self.rest(12)?;
        self.still("harbour-below")?;
        self.c.physical_key(KeyW, true);
        for _ in 0..28 {
            self.tick()?;
            self.height_sample(track, "step");
            if self.c.g.player.p.z > 3.88 {
                break;
            }
        }
        self.c.physical_key(KeyW, false);
        for _ in 0..50 {
            self.tick()?;
            self.height_sample(track, "fall");
            if self.c.g.pane == Pane::Lost || self.c.g.player.floor {
                break;
            }
        }
        self.note(&format!(
            "Missed step from {:.2}m: {hp:.2} to {:.2} HP",
            p.y, self.c.g.player.health
        ));
        ensure!(self.c.g.player.health < hp && self.c.g.player.floor);
        self.rest(12)
    }
    fn field_return(&mut self, shelter: bool, track: &mut String) -> Result<()> {
        let stock = self.c.g.pack.slots.clone();
        let mark = self.c.g.berth;
        let edits = self.c.g.world.changes.clone();
        for _ in 0..3 {
            if self.c.g.player.p.y < 20. {
                self.scale_lookout(track)?;
            }
            self.testing_recovery = true;
            self.missed_step(track)?;
            self.testing_recovery = self.c.g.pane == Pane::Lost;
            if self.c.g.pane == Pane::Lost {
                break;
            }
        }
        ensure!(self.c.g.player.health == 0. && self.c.g.pane == Pane::Lost);
        self.still(if shelter {
            "lost-with-a-mark"
        } else {
            "lost-without-a-roof"
        })?;
        self.rest(24)?;
        if shelter {
            self.archive_watch("lost-unrecovered")?;
            self.still("lost-after-reload")?;
        }
        let expected = if shelter {
            MAT.as_vec3() + vec3(0.5, 0.001, 0.5)
        } else {
            HOME
        };
        let hour = self.c.g.clock;
        let time = self.c.g.played;
        if shelter {
            self.choose(Action::Recover, Left)?;
        } else {
            self.tap(Enter)?;
        }
        self.testing_recovery = false;
        self.height_sample(track, if shelter { "berth" } else { "landing" });
        let g = &self.c.g;
        ensure!(
            g.pane == Pane::Play
                && g.pack.slots == stock
                && g.world.changes == edits
                && g.berth == mark
                && g.player.p.distance(expected) < 0.01
                && g.player.health == 20.
                && (g.clock - hour).abs() < 0.0004
                && g.played - time < 0.31,
            "Wanted to return to {expected:?}; reached {:?}",
            g.player.p
        );
        self.note(&format!(
            "Returned to {} with unchanged kit, mark and landscape",
            if shelter {
                "lit berth"
            } else {
                "landing (roof missing)"
            }
        ));
        self.rest(41)?;
        self.still(if shelter {
            "safe-at-the-berth"
        } else {
            "fallback-to-the-landing"
        })
    }
    pub(super) fn watch_route(&mut self) -> Result<()> {
        self.note(&format!(
            "First Light / fresh empty shelf, seed {SEED}; {WIDTH}×{HEIGHT} at {FPS}Hz"
        ));
        self.rest(22)?;
        self.still("first-light-menu")?;
        self.choose(Action::Start(false), Left)?;
        self.rest(26)?;
        let g = &self.c.g;
        ensure!(
            !g.creative
                && g.world.seed == SEED
                && g.pack.slots.iter().all(|s| s.empty())
                && g.berth.is_none()
                && g.world.changes.iter().all(|s| s.is_empty())
        );
        self.still("no-home-but-the-harbour")?;
        self.tap(Digit8)?;
        self.castaway()?;
        self.build_lodge()?;
        self.archive_watch("marked-berth")?;
        let mut sky = String::from("frame,watch,progress,visible_clock,real_clock,played,health\n");
        self.keep_watch(Cmd::Dusk, false, &mut sky)?;
        self.keep_watch(Cmd::Dusk, true, &mut sky)?;
        self.walk(1.5, 2.4)?;
        self.turn(vec3(1.5, 17.33, -1.48), 30)?;
        self.rest(29)?;
        self.still("shelter-at-night")?;
        self.walk(1.5, -0.5)?;
        self.keep_watch(Cmd::Dawn, true, &mut sky)?;
        std::fs::write(self.folder.join("timetable.csv"), sky)?;
        let mark = self.c.g.berth;
        let kit = self.c.g.pack.slots.clone();
        self.tap(Escape)?;
        self.choose(Action::Recall, Left)?;
        self.choose(Action::Recall, Left)?;
        ensure!(
            self.c.g.pane == Pane::Play
                && self.c.g.berth == mark
                && self.c.g.pack.slots == kit
                && self.c.g.player.p.distance(HOME) < 0.01
        );
        self.rest(22)?;
        self.still("recall-is-the-harbour")?;
        self.note("Recall returned to the landing, not the berth. Stock and mark unchanged.");
        self.lookout()?;
        let mut track =
            String::from("frame,event,screen,x,y,z,vertical_speed,grounded,health,clock,played\n");
        self.field_return(true, &mut track)?;
        self.turn(BUNKSIDE.as_vec3() + Vec3::splat(0.55), 27)?;
        self.rest(13)?;
        self.still("at-the-lantern")?;
        self.harvest(MAT + IVec3::Y * 2, Boards)?;
        self.ring_watch()?;
        ensure!(
            self.c.g.marked_here()
                && self
                    .c
                    .g
                    .proposed_berth()
                    .is_some_and(|(_, s)| s.lamp && !s.roof)
        );
        self.rest(33)?;
        self.still("roof-breached")?;
        self.tap(Escape)?;
        self.walk(1.5, 4.52)?;
        self.walk(0.5, 4.7)?;
        self.field_return(false, &mut track)?;
        std::fs::write(self.folder.join("heights.csv"), track)?;
        self.walk(1.5, 4.55)?;
        self.walk(1.5, 1.58)?;
        self.equip(Boards)?;
        self.adjacent_board(BUNKSIDE + 2 * IVec3::Y, MAT + 2 * IVec3::Y)?;
        self.walk(1.5, -0.5)?;
        self.ring_watch()?;
        ensure!(self.c.g.marked_here() && self.c.g.proposed_berth().is_some_and(|(_, s)| s.good()));
        self.still("roof-restored")?;
        self.rest(19)?;
        self.tap(Escape)?;
        self.archive_watch("repaired-berth")?;
        self.walk(1.5, 2.1)?;
        self.turn(vec3(1.5, 17.4, -1.2), 27)?;
        self.rest(39)?;
        self.still("the-first-light")?;
        self.note("First Light complete. Paid berth, two lamps, six roof boards. Cancel, dusk and dawn. Ordinary Recall, loss saved and reopened, shelter recovery, broken roof fallback, roof repaired and reopened.");
        Ok(())
    }
}
