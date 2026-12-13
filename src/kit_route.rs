//! One ordinary survival trip, no detours through a material library, direct
//! world edits, inventory grants, camera teleportation, or external saves.
//! From wreck to stone pick to a funded coffer. Look, count and reload checks
//! are assertions on the game, not a narrated overlay on the footage.
use super::*;
use crate::pack::{CAPACITY, LOCKER, Stack};
use glam::ivec3;
impl Voyage {
    fn point_and_use(&mut self, aim: Vec3, k: Kind) -> Result<()> {
        self.turn(aim, 17)?;
        self.rest(5)?;
        ensure!(
            self.c.g.focus.is_some_and(|h| h.k == k),
            "RMB wanted {k:?}, saw {:?}",
            self.c.g.focus
        );
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.note(&format!("right-click focused {k:?}"));
        self.rest(9)
    }
    fn pack_pos(&self, k: Kind) -> Result<usize> {
        self.c
            .g
            .pack
            .slots
            .iter()
            .position(|v| v.kind == k)
            .with_context(|| format!("Missing {k:?}"))
    }
    fn fast_transfer(&mut self, action: Action, button: MouseButton) -> Result<()> {
        self.c.physical_key(ShiftLeft, true);
        self.choose(action, button)?;
        self.c.physical_key(ShiftLeft, false);
        Ok(())
    }
    fn leave_and_turn(&mut self) -> Result<()> {
        self.tap(KeyE)?;
        let yaw = self.c.g.player.yaw;
        self.c.g.look(61., -8.);
        let delta = (self.c.g.player.yaw - yaw + PI).rem_euclid(TAU) - PI;
        ensure!(self.c.g.pane == Pane::Play && (delta - 0.1403).abs() < 0.0001);
        ensure!(self.c.g.pack.hand.empty() && self.c.g.pack.grid.iter().all(|s| s.empty()));
        self.note(
            "First relative motion after E changed yaw by 0.1403 radians. Grid and pointer clear.",
        );
        self.tick()
    }
    fn build_picker(&mut self) -> Result<()> {
        self.tap(KeyE)?;
        self.rest(15)?;
        self.still("earned-materials")?;
        self.choose(Action::Book, Left)?;
        self.fast_transfer(Action::Craft(0), Right)?;
        ensure!(
            self.c.g.pack.product() == Some(0) && self.c.g.pack.grid[0] == Stack::new(Cedar, 4)
        );
        self.still("four-logs-staged")?;
        self.rest(12)?;
        // An incompatible held item must not consume the workpiece.
        let berry = self.pack_pos(Berry)?;
        self.choose(Action::Slot(berry), Left)?;
        let before = self.c.g.pack.clone();
        self.choose(Action::TakeProduct, Left)?;
        let after = &self.c.g.pack;
        ensure!(
            after.hand == before.hand && after.grid == before.grid && after.slots == before.slots
        );
        ensure!(self.c.g.toast.contains("hand"));
        self.still("incompatible-pointer-rejected")?;
        self.rest(19)?;
        self.choose(Action::Slot(berry), Left)?;
        self.fast_transfer(Action::TakeProduct, Left)?;
        ensure!(self.c.g.pack.count(Boards) == 16 && self.c.g.pack.count(Cedar) == 0);
        self.still("sixteen-boards")?;
        self.choose(Action::Craft(3), Left)?;
        ensure!(self.c.g.pack.count(Ribbon) == 1);
        self.choose(Action::Book, Left)?;
        // Fill all four real wells with the paid board recipe.
        self.choose(Action::PlanBench, Left)?;
        ensure!(
            self.c.g.pack.product() == Some(crate::wardrobe::WORKBENCH)
                && self.c.g.pack.count(Boards) == 12
                && crate::wardrobe::PERSONAL
                    .iter()
                    .all(|&n| self.c.g.pack.grid[n] == Stack::new(Boards, 1))
        );
        self.still("four-boards-for-a-bench")?;
        self.rest(14)?;
        self.choose(Action::TakeProduct, Left)?;
        self.choose(Action::Slot(8), Left)?;
        self.leave_and_turn()?;
        self.rest(14)?;
        let bench = ivec3(-3, 16, -1);
        self.place(bench, Bench)?;
        self.still("bench-placed")?;
        self.point_and_use(bench.as_vec3() + Vec3::splat(0.5), Bench)?;
        ensure!(self.c.g.pane == Pane::Pack && self.c.g.kit.surface == Bench);
        self.still("work-surface")?;
        self.rest(11)?;
        self.tap(BracketRight)?;
        self.rest(10)?;
        self.choose(Action::Craft(7), Right)?;
        ensure!(self.c.g.pack.product() == Some(7));
        self.tap(KeyT)?;
        self.rest(5)?;
        self.still("stone-and-timber")?;
        self.rest(16)?;
        self.choose(Action::TakeProduct, Left)?;
        self.choose(Action::Slot(8), Left)?;
        ensure!(self.c.g.pack.active() == Stack::new(Pick, 1));
        self.still("ninth-pocket")?;
        self.tap(KeyT)?;
        self.choose(Action::Craft(9), Right)?;
        ensure!(self.c.g.pack.product() == Some(9));
        self.rest(10)?;
        self.still("coffer-plan")?;
        self.fast_transfer(Action::TakeProduct, Left)?;
        ensure!(self.c.g.pack.count(Boards) == 5 && self.c.g.pack.count(Store) == 1);
        self.leave_and_turn()?;
        self.rest(14)?;
        self.still("pick-in-hand")?;
        // Cross the end of the belt on fractional wheel events. Exercise
        // both sides of the handoff within one continuous, earned trip.
        let pockets = self.c.g.pack.slots.clone();
        let viewed = |g: &crate::sim::Game| g.motion.model(g.pack.active().kind);
        for id in 0..3 {
            self.c.scroll(-0.4);
            let visible = viewed(&self.c.g);
            self.c.scroll(-0.6);
            ensure!(self.c.g.pack.selected == id && viewed(&self.c.g) == visible);
            self.rest(2)?;
        }
        self.rest(8)?;
        ensure!(viewed(&self.c.g) == Boards && self.c.g.pack.active() == Stack::new(Boards, 5));
        self.still("wheel-retarget")?;
        self.rest(11)?;
        self.tap(Digit2)?;
        self.rest(13)?;
        ensure!(viewed(&self.c.g) == Store);
        self.still("draw-coffer")?;
        self.tap(Digit9)?;
        self.rest(12)?;
        ensure!(viewed(&self.c.g) == Pick && self.c.g.pack.slots == pockets);
        self.note("Wrapped IX to I, retargeted mid-dip and mid-return on fractional wheel input, then drew II and IX. Every stack and wear unchanged.");
        Ok(())
    }
    pub(super) fn field_kit_route(&mut self) -> Result<()> {
        self.note(&format!(
            "Outfitter / fresh shelf seed {SEED}; {WIDTH}×{HEIGHT} at {FPS}Hz"
        ));
        self.rest(17)?;
        self.still("outfitter")?;
        self.choose(Action::Start(false), Left)?;
        self.rest(25)?;
        let g = &self.c.g;
        ensure!(
            !g.creative
                && g.world.seed == SEED
                && !g.prefs.hints
                && g.pack.slots.iter().all(|s| s.empty())
                && g.world.changes.iter().all(|s| s.is_empty())
        );
        self.still("empty-hand")?;
        self.walk(0.5, 2.05)?;
        self.point_and_use(vec3(2.5, 16.44, 0.5), Bush)?;
        ensure!(self.c.g.pack.count(Berry) == 3);
        self.rest(13)?;
        self.still("berries")?;
        self.tap(Digit9)?;
        self.rest(13)?;
        self.still("free-ninth-pocket")?;
        self.walk(-1.35, 2.1)?;
        self.harvest(ivec3(-3, 16, 2), Rush)?;
        self.harvest(ivec3(-4, 16, 2), Cedar)?;
        self.walk(-2.6, 2.5)?;
        self.harvest(ivec3(-5, 16, 2), Cedar)?;
        self.walk(-4.2, 2.5)?;
        self.harvest(ivec3(-6, 16, 2), Cedar)?;
        self.harvest(ivec3(-7, 16, 2), Cedar)?;
        self.walk(-4.5, -1.7)?;
        self.still("quarry")?;
        for x in [-4, -5, -6] {
            self.harvest(ivec3(x, 17, -4), Limestone)?;
        }
        self.build_picker()?;
        self.walk(-6.2, -1.95)?;
        self.harvest(ivec3(-7, 17, -4), Limestone)?;
        ensure!(self.c.g.pack.active().kind == Pick && self.c.g.pack.active().wear > 0);
        self.still("worn-edge")?;
        self.walk(-4.1, 0.62)?;
        self.walk(-2., 0.68)?;
        self.walk(2.4, 0.55)?;
        self.equip(Store)?;
        self.rest(13)?;
        self.still("coffer-in-hand")?;
        let bin = ivec3(3, 16, -2);
        self.place(bin, Store)?;
        self.equip(Boards)?;
        self.rest(14)?;
        self.still("timber-in-hand")?;
        self.point_and_use(bin.as_vec3() + Vec3::splat(0.5), Store)?;
        ensure!(self.c.g.pane == Pane::Storage && self.c.g.pack.count(Boards) == 5);
        let lock = self.c.g.locker.context("Coffer failed to open")?;
        let slot = self.pack_pos(Boards)?;
        self.choose(Action::Slot(slot), Right)?;
        ensure!(self.c.g.pack.hand == Stack::new(Boards, 3) && self.c.g.pack.count(Boards) == 2);
        self.still("split-five")?;
        self.rest(14)?;
        self.choose(Action::Slot(CAPACITY + LOCKER - 1), Left)?;
        ensure!(self.c.g.lockers[&lock][LOCKER - 1] == Stack::new(Boards, 3));
        self.still("last-cell-deposit")?;
        self.rest(13)?;
        self.fast_transfer(Action::Slot(CAPACITY + LOCKER - 1), Left)?;
        ensure!(self.c.g.lockers[&lock][LOCKER - 1].empty() && self.c.g.pack.count(Boards) == 5);
        self.fast_transfer(Action::Slot(self.pack_pos(Limestone)?), Left)?;
        ensure!(self.c.g.lockers[&lock][0] == Stack::new(Limestone, 1));
        self.still("shift-back-and-stow")?;
        self.rest(12)?;
        self.leave_and_turn()?;
        self.place(bin + IVec3::Y, Boards)?;
        ensure!(self.c.g.pack.count(Boards) == 4);
        self.still("sneak-place-above-coffer")?;
        self.tap(Digit9)?;
        self.rest(18)?;
        self.still("back-to-pick")?;
        self.tap(Digit1)?;
        ensure!(self.c.g.pack.active().kind == Berry && self.c.g.player.food < 19.95);
        self.rest(14)?;
        self.turn(vec3(0.5, 19., -18.), 22)?;
        self.c.button(Right, true);
        self.rest(9)?;
        self.c.button(Right, false);
        ensure!(self.c.g.pack.count(Berry) == 2);
        self.still("bite-on-the-beach")?;
        self.rest(30)?;
        self.tap(F5)?;
        self.tap(Escape)?;
        self.choose(Action::Return, Left)?;
        self.rest(12)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(18)?;
        ensure!(
            self.c.g.pane == Pane::Play
                && self.c.g.pack.count(Berry) == 2
                && self.c.g.world.get(bin + IVec3::Y) == Boards
                && self.c.g.pack.slots[8].kind == Pick
        );
        ensure!(
            self.c.g.lockers[&lock][0] == Stack::new(Limestone, 1)
                && self.c.g.pack.count(Boards) == 4
        );
        self.turn(bin.as_vec3() + Vec3::splat(0.5), 21)?;
        self.still("continued-on-disk")?;
        self.note("Fresh shelf complete: one stowed limestone; pick with wear in slot nine; four timber in hand inventory plus one placed; two berries. No grants.");
        self.rest(22)?;
        self.outfit_on_the_quay()?;
        self.east_road()
    }

    fn outfit_on_the_quay(&mut self) -> Result<()> {
        use crate::wardrobe::{LEFT, WEAR, WORKBENCH};
        self.tap(Digit7)?;
        self.walk(-1.35, 2.1)?;
        for z in [3, 4] {
            self.harvest(ivec3(-3, 16, z), Rush)?;
        }
        ensure!(self.c.g.pack.count(Fibre) >= 4);
        self.tap(Digit9)?;
        self.tap(KeyE)?;
        self.rest(9)?;
        self.still("mirror-before")?;
        self.tap(PageUp)?;
        self.choose(Action::Craft(WORKBENCH + 4), Right)?;
        ensure!(self.c.g.pack.product() == Some(WORKBENCH + 4));
        self.fast_transfer(Action::TakeProduct, Left)?;
        self.fast_transfer(Action::Slot(self.pack_pos(Boots)?), Left)?;
        self.tap(PageUp)?;
        self.choose(Action::Craft(WORKBENCH + 1), Right)?;
        self.fast_transfer(Action::TakeProduct, Left)?;
        self.tap(KeyT)?;
        self.fast_transfer(Action::Slot(self.pack_pos(Oilcap)?), Left)?;
        self.choose(Action::Slot(0), Right)?;
        self.choose(Action::Slot(WEAR + LEFT), Left)?;
        ensure!(
            self.c.g.pack.protection() == 3
                && self.c.g.pack.gear[LEFT] == Stack::new(Berry, 1)
                && self.c.g.pack.count(Boards) == 1
        );
        // Give the mariner room to look up from the left-hand slot.
        self.c.pointer(588., 154.);
        self.rest(17)?;
        self.still("cap-boots-and-berry")?;
        self.leave_and_turn()?;
        self.rest(14)?;
        self.still("travelling-with-both-hands")?;
        self.tap(KeyX)?;
        self.rest(14)?;
        ensure!(
            self.c.g.pack.gear[LEFT].kind == Pick && self.c.g.pack.active() == Stack::new(Berry, 1)
        );
        self.still("pick-in-the-left-hand")?;
        self.tap(KeyX)?;
        self.rest(14)?;
        ensure!(
            self.c.g.pack.gear[LEFT] == Stack::new(Berry, 1) && self.c.g.pack.active().kind == Pick
        );
        self.tap(F5)?;
        self.tap(Escape)?;
        self.choose(Action::Return, Left)?;
        self.rest(7)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(18)?;
        ensure!(
            self.c.g.pack.protection() == 3
                && self.c.g.pack.gear[LEFT] == Stack::new(Berry, 1)
                && self.c.g.world.get(ivec3(-3, 16, -1)) == Bench
        );
        self.note("The joined bench, oilskin hat, boots and roseberry in the left hand survived a genuine title reload. Four fibre harvested before tailoring; one board remains.");
        Ok(())
    }

    /// Follow the east marker road in the same trip. The bends below are
    /// surveyed waypoints for the default seed, not terrain or camera writes.
    /// The rising road needs real jump presses. The brief stop at the edge
    /// of the town gives us a skyline and a close approach at the same time.
    fn east_road(&mut self) -> Result<()> {
        self.walk(3.2, 2.5)?;
        self.tap(Digit9)?;
        self.turn(vec3(50.5, 16., 2.5), 29)?;
        self.still("east-on-foot")?;
        let mut previous = self.c.g.world.center;
        let mut crossing = 0;
        let mut mark = 0;
        let hints = [
            (22., "low-forest"),
            (35., "rise"),
            (61., "lamps-on-the-ridge"),
            (82., "at-the-bend"),
            (112., "timber-and-clay"),
            (138., "arcade"),
        ];
        self.c.physical_key(KeyW, true);
        let mut lookout = false;
        for _ in 0..1450 {
            let g = &self.c.g;
            let p = g.player.p;
            ensure!(
                g.pane == Pane::Play && !g.player.flying && !g.player.blocked(&g.world),
                "Road interrupted at {p:?}"
            );
            if p.x >= 145.19 {
                break;
            }
            if p.x >= 126. && !lookout {
                self.c.physical_key(KeyW, false);
                self.rest(10)?;
                self.turn(vec3(144.5, p.y + 9., 3.5), 24)?;
                self.rest(8)?;
                self.still("tideworks")?;
                self.rest(15)?;
                self.turn(vec3(145.5, p.y + 0.1, 2.5), 24)?;
                lookout = true;
                self.c.physical_key(KeyW, true);
                continue;
            }
            if previous != g.world.center {
                previous = g.world.center;
                crossing += 1;
                // The input-only proof has no streaming thread. Only load
                // the same real chunks, never move the player.
                if self.dry {
                    self.c.g.world.fill(2);
                }
            }
            let ahead = (p.x + 2.7).min(146.1);
            let z = match ahead {
                x if x < 40.5 => 2.5,
                x if x < 55.5 => 2.5 + (x - 40.5) / 3.,
                x if x < 71.5 => 7.5,
                x if x < 91.5 => 7.5 - (x - 71.5) / 2.,
                x if x < 108.5 => -2.5,
                x if x < 123.5 => -2.5 + (x - 108.5) / 3.,
                _ => 2.5,
            };
            let g = &self.c.g;
            let aim = (ahead - p.x).atan2(p.z - z);
            let angle = (aim - g.player.yaw + PI).rem_euclid(TAU) - PI;
            let scale = g.prefs.sensitivity as f32 * 0.000023;
            let pitch = if (110. ..139.).contains(&p.x) {
                0.025
            } else {
                -0.115
            };
            let delta_pitch = (pitch - g.player.pitch).clamp(-0.02, 0.02);
            let dir = vec3(aim.sin(), 0., -aim.cos());
            let jump = g.player.floor && crate::sim::blocked(&g.world, p + dir * 0.68);
            self.c
                .g
                .look(angle.clamp(-0.043, 0.043) / scale, -delta_pitch / scale);
            if jump {
                self.c.physical_key(Space, true);
            }
            self.tick()?;
            if jump {
                self.c.physical_key(Space, false);
            }
            if let Some(&(x, label)) = hints.get(mark)
                && p.x >= x
            {
                self.still(label)?;
                mark += 1;
            }
        }
        self.c.physical_key(KeyW, false);
        self.rest(21)?;
        let p = self.c.g.player.p;
        self.note(&format!(
            "Road end, {crossing} centres on foot; player at {p:?}."
        ));
        ensure!(
            p.x > 145.1
                && p.x < 145.9
                && (p.z - 2.5).abs() < 0.45
                && crossing >= 9
                && self.c.g.player.floor,
            "Road did not reach mill at {p:?}"
        );
        let deck = p.y.round() as i32 - 1;
        let kiln = ivec3(145, deck + 1, 0);
        let tile = ivec3(143, deck, 2);
        self.point_and_use(kiln.as_vec3() + Vec3::splat(0.5), Hearth)?;
        ensure!(self.c.g.pane == Pane::Pack && self.c.g.station(Hearth));
        self.still("district-kiln")?;
        self.rest(14)?;
        self.leave_and_turn()?;
        self.turn(tile.as_vec3() + vec3(0.5, 0.94, 0.5), 22)?;
        self.rest(7)?;
        ensure!(
            self.c
                .g
                .focus
                .is_some_and(|h| h.k == Herringbone && h.p == tile),
            "Tile miss: {:?}",
            self.c.g.focus
        );
        self.c.button(Left, true);
        for _ in 0..60 {
            self.tick()?;
            if self.c.g.world.get(tile) == Air {
                break;
            }
        }
        self.c.button(Left, false);
        self.rest(20)?;
        ensure!(self.c.g.world.get(tile) == Air && self.c.g.pack.count(Herringbone) == 1);
        let pocket = self.pack_pos(Herringbone)?;
        ensure!(
            pocket < crate::pack::BELT,
            "salvage was not in the visible belt"
        );
        self.tap(KeyE)?;
        self.rest(9)?;
        self.fast_transfer(Action::Slot(pocket), Left)?;
        let stored = self.pack_pos(Herringbone)?;
        ensure!(stored >= crate::pack::BELT && self.c.g.pack.count(Herringbone) == 1);
        self.still("salvage-in-pack")?;
        self.rest(13)?;
        self.leave_and_turn()?;
        // Aim at an intact neighbour: U should match it using exactly the
        // paid stock that was stowed. Don't call equip() as a fallback.
        let neighbour = tile - glam::IVec3::X;
        self.turn(neighbour.as_vec3() + vec3(0.5, 0.96, 0.5), 14)?;
        self.rest(6)?;
        ensure!(
            self.c.g.focus.is_some_and(|h| h.k == Herringbone),
            "No intact parquet for matching: {:?}",
            self.c.g.focus
        );
        self.still("match-this-board")?;
        self.tap(KeyU)?;
        ensure!(
            self.c.g.pack.active() == Stack::new(Herringbone, 1)
                && self.c.g.pack.slots[stored].empty()
                && self.c.g.pack.count(Herringbone) == 1
        );
        self.note(
            "Matched a floor board with U. One reclaimed tile moved out of the kit; none created.",
        );
        self.rest(13)?;
        self.still("salvaged-parquet")?;
        // The near lip hides the bottom of the hole at this distance.
        // Look through the opening at the lit face of the far board.
        self.turn(tile.as_vec3() + vec3(-0.05, 0.72, 0.5), 12)?;
        self.rest(5)?;
        let hit = self.c.g.focus.context("No floor lip")?;
        ensure!(hit.p + hit.normal == tile, "Floor lip aim {hit:?}");
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.rest(9)?;
        ensure!(self.c.g.world.get(tile) == Herringbone);
        self.note("Set the reclaimed board against its neighbour.");
        ensure!(self.c.g.pack.count(Herringbone) == 0);
        self.turn(tile.as_vec3() + vec3(0.5, 0.94, 0.5), 12)?;
        self.rest(15)?;
        self.still("floor-repaired")?;
        self.tap(F5)?;
        self.tap(Escape)?;
        self.choose(Action::Return, Left)?;
        self.rest(12)?;
        self.choose(Action::Start(false), Left)?;
        self.rest(18)?;
        ensure!(
            self.c.g.pane == Pane::Play
                && self.c.g.world.get(tile) == Herringbone
                && self.c.g.pack.count(Herringbone) == 0
                && self.c.g.player.p.distance(p) < 0.05
        );
        ensure!(
            self.c
                .g
                .focus
                .is_some_and(|h| h.k == Herringbone && h.p == tile)
        );
        self.still("reopened-parquet")?;
        self.turn(vec3(128.5, p.y + 2., 2.5), 28)?;
        self.rest(12)?;
        self.still("saved-in-the-port")?;
        self.note("Completed nine eastern chunk crossings after gathering and crafting; used the working kiln, mined and replaced one parquet tile, and reopened the same voyage at the restored floor.");
        self.rest(28)
    }
}
