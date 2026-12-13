//! Rain Garden. Film from the unmodified expedition, not the synthetic
//! rendering comparison in squall_lab. The only clock is the player's.
use super::*;
use crate::{sim::Game, terrain::focus_box};
use glam::ivec3;
const UNDER: IVec3 = ivec3(1, 16, 1);
const FREE: IVec3 = ivec3(0, 16, 3);
const PANE: IVec3 = ivec3(1, 18, 1);
pub(super) fn log_garden(frame: usize, g: &Game, s: &mut String) -> Result<()> {
    use std::fmt::Write as _;
    if s.is_empty() {
        writeln!(
            s,
            "frame,played,sky,pulse,pane,indoor,degree_in,roof_in,rain_in,brine_in,moth_in,outdoor,degree_out,roof_out,rain_out,brine_out,moth_out,berries,panes_installed"
        )?;
    }
    if g.pane != Pane::Play || g.garden.is_empty() {
        return Ok(());
    }
    write!(
        s,
        "{frame},{:.6},{:.6},{:.7},{:?}",
        g.played,
        g.storm,
        g.growth_clock,
        g.world.get(PANE)
    )?;
    for p in [UNDER, FREE] {
        let r = g.roots(p);
        let stage = g.world.get(p);
        let progress = if stage == Bush {
            crate::tending::FRUIT
        } else {
            g.garden.get(&g.site(p)).copied().unwrap_or_default()
        };
        write!(
            s,
            ",{stage:?},{progress},{:?},{},{},{}",
            r.cover.unwrap_or(Air),
            r.soaking,
            r.brine,
            r.moth
        )?;
    }
    let panes = (0..=2)
        .flat_map(|z| (0..=1).map(move |x| ivec3(x, 18, z)))
        .filter(|&p| g.world.get(p) == Bellglass)
        .count();
    writeln!(s, ",{},{}", g.pack.count(Berry), panes)?;
    ensure!(
        g.pack.count(Bellglass)
            + panes as u16
            + g.drops
                .iter()
                .filter(|d| d.stack.kind == Bellglass)
                .map(|d| d.stack.n)
                .sum::<u16>()
            == 6,
        "panel loss at {frame}"
    );
    Ok(())
}
impl Voyage {
    fn plant_berry(&mut self, cell: IVec3) -> Result<()> {
        self.turn(cell.as_vec3() + vec3(0.5, -0.01, 0.5), 23)?;
        self.rest(8)?;
        let hit = self.c.g.focus.context("No soil")?;
        ensure!(
            hit.p + hit.normal == cell && hit.normal == IVec3::Y,
            "Could not sow {cell:?}; {hit:?}"
        );
        let before = self.c.g.pack.count(Berry);
        self.c.physical_key(ShiftLeft, true);
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.c.physical_key(ShiftLeft, false);
        self.rest(15)?;
        ensure!(self.c.g.pack.count(Berry) + 1 == before && self.c.g.world.get(cell) == Seedling);
        self.note(&format!("Sow at {cell:?} at {:.3} s", self.c.g.played));
        Ok(())
    }
    fn study(&mut self, p: IVec3, name: &str) -> Result<()> {
        let k = self.c.g.world.get(p);
        self.turn(focus_box(p, k).0, 29)?;
        self.rest(22)?;
        let g = &self.c.g;
        let hit = g.focus.context("Crop out of reach")?;
        ensure!(hit.p == p, "Crop {p:?} hidden by {hit:?}");
        self.note(&format!(
            "Read {:?} at {:.3}s: {:?} / {:?}, {:?}",
            p,
            g.played,
            hit.k,
            g.garden.get(&g.site(p)),
            g.roots(p)
        ));
        self.still(name)?;
        self.rest(19)
    }
    fn glass_garden(&mut self) -> Result<()> {
        self.plant_berry(UNDER)?;
        self.plant_berry(FREE)?;
        self.study(FREE, "rain-fed")?;
        self.study(UNDER, "sheltered-roots")?;
        let g = &self.c.g;
        ensure!(
            g.pack.count(Berry) == 1
                && g.roots(UNDER).cover == Some(Bellglass)
                && !g.roots(UNDER).soaking
                && g.roots(FREE).soaking
        );
        self.archive_watch("mid-squall")?;
        self.rest(30)?;
        self.study(FREE, "early-flowers")?;
        ensure!(self.c.g.world.get(FREE) == BerryBloom && self.c.g.world.get(UNDER) == Seedling);
        self.study(UNDER, "slower-under-glass")?;
        self.turn(vec3(0.62, 17.29, 1.5), 28)?;
        self.rest(49)?;
        self.still("one-row-in-the-rain")?;
        self.turn(focus_box(FREE, Bush).0, 28)?;
        for _ in 0..182 {
            if self.c.g.world.get(FREE) == Bush {
                break;
            }
            self.tick()?;
        }
        let g = &self.c.g;
        ensure!(g.world.get(FREE) == Bush && g.world.get(UNDER) == BerryBloom);
        self.note(&format!("First sunhouse yield: exposed fruit at {:.2}s while sheltered row is still flowering, {} / 144",g.played,g.garden[&g.site(UNDER)]));
        self.rest(17)?;
        ensure!(self.c.g.focus.is_some_and(|h| h.p == FREE && h.k == Bush));
        self.still("one-row-ready")?;
        self.walk(1.35, 1.67)?;
        self.equip(Pick)?;
        self.turn(PANE.as_vec3() + Vec3::splat(0.5), 25)?;
        self.rest(4)?;
        self.still("expose-one-root")?;
        self.harvest(PANE, Bellglass)?;
        ensure!(self.c.g.roots(UNDER).soaking && self.c.g.pack.count(Bellglass) == 1);
        ensure!(
            self.c.g.world.get(UNDER) == BerryBloom,
            "Sheltered crop already ripe"
        );
        self.still("one-square-of-sky")?;
        self.study(UNDER, "soaked-after-lifting")?;
        for _ in 0..220 {
            if self.c.g.world.get(UNDER) == Bush {
                break;
            }
            self.tick()?;
        }
        self.study(UNDER, "after-the-shower")?;
        self.tap(KeyF)?;
        self.rest(21)?;
        ensure!(self.c.g.pack.count(Berry) == 4);
        self.study(FREE, "first-yield")?;
        self.tap(KeyF)?;
        self.rest(21)?;
        ensure!(self.c.g.pack.count(Berry) == 7);
        self.walk(2.84, 1.5)?;
        self.equip(Bellglass)?;
        self.turn(vec3(0.99, 18.43, 1.5), 34)?;
        let h = self.c.g.focus.context("No edge to restore")?;
        ensure!(h.p + h.normal == PANE, "Missing side of pane: {h:?}");
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.rest(22)?;
        ensure!(self.c.g.world.get(PANE) == Bellglass && self.c.g.pack.count(Bellglass) == 0);
        self.still("sealed-again")?;
        self.study(UNDER, "again-under-glass")?;
        self.walk(1.48, 5.21)?;
        self.turn(vec3(0.41, 17.04, 0.6), 28)?;
        self.rest(35)?;
        self.still("the-second-season")?;
        self.archive_watch("rebuilt-sunhouse")?;
        self.rest(32)?;
        ensure!(
            self.c.g.pack.count(Berry) == 7
                && self.c.g.roots(UNDER).cover == Some(Bellglass)
                && self.c.g.roots(FREE).soaking
        );
        self.still("all-six-after-reopening")?;
        self.note("No grants. Six panes accounted for, seven berries, both plants rooted, two disk round trips.");
        self.rest(26)?;
        self.storm_room()
    }

    /// Build the shutters with the actual leftovers, close the room around
    /// the first harvest, then cut our way back into the storm. This is
    /// intentionally separate from the staged empty-room pixel oracle.
    fn storm_room(&mut self) -> Result<()> {
        ensure!(
            self.c.g.pack.count(Boards) == 7
                && self.c.g.pack.count(Sail) == 2
                && self.c.g.pack.count(Amber) == 1
        );
        self.walk(1.34, 1.52)?;
        self.equip(Boards)?;
        self.place(ivec3(2, 16, 1), Boards)?;
        self.equip(Amber)?;
        self.place(ivec3(2, 17, 1), Amber)?;
        self.walk(0.52, 1.50)?;
        self.equip(Boards)?;
        for x in [0, 1] {
            self.place(ivec3(x, 16, 0), Boards)?;
        }
        self.equip(Sail)?;
        for x in [1, 0] {
            self.place(ivec3(x, 17, 0), Sail)?;
        }
        self.equip(Boards)?;
        for x in [1, 0] {
            for y in [16, 17] {
                self.place(ivec3(x, y, 2), Boards)?;
            }
        }
        let g = &self.c.g;
        for x in 0..=1 {
            let p = ivec3(x, 16, 1);
            ensure!(g.world.get(p + IVec3::Y * 2) == Bellglass);
            ensure!(g.world.get(p - IVec3::Y).solid() && !g.world.receives_rain(p));
            for y in 16..=17 {
                for z in [0, 2] {
                    ensure!(g.world.get(ivec3(x, y, z)).solid());
                }
                for edge in [-1, 2] {
                    ensure!(g.world.get(ivec3(edge, y, 1)).solid());
                }
            }
        }
        ensure!(
            g.storm > 0.93
                && g.pack.count(Boards) == 0
                && g.pack.count(Sail) == 0
                && g.pack.count(Amber) == 0
        );
        self.note("Shutters closed. Four solid walls; listen for the panes above.");
        self.turn(focus_box(UNDER, Bush).0, 35)?;
        self.rest(53)?;
        self.still("quiet-room")?;
        self.turn(vec3(1.18, 18.65, 1.49), 47)?;
        self.rest(45)?;
        self.still("through-the-light")?;
        self.turn(vec3(0.55, 17.29, 2.52), 45)?;
        self.rest(32)?;
        self.still("drop-on-the-roof")?;
        self.harvest(ivec3(0, 17, 2), Boards)?;
        self.rest(44)?;
        self.still("shutter-open")?;
        self.harvest(ivec3(0, 16, 2), Boards)?;
        self.rest(14)?;
        self.tap(Digit8)?;
        self.walk(0.53, 7.72)?;
        ensure!(self.c.g.pack.count(Boards) == 2 && self.c.g.world.receives_rain(ivec3(0, 17, 5)));
        self.turn(vec3(0.96, 17.55, 1.54), 55)?;
        self.rest(64)?;
        self.still("home-in-a-storm")?;
        self.note("Walked out through the two reclaimed timbers into open rain.");
        self.rest(30)
    }

    fn lay_pane(&mut self, cell: IVec3) -> Result<()> {
        self.turn(cell.as_vec3() + vec3(0.5, 0.5, -0.01), 17)?;
        let hit = self.c.g.focus.context("Glass needs a beam")?;
        ensure!(
            hit.p + hit.normal == cell,
            "Panel target {cell:?} obscured by {hit:?}"
        );
        let before = self.c.g.pack.count(Bellglass);
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        self.rest(12)?;
        ensure!(
            self.c.g.pack.count(Bellglass) + 1 == before && self.c.g.world.get(cell) == Bellglass
        );
        self.note(&format!("Fit one paid pane at {cell:?}"));
        Ok(())
    }
    pub(super) fn rain_route(&mut self) -> Result<()> {
        self.note(&format!(
            "Rain Garden / fresh empty shelf, seed {SEED}; {WIDTH}×{HEIGHT} at {FPS}Hz"
        ));
        self.rest(23)?;
        self.still("rain-garden-menu")?;
        self.choose(Action::Start(false), Left)?;
        self.rest(28)?;
        let g = &self.c.g;
        ensure!(
            !g.creative
                && g.world.seed == SEED
                && g.pack.slots.iter().all(|s| s.empty())
                && g.garden.is_empty()
                && g.world.changes.iter().all(|s| s.is_empty())
        );
        self.still("before-the-squall")?;
        self.tap(Digit8)?;
        self.castaway()?;
        self.harvest(ivec3(6, 16, 0), Amber)?;
        self.walk(4.06, -1.34)?;
        self.harvest(ivec3(6, 16, -1), Amber)?;
        self.walk(5.37, -1.23)?;
        self.harvest(ivec3(7, 16, -1), Limestone)?;
        self.harvest(ivec3(6, 16, -2), Amber)?;
        self.craft(&[(4, 1), (10, 1)])?;
        self.walk(3.94, -1.42)?;
        self.equip(Hearth)?;
        self.place(ivec3(3, 16, -3), Hearth)?;
        self.walk(0.5, -1.66)?;
        self.turn(vec3(0.5, 8., -23.), 34)?;
        self.still("northern-bay")?;
        self.c.physical_key(KeyW, true);
        for _ in 0..250 {
            if self.c.g.player.p.y < 8.3 {
                break;
            }
            self.tick()?;
        }
        self.c.physical_key(KeyW, false);
        self.rest(15)?;
        self.turn(vec3(-13., 20., -43.), 36)?;
        self.rest(13)?;
        self.still("sea-of-sand")?;
        self.harvest(ivec3(0, 5, -17), Sand)?;
        self.harvest(ivec3(-1, 5, -17), Sand)?;
        ensure!(self.c.g.pack.count(Sand) == 2);
        // Re-use the actual pause command. Water and shore are not
        // demonstration modes: the return cannot create new ingredients.
        let kit = self.c.g.pack.slots.clone();
        self.tap(Escape)?;
        self.choose(Action::Recall, Left)?;
        self.choose(Action::Recall, Left)?;
        self.rest(19)?;
        ensure!(self.c.g.pane == Pane::Play && self.c.g.pack.slots == kit);
        self.walk(0.5, -1.47)?;
        self.turn(vec3(3.55, 16.75, -2.5), 24)?;
        self.rest(16)?;
        self.craft(&[(46, 1)])?;
        self.rest(43)?;
        self.still("a-batch-from-the-bay")?;
        self.rest(77)?;
        ensure!(
            self.c.g.pack.count(Bellglass) == 6
                && self.c.g.pack.count(Sand) == 0
                && self.c.g.pack.count(Limestone) == 0
        );
        self.note(&format!(
            "Fired a batch of six at {:.2}s, boards {}, lamps {}",
            self.c.g.played,
            self.c.g.pack.count(Boards),
            self.c.g.pack.count(Lamp)
        ));
        self.walk(0.57, 1.58)?;
        self.equip(Boards)?;
        for x in [-1, 0, 1] {
            self.place(ivec3(x, 16, -1), Boards)?;
        }
        self.place(ivec3(-1, 17, -1), Boards)?;
        self.equip(Lamp)?;
        self.place(ivec3(0, 17, -1), Lamp)?;
        self.place(ivec3(1, 17, -1), Lamp)?;
        self.equip(Boards)?;
        for x in [-1, 0, 1] {
            self.adjacent_board(ivec3(x, 17, -1), ivec3(x, 18, -1))?;
        }
        self.turn(vec3(0.5, 17.42, -0.45), 14)?;
        self.still("the-warm-wall")?;
        self.walk(0.55, 3.54)?;
        self.equip(Bellglass)?;
        for z in 0..=2 {
            for x in [1, 0] {
                self.lay_pane(ivec3(x, 18, z))?;
            }
        }
        self.note(&format!("Finished glazing at {:.2}s", self.c.g.played));
        self.walk(-0.49, 4.14)?;
        self.equip(Boards)?;
        for z in 0..=2 {
            self.place(ivec3(-1, 16, z), Boards)?;
        }
        for z in 0..=2 {
            self.adjacent_board(ivec3(-1, 18, z - 1), ivec3(-1, 18, z))?;
        }
        // Install a salvaged fitting beneath the lintel.
        self.place(ivec3(-1, 17, 0), Boards)?;
        self.equip(Green)?;
        self.place(ivec3(-1, 17, 1), Green)?;
        self.equip(Boards)?;
        self.place(ivec3(-1, 17, 2), Boards)?;
        self.walk(1.47, 4.44)?;
        self.turn(vec3(0.35, 17.41, 0.21), 28)?;
        self.rest(28)?;
        self.still("sunhouse")?;
        self.walk(4.44, 2.38)?;
        self.turn(vec3(0.43, 17.34, 0.35), 35)?;
        self.rest(36)?;
        self.still("missing-eaves")?;
        self.walk(4.6, -0.6)?;
        self.turn(vec3(-21., 22., -42.), 46)?;
        self.rest(23)?;
        self.still("sky-before-rain")?;
        self.note(&format!(
            "Built at {:.2}s, boards {}, lamps {}, storm {:.4}",
            self.c.g.played,
            self.c.g.pack.count(Boards),
            self.c.g.pack.count(Lamp),
            self.c.g.storm
        ));
        self.walk(3.62, 0.62)?;
        let wild = ivec3(2, 16, 0);
        self.turn(crate::terrain::focus_box(wild, Bush).0, 23)?;
        self.rest(23)?;
        self.still("roseberries")?;
        self.tap(KeyF)?;
        self.rest(17)?;
        ensure!(self.c.g.pack.count(Berry) == 3 && self.c.g.world.get(wild) == Seedling);
        self.turn(crate::terrain::focus_box(wild, Seedling).0, 16)?;
        self.rest(37)?;
        self.still("the-soil-clock")?;
        self.walk(3.79, 4.90)?;
        self.place(ivec3(3, 16, 3), Boards)?;
        self.equip(Lamp)?;
        self.place(ivec3(3, 17, 3), Lamp)?;
        self.walk(1.37, 5.62)?;
        self.turn(vec3(0.61, 17.41, 1.71), 31)?;
        self.rest(23)?;
        self.still("a-lamp-in-the-rain")?;
        self.walk(0.55, 1.35)?;
        self.turn(vec3(0.78, 19., 1.21), 42)?;
        self.rest(36)?;
        self.still("under-a-glass-roof")?;
        self.turn(vec3(2.56, 17.42, 4.71), 51)?;
        self.rest(19)?;
        self.still("the-first-drops")?;
        self.walk(1.38, 4.96)?;
        self.equip(Berry)?;
        self.note(&format!(
            "Time to sow: played {:.2}s, storm {:.4}, food {:.3}",
            self.c.g.played, self.c.g.storm, self.c.g.player.food
        ));
        self.glass_garden()
    }
}
