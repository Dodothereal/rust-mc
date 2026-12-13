//! Three genuinely different landings. Script only normal title, typing,
//! movement, inventory, mining and save controls. No grants, world edits,
//! position overrides or loading the owner's actual shelves.
use super::*;
use crate::{
    chart_house::{Cmd, SEEDS},
    save,
    terrain::{Edition, Trail},
};
use glam::ivec3;
impl Voyage {
    pub(super) fn press_house(&mut self, cmd: Cmd) -> Result<()> {
        self.choose(Action::Desk(cmd), Left)
    }
    fn enter_text(&mut self, s: &str) -> Result<()> {
        ensure!(self.c.g.pane == Pane::Desk, "Text outside desk");
        for ch in s.chars() {
            ensure!(
                self.c.g.desk_typing(Some(ch.encode_utf8(&mut [0; 4]))),
                "Typing was not accepted"
            );
            self.rest(2)?;
        }
        self.note(&format!("entered {s}"));
        Ok(())
    }
    pub(super) fn take_chart(&mut self, seed: u32) -> Result<Trail> {
        self.rest(10)?;
        let d = self.c.g.desk.as_ref().context("No survey")?;
        ensure!(
            d.visible && d.issue().is_none() && d.seed() == Some(seed),
            "Not this chart"
        );
        let preview = d.sheet.clone().context("No measured columns")?;
        let title = d.name.clone();
        let trail = Trail::new(seed);
        self.press_house(Cmd::Confirm)?;
        ensure!(
            self.c.g.pane == Pane::Play
                && self.c.g.name == title
                && preview.matches(&self.c.g.world),
            "Survey <> landing mismatch"
        );
        ensure!(
            self.c.g.pack.slots.iter().all(|s| s.empty()),
            "Kit was not empty"
        );
        self.note(&format!(
            "{} • {} • seed {} • {} columns / {} voxels matched the preview, empty belt",
            title,
            trail.district.name(),
            seed,
            preview.cells.len(),
            preview.voxels.len()
        ));
        self.rest(26)?;
        Ok(trail)
    }
    pub(super) fn step_south(&mut self, trail: Trail, z: i32) -> Result<()> {
        self.walk(trail.track(z).0 as f32 + 0.5, z as f32 + 0.5)
    }
    pub(super) fn close_chart(&mut self) -> Result<()> {
        self.tap(Escape)?;
        self.rest(9)?;
        self.choose(Action::Return, Left)?;
        ensure!(
            self.c.g.pane == Pane::Title && self.c.g.records[0].is_some(),
            "Not saved to shelf"
        );
        self.rest(14)
    }
    pub(super) fn landfall(&mut self) -> Result<()> {
        let root = self.folder.join("charted-shelves");
        self.rest(30)?;
        self.still("chart-house")?;
        self.press_house(Cmd::Begin(false))?;
        self.rest(25)?;
        self.still("lantern-sound")?;
        self.press_house(Cmd::Roll)?;
        self.rest(17)?;
        self.press_house(Cmd::Seed)?;
        self.enter_text("5194")?;
        self.rest(18)?;
        self.press_house(Cmd::Name)?;
        self.enter_text("Copperlight")?;
        self.still("copper-cut")?;
        self.press_house(Cmd::Rotate(1))?;
        self.press_house(Cmd::Target(3))?;
        self.press_house(Cmd::Zoom(1))?;
        self.still("chalk-mark")?;
        self.rest(23)?;
        let trail = self.take_chart(5194)?;
        let h = trail.hand;
        let a = trail.reach;
        self.step_south(trail, 12)?;
        self.still("quarry-road")?;
        self.harvest(ivec3(2 * h, 16, 12), Cedar)?;
        self.craft(&[(0, 1)])?;
        self.tap(Digit8)?;
        self.step_south(trail, 13)?;
        self.step_south(trail, 13 + a)?;
        self.step_south(trail, 22)?;
        self.still("chalk-shelf")?;
        for z in 21..=23 {
            self.harvest(ivec3(h * (a + 2), 13, z), Limestone)?;
        }
        self.craft(&[(7, 1)])?;
        self.equip(Pick)?;
        self.step_south(trail, 18 + a)?;
        let (x, y) = trail.track(44);
        self.step_south(trail, 30)?;
        self.turn(
            vec3((x + 3 * h) as f32 + 0.5, (y + 5) as f32 + 0.5, 44.5),
            27,
        )?;
        self.still("above-the-cut")?;
        self.rest(23)?;
        self.step_south(trail, 18 + 3 * a)?;
        self.turn(
            vec3((x + 5 * h) as f32 + 0.5, (y + 7) as f32 + 0.5, 45.5),
            24,
        )?;
        self.still("windlass")?;
        self.rest(26)?;
        self.step_south(trail, 44)?;
        let cell = ivec3(x - 2 * h, y + 1, 44);
        self.harvest(cell, Vein)?;
        self.still("native-copper")?;
        ensure!(
            self.c.g.pack.count(Vein) == 1 && self.c.g.pack.count(Pick) == 1,
            "No earned metal or pick"
        );
        self.rest(15)?;
        let landing = self.c.g.player.p;
        self.close_chart()?;
        let path = save::file(&root, false);
        let before = std::fs::read_to_string(&path)?;
        self.press_house(Cmd::Begin(false))?;
        self.rest(12)?;
        self.enter_text("Copperlight Wharf")?;
        self.still("rename-only")?;
        self.rest(21)?;
        self.press_house(Cmd::Confirm)?;
        let after = std::fs::read_to_string(&path)?;
        ensure!(
            before != after && after == before.replacen("Copperlight", "Copperlight Wharf", 1),
            "Rename modified game data"
        );
        self.rest(28)?;
        self.still("chart-saved")?;
        self.choose(Action::Start(false), Left)?;
        ensure!(
            self.c.g.pane == Pane::Play
                && self.c.g.name == "Copperlight Wharf"
                && self.c.g.world.seed == 5194
                && self.c.g.world.edition == Edition::Districts(None)
                && self.c.g.world.get(cell) == Air
                && self.c.g.pack.count(Vein) == 1
                && self.c.g.pack.count(Pick) == 1
                && self.c.g.player.p.distance(landing) < 0.01,
            "Saved world was not restored"
        );
        self.note("Rename changed only the title. Position, copper, pick and excavated seam all survived reopening.");
        self.tap(KeyE)?;
        self.rest(22)?;
        self.still("copper-brought-back")?;
        self.rest(25)?;
        self.tap(KeyE)?;
        self.turn(
            vec3((x + 2 * h) as f32 + 0.5, (y + 1) as f32 + 0.88, 43.5),
            31,
        )?;
        self.still("assay-kiln")?;
        self.craft(&[(15, 1)])?;
        self.rest(55)?;
        self.still("the-refinery")?;
        self.rest(80)?;
        ensure!(
            self.c.g.pack.count(Bar) == 3
                && self.c.g.pack.count(Vein) == 0
                && self.c.g.fires.is_empty(),
            "Ore not converted to strips"
        );
        self.equip(Bar)?;
        self.still("from-the-seam")?;
        self.rest(18)?;
        self.close_chart()?;
        let proof = std::fs::read(&path)?;
        self.choose(Action::Shelf(3), Left)?;
        self.tap(KeyC)?;
        self.rest(23)?;
        self.still("saltmarsh")?;
        self.press_house(Cmd::Target(2))?;
        self.tap(ArrowUp)?;
        self.rest(18)?;
        let salt = self.take_chart(SEEDS[3])?;
        self.step_south(salt, 13)?;
        self.step_south(salt, 18)?;
        let (x, y) = salt.track(18);
        self.harvest(ivec3(x - 2 * salt.hand, y + 1, 18), Rush)?;
        let (mx, my) = salt.track(17);
        self.harvest(ivec3(mx - 2 * salt.hand, my + 1, 17), Rush)?;
        self.craft(&[(3, 2)])?;
        self.step_south(salt, 24)?;
        let (x, y) = salt.track(40);
        self.turn(vec3(x as f32 + 0.5, (y + 3) as f32, 40.5), 24)?;
        self.still("stilt-walk")?;
        self.rest(21)?;
        self.step_south(salt, 36)?;
        self.turn(
            vec3((x + 7 * salt.hand) as f32 + 0.5, (y + 3) as f32, 44.5),
            19,
        )?;
        self.still("drying-racks")?;
        self.rest(20)?;
        self.step_south(salt, 40)?;
        self.step_south(salt, 43)?;
        self.turn(
            vec3((x + 8 * salt.hand) as f32 + 0.5, (y + 4) as f32, 43.5),
            26,
        )?;
        self.still("the-sail-loft")?;
        self.rest(32)?;
        ensure!(self.c.g.pack.count(Ribbon) == 2, "Rush not woven");
        let (mx, my) = salt.track(43);
        self.walk((mx + 3 * salt.hand) as f32 + 0.5, 43.5)?;
        self.turn(
            vec3(
                (mx + 3 * salt.hand) as f32 + 0.5,
                (my + 1) as f32 + 0.6,
                45.5,
            ),
            20,
        )?;
        self.still("loft-spindle")?;
        self.craft(&[(20, 1)])?;
        ensure!(
            self.c.g.pack.count(Sail) == 6 && self.c.g.pack.count(Ribbon) == 0,
            "No cloth from braid"
        );
        self.equip(Sail)?;
        self.turn(
            vec3(
                (mx + 10 * salt.hand) as f32 + 0.5,
                (my + 4) as f32 + 0.5,
                41.5,
            ),
            23,
        )?;
        self.still("new-sail")?;
        self.rest(20)?;
        self.close_chart()?;
        self.choose(Action::Shelf(1), Left)?;
        self.press_house(Cmd::Begin(false))?;
        self.press_house(Cmd::Target(1))?;
        self.tap(BracketLeft)?;
        self.rest(20)?;
        self.still("birch-run")?;
        let run = self.take_chart(SEEDS[1])?;
        self.step_south(run, 13)?;
        self.step_south(run, 21)?;
        self.step_south(run, 24)?;
        let (x, y) = run.track(24);
        self.harvest(ivec3(x - 2 * run.hand, y + 1, 24), Birch)?;
        self.tap(Digit8)?;
        self.harvest(ivec3(x + 2 * run.hand, y + 1, 24), Bush)?;
        let replanted = ivec3(x + 2 * run.hand, y + 1, 24);
        self.equip(Berry)?;
        self.turn(replanted.as_vec3() + vec3(0.5, -0.01, 0.5), 17)?;
        self.c.physical_key(ShiftLeft, true);
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.c.physical_key(ShiftLeft, false);
        ensure!(
            self.c.g.world.get(replanted) == Seedling,
            "Not replanted: {:?}",
            self.c.g.focus
        );
        self.rest(21)?;
        self.still("next-crop")?;
        self.craft(&[(1, 1)])?;
        self.equip(Ivory)?;
        self.step_south(run, 29)?;
        let (x, y) = run.track(36);
        self.turn(vec3(x as f32 + 0.5, (y + 4) as f32, 36.5), 18)?;
        self.still("salt-birch-crossing")?;
        self.rest(27)?;
        self.step_south(run, 35)?;
        self.turn(vec3(x as f32 + 0.5, (y + 8) as f32, 38.5), 26)?;
        self.still("clerestory")?;
        self.rest(20)?;
        self.step_south(run, 37)?;
        self.turn(vec3((x + 11) as f32 + 0.5, 7.5, 37.5), 26)?;
        self.still("from-the-bridge")?;
        self.rest(25)?;
        self.step_south(run, 38)?;
        self.step_south(run, 44)?;
        self.turn(vec3(x as f32 + 0.5, (y + 5) as f32, 34.5), 28)?;
        self.still("across-the-creek")?;
        self.rest(30)?;
        ensure!(
            self.c.g.pack.count(Ivory) == 4 && self.c.g.pack.count(Berry) == 2,
            "Birch harvest not retained"
        );
        self.close_chart()?;
        self.choose(Action::Shelf(0), Left)?;
        ensure!(
            self.c.g.records[0]
                .as_ref()
                .is_some_and(|r| r.name == "Copperlight Wharf")
                && proof == std::fs::read(path)?,
            "Other landings changed the first shelf"
        );
        for i in [0, 1, 3] {
            ensure!(
                save::available(&save::shelf_path(&root, i)) == [true, false],
                "Unexpected shelf"
            );
        }
        ensure!(
            !save::shelf_path(&root, 2).exists(),
            "Unused shelf acquired data"
        );
        self.rest(26)?;
        self.still("three-landings")?;
        self.note("Chart House complete: three empty-belt expeditions, three distinct southern trails; pick and copper strips, braids woven into sailcloth, birch planks and berries earned, one replanted; other charts unchanged.");
        self.rest(16)
    }
}
