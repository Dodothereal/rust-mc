//! The Far Meridian: travel to a real distant patch of Lantern Sound.
//! The return tide never checks cargo. The instrument is an attunement,
//! not a second copy of a carried item, and each reading uses the real ray.
use crate::{
    catalogue::Kind::*,
    pilotage::{LEVEL, clear_channel, planar},
    sim::{Cue, Game, Pane},
    terrain::{Edition, Realm, key},
    world::Hit,
};
use glam::{IVec2, IVec3, Vec2, Vec3, ivec2, ivec3, vec2, vec3};
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode::KeyC;
pub const CHARTS: u8 = 16;
pub const RANGE: f32 = 68.;
pub const SITES: [IVec3; 3] = [ivec3(0, 5, -2), ivec3(-18, 8, -11), ivec3(18, 8, -11)];
pub const LENSES: [IVec3; 3] = [ivec3(0, 23, -42), ivec3(-40, 18, -32), ivec3(40, 18, -32)];
pub const NAMES: [&str; 3] = ["North star", "Evening star", "Morning star"];
pub const DIALS: [&str; 3] = ["Pier", "West terrace", "East terrace"];
pub const INKS: [u32; 3] = [0xffc257, 0x68e4ed, 0xff8ea1];
pub const EMBARK: Vec2 = vec2(-5.5, 55.5);
pub const MOOR: Vec2 = vec2(0.5, 13.5);
pub const ARCHES: [(i32, i32); 2] = [(-5, 42), (3, 25)];

/// Choose an untouched region rather than stamping across an imported build.
/// Every option crosses two floating-origin seams in the same voyage.
pub fn anchor(id: u8) -> IVec3 {
    let extra = i32::from(id / 4) * 65_536;
    let x = 1_572_864 + extra;
    let z = 1_310_720 + extra;
    ivec3(
        if id & 1 == 0 { x } else { -x },
        0,
        if id & 2 == 0 { -z } else { z },
    )
}
impl Edition {
    pub fn repaired(self) -> bool {
        matches!(
            self,
            Self::Channel | Self::Meridian(_) | Self::Coast(_) | Self::Districts(_)
        )
    }
    pub fn observatory(self) -> Option<IVec3> {
        self.sector().map(anchor)
    }
    pub fn sector(self) -> Option<u8> {
        match self {
            Self::Meridian(id) | Self::Coast(Some(id)) | Self::Districts(Some(id)) => Some(id),
            _ => None,
        }
    }
    pub fn with_sector(self, id: u8) -> Self {
        match self {
            Self::Coast(_) => Self::Coast(Some(id)),
            Self::Districts(_) => Self::Districts(Some(id)),
            _ => Self::Meridian(id),
        }
    }
}
pub fn fixed(edition: Edition, realm: Realm, at: IVec3) -> bool {
    realm == Realm::Sound
        && edition.observatory().is_some_and(|origin| {
            let p = at - origin;
            SITES.contains(&p) || LENSES.contains(&p)
        })
}
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Bearings {
    pub fixes: u8,
    pub abroad: bool,
    pub mark: Option<[i32; 4]>,
}
impl Bearings {
    pub fn valid(self, edition: Option<Edition>, realm: Realm, raised: bool) -> bool {
        match edition.and_then(Edition::sector) {
            Some(i) => {
                i < CHARTS
                    && raised
                    && (!self.abroad || realm == Realm::Sound)
                    && self.fixes <= 7
                    && self
                        .mark
                        .is_none_or(|p| self.complete() && crate::tending::site_ok(&p))
            }
            _ => self == Self::default(),
        }
    }
    pub fn complete(self) -> bool {
        self.fixes == 7
    }
    pub fn done(self, i: usize) -> bool {
        self.fixes & (1 << i) != 0
    }
    pub fn next(self) -> Option<usize> {
        (0..3).find(|&i| !self.done(i))
    }
}
pub fn bearing(v: Vec2) -> u32 {
    (v.x.atan2(-v.y).to_degrees().round() as i32).rem_euclid(360) as u32
}
impl Game {
    pub fn local_isle(&self) -> Option<Vec3> {
        if self.world.realm != Realm::Sound {
            return None;
        }
        let origin = self.world.edition.observatory()?;
        Some((self.player.p - origin.as_vec3()) + self.player.carry)
    }
    pub fn on_dial(&self) -> Option<usize> {
        if self.log.aboard || self.player.flying || !self.player.floor {
            return None;
        }
        let p = self.local_isle()?;
        SITES.iter().position(|site| {
            let d = p - site.as_vec3() - vec3(0.5, 1., 0.5);
            d.y.abs() < 0.055 && planar(d).length_squared() <= 1.55 * 1.55
        })
    }
    pub fn navigator(&self) -> bool {
        self.keys.has(KeyC)
            && (self.bearings.abroad || self.bearings.complete())
            && self.pane == Pane::Play
    }
    pub fn survey_ray(&self) -> Option<Hit> {
        let v = self.view();
        self.world
            .ray_split(v.eye, v.carry, v.forward, RANGE)
            .filter(|h| h.k != Bed && crate::tending::site_ok(&self.site(h.p)))
    }
    pub fn guidance(&self) -> Option<Vec2> {
        if self.bearings.abroad
            && let Some(local) = self.local_isle()
            && let Some(i) = self.bearings.next()
        {
            let here = planar(local);
            let d = if self.log.aboard {
                let mut next = MOOR;
                for (x, z) in ARCHES {
                    if here.y > z as f32 + 3.2 {
                        next = vec2(x as f32 + 0.5, z as f32 + 0.5);
                        break;
                    }
                }
                next
            } else if let Some(at) = self.on_dial()
                && !self.bearings.done(at)
            {
                planar(LENSES[at].as_vec3()) + Vec2::splat(0.5)
            } else {
                planar(SITES[i].as_vec3()) + Vec2::splat(0.5)
            };
            return Some(d - here);
        }
        let [r, x, _, z] = self.bearings.mark?;
        if self.world.realm as i32 != r {
            return None;
        }
        Some(
            vec2(x as f32 + 0.5, z as f32 + 0.5)
                - planar(self.player.p)
                - planar(self.player.carry),
        )
    }

    /// The route takes exactly one provision on first transit only.
    /// No item changes until both departure and arrival are known to be safe.
    pub fn passage_status(&self) -> Result<(), &'static str> {
        if self.bearings.abroad {
            return Ok(());
        }
        if !self.world.edition.repaired() {
            return Err("Use a channel-edition chart (playtest 4 or later).");
        }
        if !self.log.raised {
            return Err("Light Pilot House on the M chart first.");
        }
        if !self.log.aboard || self.near_marker() != Some(3) {
            return Err("Bring the skiff within 5 m of Pilot House.");
        }
        if self.world.edition.sector().is_none() && self.pack.count(Meal) == 0 {
            return Err("Stow one sun cake from the kiln.");
        }
        Ok(())
    }

    fn destination(&self) -> Option<u8> {
        if let Some(id) = self.world.edition.sector() {
            return Some(id);
        }
        (0..CHARTS).find(|&i| {
            let at = anchor(i);
            let clear = |x: i32, z: i32| (at.x - x).abs() > 146 || (at.z - z).abs() > 146;
            self.world.changes[Realm::Sound as usize]
                .keys()
                .all(|p| clear(p[0], p[2]))
                && self
                    .lockers
                    .keys()
                    .chain(self.fires.keys())
                    .chain(self.garden.keys())
                    .all(|p| p[0] != Realm::Sound as i32 || clear(p[1], p[3]))
                && self
                    .drops
                    .iter()
                    .all(|d| clear(d.pos.x.floor() as i32, d.pos.z.floor() as i32))
        })
    }
    pub fn take_passage(&mut self) {
        if self.pane != Pane::Almanac || self.portal.is_some() {
            return;
        }
        if let Err(why) = self.passage_status() {
            self.tip(why);
            return;
        }
        if self.bearings.abroad {
            self.open(Pane::Play);
            if !self.respawn() {
                return;
            }
            self.dust.clear();
            self.wake = Default::default();
            self.tip("Lantern Sound    /    The return tide carried you home.");
        } else {
            let Some(id) = self.destination() else {
                self.tip("No clear ocean sector. Your saved builds have not been touched.");
                return;
            };
            let before = self.world.edition;
            let source = self.world.center;
            let anchor = anchor(id);
            let target = planar(anchor.as_vec3()) + EMBARK;
            self.world.edition = before.with_sector(id);
            self.world
                .cross(Realm::Sound, key(target.x as i32, target.y as i32));
            let berth = std::iter::once(IVec2::ZERO)
                .chain(
                    (1..=12).flat_map(|d| [ivec2(-d, 0), ivec2(d, 0), ivec2(0, d), ivec2(0, -d)]),
                )
                // If a builder has filled the cardinal moorings, descend
                // the marked approach in search of another full hull span.
                .chain((0..=38).flat_map(|j| (-7..=16).map(move |u| ivec2(u, -j))))
                .map(|shift| target + shift.as_vec2())
                .find(|&dest| clear_channel(&self.world, dest, Vec2::ZERO));
            let Some(dest) = berth else {
                self.world.edition = before;
                self.world.cross(Realm::Sound, source);
                self.tip("The landing channel is blocked. No fare taken.");
                return;
            };
            if before.sector().is_none() {
                let slot = self
                    .pack
                    .slots
                    .iter_mut()
                    .find(|s| s.kind == Meal && s.n > 0)
                    .expect("checked provisions");
                slot.take(1);
            }
            self.open(Pane::Play);
            self.bearings.abroad = true;
            self.player.p = vec3(dest.x, LEVEL + 0.02, dest.y);
            self.player.carry = Vec3::ZERO;
            self.player.vel = Vec3::ZERO;
            self.player.yaw = 0.;
            self.player.pitch = -0.08;
            self.player.flying = false;
            self.player.floor = false;
            self.wake = Default::default();
            self.log.heading = 0.;
            self.wake.camera = self.log.camera as u8 as f32;
            self.wake.sail = 0.45;
            self.dust.clear();
            self.populate();
            self.tip("The Far Meridian    /    Follow the arches to the pier.");
        }
        self.focus = None;
        self.keys = Default::default();
        self.passage = 1.;
        self.hurt = 0.;
        self.submerged = 0.;
        self.arrivals = 0.;
        self.intro = 0.;
        self.pending_save = true;
        self.cues.push(Cue::Chime);
    }
    pub fn take_sighting(&mut self) {
        if !self.navigator() || self.portal.is_some() {
            return;
        }
        if !self.bearings.complete() {
            let Some(i) = self.on_dial() else {
                self.tip("Stand still on an engraved dial to take a sight.");
                return;
            };
            if self.bearings.done(i) {
                self.tip("That station is already on your chart.");
                return;
            }
            let origin = self.world.edition.observatory().expect("dial is a station");
            if self.survey_ray().is_some_and(|h| h.p == origin + LENSES[i]) {
                self.bearings.fixes |= 1 << i;
                self.cues.push(Cue::Buoy(i as u8));
                if self.bearings.complete() {
                    self.cues.push(Cue::Call);
                    self.whistle = 9.;
                    self.tip(
                        "Navigator earned    /    C + F now pins any visible block within 68 m.",
                    );
                } else {
                    self.tip(format!(
                        "{} recorded    /    {} of 3",
                        NAMES[i],
                        self.bearings.fixes.count_ones()
                    ));
                }
                self.pending_save = true;
            } else {
                self.tip(format!(
                    "Centre the {} lens. The sightline must be clear.",
                    NAMES[i].to_lowercase()
                ));
            }
            return;
        }
        let Some(hit) = self.survey_ray() else {
            self.tip("No visible block within 68 m.");
            return;
        };
        let mark = self.site(hit.p);
        if self.bearings.mark == Some(mark) {
            self.bearings.mark = None;
            self.tip("Bearing cleared.");
        } else {
            self.bearings.mark = Some(mark);
            self.tip(format!(
                "Pinned {}   /   {} · {} · {}",
                hit.k.name(),
                hit.p.x,
                hit.p.y,
                hit.p.z
            ));
        }
        self.cues.push(Cue::Switch);
        self.pending_save = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pack::Stack,
        pilotage::BUOYS,
        save,
        sim::{Action, STEP},
        terrain::{Chunk, SEED},
    };
    use winit::keyboard::KeyCode::{self, *};
    fn tap(g: &mut Game, k: KeyCode) {
        g.press(k, true);
        g.press(k, false);
    }
    fn skipper(n: u16) -> Game {
        let mut g = Game::new(SEED, false);
        g.player.p = vec3(BUOYS[3].x, LEVEL, BUOYS[3].y);
        g.pack.add(Stack::new(Skiff, 1));
        if n > 0 {
            g.pack.add(Stack::new(Meal, n));
        }
        g.solved = true;
        g.log.raised = true;
        g.log.marks = 7;
        g.launch();
        assert!(g.log.aboard);
        g
    }
    fn stow(g: &mut Game) {
        tap(g, KeyN);
        assert_eq!(g.pane, Pane::Almanac);
        tap(g, Enter);
    }
    fn stand(g: &mut Game, i: usize) -> IVec3 {
        if g.log.aboard {
            g.fold();
        }
        let a = g.world.edition.observatory().unwrap();
        let tile = a + SITES[i];
        let q = a + LENSES[i];
        g.world.cross(Realm::Sound, key(tile.x, tile.z));
        g.player.p = tile.as_vec3() + vec3(0.5, 1.001, 0.5);
        g.player.carry = Vec3::ZERO;
        g.player.vel = Vec3::ZERO;
        g.player.floor = true;
        g.player.face(q.as_vec3() + Vec3::splat(0.5));
        assert_eq!(g.on_dial(), Some(i));
        assert!(!g.player.blocked(&g.world));
        assert!(!g.world.edit(tile, Air) && !g.world.edit(q, Air));
        q
    }
    #[test]
    fn provision_and_signal_are_both_required_and_a_return_is_free() {
        let mut g = skipper(0);
        stow(&mut g);
        assert_eq!(g.pane, Pane::Almanac);
        g.pack.add(Stack::new(Meal, 1));
        g.log.raised = false;
        tap(&mut g, Enter);
        assert_eq!(g.pane, Pane::Almanac);
        assert_eq!(g.pack.count(Meal), 1);
        g.log.raised = true;
        g.action(Action::Passage, true);
        assert_eq!(g.pane, Pane::Almanac);
        assert_eq!(g.pack.count(Meal), 1);
        tap(&mut g, Enter);
        assert_eq!(g.world.edition, Edition::Meridian(0));
        assert!(g.bearings.abroad && g.log.aboard && g.pane == Pane::Play);
        assert_eq!(g.pack.count(Meal), 0);
        g.fold();
        tap(&mut g, KeyQ);
        assert_eq!(g.pack.count(Skiff), 0);
        assert_eq!(g.drops.len(), 1);
        stow(&mut g);
        assert_eq!(g.pane, Pane::Play);
        assert!(!g.bearings.abroad && !g.log.aboard && g.player.p.length() < 50.);
        assert_eq!(g.pack.count(Skiff), 0);
        assert_eq!(g.drops[0].stack, Stack::new(Skiff, 1));
    }
    #[test]
    fn old_far_builds_are_never_stamped_over_and_legacy_sheets_cannot_be_charged() {
        let mut g = skipper(3);
        for id in 0..CHARTS {
            g.world.changes[0].insert((anchor(id) + SITES[0]).to_array(), Tile);
        }
        let original = g.world.changes.clone();
        stow(&mut g);
        assert!(g.log.aboard && !g.bearings.abroad && g.world.edition == Edition::Channel);
        assert_eq!(g.world.changes, original);
        assert_eq!(g.pack.count(Meal), 3);
        g.world.changes[0].remove(&(anchor(11) + SITES[0]).to_array());
        for v in [Edition::Early, Edition::Survey] {
            g.world.edition = v;
            tap(&mut g, Enter);
            assert_eq!(g.pane, Pane::Almanac);
            assert_eq!(g.pack.count(Meal), 3);
        }
        g.world.edition = Edition::Channel;
        let before = g.world.changes.clone();
        tap(&mut g, Enter);
        assert_eq!(g.world.edition, Edition::Meridian(11));
        assert!(g.log.aboard && g.bearings.abroad);
        assert_eq!(g.world.changes, before);
        assert_eq!(g.pack.count(Meal), 2);
        // Edition transition does not modify any existing towns, mineral
        // galleries, or unrelated coastlines, including in the other realms.
        for realm in [Realm::Sound, Realm::Orchard, Realm::Hollow] {
            for k in [
                key(0, 0),
                key(23, -17),
                key(1_000_000, -55_926),
                key(-100, 73),
            ] {
                let c = Chunk::for_chart(k, realm, SEED, Edition::Channel);
                let d = Chunk::for_chart(k, realm, SEED, g.world.edition);
                for x in 0..16 {
                    for z in 0..16 {
                        assert_eq!(c.column(x, z), d.column(x, z));
                    }
                }
            }
        }
    }

    #[test]
    fn occlusion_wrong_station_and_an_unearned_pin_are_not_sights() {
        let mut g = skipper(2);
        stow(&mut g);
        let hit = stand(&mut g, 0);
        g.press(KeyC, true);
        let a = anchor(0);
        g.player.face((a + LENSES[1]).as_vec3() + Vec3::splat(0.5));
        tap(&mut g, KeyF);
        assert_eq!(g.bearings.fixes, 0);
        g.player.face(hit.as_vec3() + Vec3::splat(0.5));
        assert_eq!(g.survey_ray().unwrap().p, hit);
        g.player.floor = false;
        tap(&mut g, KeyF);
        assert_eq!(g.bearings.fixes, 0);
        g.player.floor = true;
        let post = a + ivec3(0, 10, -10);
        assert!(g.world.edit(post, Boards));
        assert_eq!(g.survey_ray().unwrap().p, post);
        tap(&mut g, KeyF);
        assert_eq!(g.bearings.fixes, 0);
        assert_eq!(g.bearings.mark, None);
        assert!(g.world.edit(post, Air));
        tap(&mut g, KeyF);
        tap(&mut g, KeyF);
        assert_eq!(g.bearings.fixes, 1);
        assert_eq!(g.bearings.mark, None);
    }

    #[test]
    fn real_sightlines_are_unobstructed_in_every_signed_sector() {
        for id in 0..CHARTS {
            let mut g = skipper(1);
            g.world.edition = Edition::Meridian(id);
            stow(&mut g);
            assert!(g.bearings.abroad && g.log.aboard);
            for i in [2, 0, 1] {
                let lens = stand(&mut g, i);
                g.press(KeyC, true);
                let hit = g.survey_ray().unwrap();
                assert_eq!(hit.p, lens);
                tap(&mut g, KeyF);
                g.press(KeyC, false);
                assert!(g.bearings.done(i));
            }
            assert!(g.bearings.complete());
            assert_eq!(g.pack.count(Meal), 1);
        }
    }

    #[test]
    fn sight_book_marks_paid_return_and_partial_progress_survive_disk() -> anyhow::Result<()> {
        let folder = std::path::PathBuf::from("target").join(format!(
            "almanac-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut g = skipper(1);
        stow(&mut g);
        for _ in 0..24 {
            g.tick(STEP);
        }
        let cycle = |g: &mut Game| -> anyhow::Result<()> {
            let before = g.bearings;
            save::write(&folder, g)?;
            save::start(&folder, g, false)?;
            assert_eq!(g.bearings, before);
            assert_eq!(g.pane, Pane::Play);
            assert_eq!(g.pack.count(Meal), 0);
            assert_eq!(g.pack.count(Skiff), 1);
            assert_eq!(g.world.edition, Edition::Meridian(0));
            Ok(())
        };
        cycle(&mut g)?;
        assert!(g.log.aboard);
        let mut last = None;
        for i in [1, 2, 0] {
            let lens = stand(&mut g, i);
            g.press(KeyC, true);
            tap(&mut g, KeyF);
            g.press(KeyC, false);
            assert!(g.bearings.done(i));
            cycle(&mut g)?;
            last = Some(g.site(lens));
        }
        assert!(g.bearings.complete());
        g.press(KeyC, true);
        tap(&mut g, KeyF);
        g.press(KeyC, false);
        assert_eq!(g.bearings.mark, last);
        cycle(&mut g)?;
        tap(&mut g, KeyM);
        assert_eq!(g.pane, Pane::Almanac);
        g.action(Action::Passage, false);
        cycle(&mut g)?;
        assert!(!g.bearings.abroad && g.bearings.complete());
        assert_eq!(g.bearings.mark, last);
        g.player.p = vec3(BUOYS[3].x, LEVEL, BUOYS[3].y);
        g.launch();
        stow(&mut g);
        assert!(g.bearings.abroad && g.log.aboard);
        cycle(&mut g)?;
        tap(&mut g, KeyN);
        tap(&mut g, KeyX);
        assert_eq!(g.bearings.mark, None);
        tap(&mut g, KeyN);
        tap(&mut g, Escape);
        g.action(Action::Recall, false);
        g.action(Action::Recall, false);
        assert!(!g.bearings.abroad && g.bearings.complete());
        cycle(&mut g)?;
        std::fs::remove_dir_all(&folder)?;
        Ok(())
    }

    #[test]
    fn new_coasts_keep_the_southern_works_and_edits_across_paid_passage_and_disk()
    -> anyhow::Result<()> {
        // Fixture setup only: the separate no-grant route covers starting kits.
        // Set the last marker, notch a trail and supply one meal and a skiff.
        for seed in [5194, 2873, 3606, u32::MAX] {
            let folder = std::path::PathBuf::from("target").join(format!(
                "charted-crossing-{}-{}-{}",
                seed,
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            let mut g = Game::land(seed, false, Edition::Coast(None));
            let (x, y) = crate::terrain::Trail::new(seed).track(44);
            let notch = ivec3(x, y, 44);
            let next = notch + IVec3::X;
            let surface = g.world.get(next);
            assert!(surface.solid());
            assert!(g.world.edit(notch, Green));
            g.player.p = vec3(BUOYS[3].x, LEVEL, BUOYS[3].y);
            g.pack.add(Stack::new(Skiff, 1));
            g.pack.add(Stack::new(Meal, 1));
            g.solved = true;
            g.log.raised = true;
            g.log.marks = 7;
            for _ in 0..2 {
                g.player.p = vec3(BUOYS[3].x, LEVEL, BUOYS[3].y);
                g.launch();
                assert!(g.log.aboard, "Cannot launch {seed}");
                stow(&mut g);
                assert!(g.bearings.abroad && g.log.aboard);
                for abroad in [true, false] {
                    if !abroad {
                        stow(&mut g);
                    }
                    save::write(&folder, &mut g)?;
                    save::start(&folder, &mut g, false)?;
                    assert_eq!(g.bearings.abroad, abroad);
                    assert_eq!(g.pane, Pane::Play);
                    assert_eq!(g.world.seed, seed);
                    assert_eq!(g.world.edition, Edition::Coast(Some(0)));
                    assert_eq!(g.pack.count(Meal), 0);
                    assert_eq!(g.pack.count(Skiff), 1);
                    assert_eq!(g.world.changes[0].get(&notch.to_array()), Some(&Green));
                    if !abroad {
                        assert_eq!(g.world.get(notch), Green);
                        assert_eq!(g.world.get(next), surface);
                    }
                }
            }
            std::fs::remove_dir_all(&folder)?;
        }
        Ok(())
    }
    #[test]
    fn blocked_berths_and_a_built_over_home_do_not_maroon_a_returning_player() {
        let mut g = skipper(2);
        // Place a roof over a filled landing at the build ceiling.
        for y in 15..crate::terrain::TOP {
            g.world.edit(ivec3(0, y, 5), Boards);
        }
        stow(&mut g);
        assert!(g.log.aboard && g.bearings.abroad);
        let base = anchor(0) + ivec3(-6, crate::terrain::WATER, 55);
        for n in -13..=13 {
            for p in [base + ivec3(n, 0, 0), base + ivec3(0, 0, n)] {
                g.world.edit(p, Boards);
            }
        }
        let expected = g.world.changes.clone();
        stow(&mut g);
        assert!(!g.bearings.abroad && !g.player.blocked(&g.world));
        assert_eq!(g.pack.count(Meal), 1);
        g.player.p = vec3(BUOYS[3].x, LEVEL, BUOYS[3].y);
        g.launch();
        stow(&mut g);
        assert!(g.log.aboard && g.bearings.abroad);
        assert!(clear_channel(
            &g.world,
            planar(g.player.p),
            planar(g.player.carry)
        ));
        assert_eq!(g.world.changes, expected);
        assert_eq!(g.pack.count(Meal), 1);
        assert_ne!(planar(g.local_isle().unwrap()), EMBARK);
    }
}
