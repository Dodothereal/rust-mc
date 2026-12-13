//! Earned voyage. This begins in the bakery at the exact end of
//! playtest 6. No kit edits, position writes, clock changes or realm cheats.
use super::*;
use crate::{
    pilotage::{BUOYS, planar},
    soundings::{LENSES, NAMES, SITES},
};
impl Voyage {
    fn far_walk(&mut self, to: glam::Vec2, photo: Option<&str>) -> Result<()> {
        let q = self.c.g.world.edition.observatory().context("No island")?;
        let here = |g: &crate::sim::Game| planar(g.local_isle().unwrap());
        let distance = to.distance(here(&self.c.g));
        let target = q.as_vec3() + vec3(to.x, self.c.g.player.eye().y - distance * 0.126, to.y);
        self.turn(target, 26)?;
        self.c.physical_key(KeyW, true);
        let mut photo = photo;
        for _ in 0..410 {
            let at = here(&self.c.g);
            let d = to - at;
            if d.length() < 0.31 {
                break;
            }
            let n = d.normalize();
            let player = &self.c.g.player;
            let turn = (n.x.atan2(-n.y) - player.yaw + PI).rem_euclid(TAU) - PI;
            let scale = self.c.g.prefs.sensitivity as f32 * 0.000023;
            let jump = player.swim
                || player.p.y < 4.96
                || player.floor
                    && crate::sim::blocked(&self.c.g.world, player.p + vec3(n.x, 0., n.y) * 0.92);
            self.c.g.look(turn.clamp(-0.06, 0.06) / scale, 0.);
            self.c.physical_key(Space, jump);
            self.tick()?;
            if photo.is_some() && d.length() < distance * 0.51 {
                self.still(photo.take().unwrap())?;
            }
        }
        self.c.physical_key(KeyW, false);
        self.c.physical_key(Space, false);
        self.rest(21)?;
        let result = here(&self.c.g);
        self.note(&format!("Walked island deck: {result:.4?}"));
        ensure!(
            result.distance(to) < 0.92
                && self.c.g.player.floor
                && !self.c.g.player.blocked(&self.c.g.world),
            "Survey walk missed {to:?}, local {:?}",
            self.c.g.local_isle()
        );
        Ok(())
    }
    fn observe(&mut self, i: usize) -> Result<()> {
        let g = &self.c.g;
        ensure!(
            g.on_dial() == Some(i),
            "Not on dial {i} at {:?}",
            g.local_isle()
        );
        let lens = g.world.edition.observatory().unwrap() + LENSES[i];
        self.turn(lens.as_vec3() + Vec3::splat(0.5), 39)?;
        self.still(["pier-telescope", "evening-glass", "morning-glass"][i])?;
        self.c.physical_key(KeyC, true);
        self.rest(18)?;
        self.still(["north-sight", "west-sight", "east-sight"][i])?;
        let h = self.c.g.survey_ray().context("Empty sight")?;
        ensure!(h.p == lens, "Ray on {:?} rather than {lens}", h);
        self.note(&format!(
            "{}  /  {:.3} m optical ray to {:?}",
            NAMES[i], h.dist, h.p
        ));
        self.tap(KeyF)?;
        self.rest(13)?;
        self.c.physical_key(KeyC, false);
        self.rest(29)?;
        ensure!(self.c.g.bearings.done(i), "Missing station {i}");
        self.still(["north-fixed", "west-fixed", "east-fixed"][i])
    }
    pub(super) fn soundings(&mut self) -> Result<()> {
        self.note("Chapter five. One cake from the working bakery. Pay for a passage to an unedited sector of the Sound.");
        let voyage_start = self.c.g.log.sailed;
        ensure!(
            self.c.g.pack.count(Meal) == 3 && self.c.g.log.raised && self.c.g.choir.shipped == 2
        );
        self.walk(0.5, -4.5)?;
        self.equip(Skiff)?;
        self.turn(vec3(0.5, 8., -23.), 27)?;
        self.c.physical_key(KeyW, true);
        for _ in 0..290 {
            if self.c.g.player.p.z < -23.2 {
                break;
            }
            if self.c.g.player.p.y < 5. {
                self.c.physical_key(Space, true);
            }
            self.tick()?;
        }
        self.c.physical_key(KeyW, false);
        self.c.physical_key(Space, false);
        self.turn(vec3(-10.5, 5.88, -24.5), 18)?;
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        ensure!(
            self.c.g.log.aboard,
            "Relaunch missed at {:?}: {:?}",
            self.c.g.player.p,
            self.c.g.toast
        );
        self.rest(20)?;
        self.set_course(BUOYS[3], 3.7, Some("pilot-house-return"))?;
        self.tap(KeyN)?;
        self.rest(41)?;
        self.still("outbound-almanac")?;
        self.choose(Action::Passage, Left)?;
        self.rest(48)?;
        let g = &self.c.g;
        let q = g
            .world
            .edition
            .observatory()
            .context("Voyage did not set sail")?;
        ensure!(
            g.bearings.abroad
                && g.log.aboard
                && g.pack.count(Meal) == 2
                && g.pack.count(Skiff) == 1
        );
        ensure!(q.as_vec3().length() > 2_000_000.);
        self.still("astronomers-basin")?;
        let base = planar(q.as_vec3());
        let s = self.c.g.log.sailed;
        self.set_course(base + vec2(-4.5, 35.5), 1.85, Some("blue-arch"))?;
        self.set_course(base + vec2(4.5, 23.5), 1.55, Some("red-arch"))?;
        self.set_course(base + vec2(0.5, 12.5), 1.7, Some("approach-the-wharf"))?;
        self.turn(q.as_vec3() + vec3(0.5, 6.6, -2.), 19)?;
        self.still("fold-here")?;
        self.c.button(Right, true);
        self.tick()?;
        self.c.button(Right, false);
        ensure!(!self.c.g.log.aboard);
        self.far_walk(vec2(0.5, -1.5), Some("up-the-pier"))?;
        self.observe(0)?;
        self.far_walk(vec2(0.5, -10.5), Some("gold-stair"))?;
        self.far_walk(
            planar(SITES[1].as_vec3()) + glam::Vec2::splat(0.5),
            Some("west-terrace"),
        )?;
        self.observe(1)?;
        self.tap(KeyN)?;
        self.rest(25)?;
        self.still("two-recorded")?;
        self.tap(KeyN)?;
        self.far_walk(
            planar(SITES[2].as_vec3()) + glam::Vec2::splat(0.5),
            Some("across-the-meridian"),
        )?;
        self.observe(2)?;
        ensure!(self.c.g.bearings.complete());
        self.turn((q + LENSES[0]).as_vec3() + Vec3::splat(0.5), 21)?;
        self.c.physical_key(KeyC, true);
        self.rest(13)?;
        self.tap(KeyF)?;
        self.c.physical_key(KeyC, false);
        self.rest(19)?;
        let mark = self.c.g.site(q + LENSES[0]);
        ensure!(
            self.c.g.bearings.mark == Some(mark),
            "No distant bearing {:?}",
            self.c.g.bearings
        );
        self.still("charted-from-the-east")?;
        self.turn(q.as_vec3() + vec3(0.5, 15., 24.5), 64)?;
        self.still("farewell-to-the-terrace")?;
        self.tap(KeyN)?;
        self.rest(34)?;
        self.still("three-fixes")?;
        self.tap(Enter)?;
        self.rest(55)?;
        ensure!(
            !self.c.g.bearings.abroad
                && self.c.g.player.p.length() < 56.
                && self.c.g.pane == Pane::Play
        );
        self.still("back-in-the-sound")?;
        self.turn(vec3(-15.5, 28.5, -42.5), 33)?;
        self.c.physical_key(KeyC, true);
        self.rest(20)?;
        self.still("navigator-at-home")?;
        self.tap(KeyF)?;
        self.c.physical_key(KeyC, false);
        self.rest(15)?;
        let g = &self.c.g;
        ensure!(
            g.bearings
                .mark
                .is_some_and(|p| p != mark && p[1].abs() < 150)
                && g.pack.count(Meal) == 2
                && g.pack.count(Skiff) == 1,
            "Instrument did not survive the return: {:?}",
            g.bearings
        );
        let sailed = g.log.sailed;
        ensure!(sailed - s > 40.);
        self.tap(KeyN)?;
        self.rest(32)?;
        self.still("earned-navigation")?;
        self.choose(Action::EraseFix, Left)?;
        ensure!(self.c.g.bearings.mark.is_none());
        self.tap(KeyN)?;
        self.rest(22)?;
        self.still("survey-complete")?;
        self.note(&format!("Fifth chapter complete. Sector {q:?}; {:.2} m sailed in it, {:.2} m in chapter. Three optical rays, a cross-terrace pin and a fresh home sight. One cake paid, two remain. Folded skiff returned.",sailed-s,sailed-voyage_start));
        Ok(())
    }
}
