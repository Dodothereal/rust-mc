//! Small, persistent, player-driven changes to the three shores. Work happens
//! in the simulation, not in UI callbacks or on the wall clock. A suspended
//! game, an open recipe book or a test that cannot draw won't cook a second
//! meal or award a second harvest.
use crate::{
    catalogue::{
        Kind::{self, *},
        Pattern, RECIPES,
    },
    pack::Stack,
    sim::{Cue, Game},
    terrain::{BASE, TOP, key_at},
};
use glam::{IVec3, Vec3, ivec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Site = [i32; 4];
pub type Fires = BTreeMap<Site, Firing>;
pub type Garden = BTreeMap<Site, u16>;
pub const FLOWER: u16 = 64;
pub const FRUIT: u16 = 144;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Firing {
    /// Append-only recipe table index. Playtest 3 described only the output;
    /// in that chart each kiln output had exactly one corresponding pattern.
    #[serde(default)]
    pub recipe: Option<u16>,
    /// A chute-fed kiln holds its batch for the output chute or an explicit F.
    #[serde(default)]
    pub automated: bool,
    pub stock: Stack,
    pub left: f32,
    pub span: f32,
}
impl Firing {
    pub fn start(id: usize, stock: Stack, automated: bool) -> Self {
        let pattern = &RECIPES[id];
        debug_assert_eq!(pattern.product, stock.kind);
        debug_assert!(stock.n >= pattern.count);
        let batches = stock.n / pattern.count;
        let span = match stock.kind {
            Meal => 2.5,
            Bar => 4.2,
            Green => 5.,
            _ => 3.4,
        } + 1.5 * (batches - 1) as f32;
        Self {
            recipe: Some(id as u16),
            stock,
            automated,
            left: span,
            span,
        }
    }
    pub fn matches(&self, id: usize) -> bool {
        self.recipe.is_none_or(|v| usize::from(v) == id)
            && RECIPES
                .get(id)
                .is_some_and(|r| r.near == Hearth && r.product == self.stock.kind)
    }
    pub fn valid(&self) -> bool {
        self.stock.valid()
            && !self.stock.empty()
            && (0..RECIPES.len()).any(|i| self.matches(i))
            && (!self.automated
                || self.recipe.is_some_and(|id| {
                    RECIPES
                        .get(usize::from(id))
                        .is_some_and(|r| self.stock.n <= r.count)
                }))
            && (0.1..=600.).contains(&self.span)
            && (0.0..=self.span).contains(&self.left)
    }
    pub fn fraction(&self) -> f32 {
        1. - self.left / self.span
    }
}
pub fn site_ok(&[r, x, y, z]: &Site) -> bool {
    (0..3).contains(&r) && (BASE + 1..TOP).contains(&y) && crate::meridian::on_chart(x, z)
}
pub fn position(&[_, x, y, z]: &Site) -> IVec3 {
    ivec3(x, y, z)
}
pub fn soil(k: Kind) -> bool {
    matches!(k, Sward | Turf | Loam | Velvet | Frost)
}
fn neighbours(p: IVec3) -> [IVec3; 4] {
    [p - IVec3::X, p + IVec3::X, p - IVec3::Z, p + IVec3::Z]
}

/// A read-only root sample. The panel and the simulation use the same
/// local water source and the same threshold. Tide never stacks with rain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roots {
    pub brine: bool,
    pub cover: Option<Kind>,
    pub soaking: bool,
    pub moth: bool,
}
impl Roots {
    fn gather(
        world: &crate::world::World,
        fauna: &[crate::sim::Wildlife],
        p: IVec3,
        storm: f32,
    ) -> Self {
        let brine = neighbours(p - IVec3::Y)
            .into_iter()
            .any(|at| world.get(at) == Tide);
        let cover = world
            .rain_stop(p.x, p.z)
            .and_then(|(y, k)| (y >= p.y).then_some(k));
        let soaking = storm > crate::squall::SOAK && world.receives_rain(p);
        let center = p.as_vec3() + Vec3::splat(0.5);
        let moth = fauna.iter().any(|a| {
            a.style == 2 && !a.resting && (a.pos - center + a.carry).length_squared() < 2.8
        });
        Self {
            brine,
            cover,
            soaking,
            moth,
        }
    }
    pub fn rate(self) -> u16 {
        1 + u16::from(self.brine || self.soaking) + u16::from(self.moth)
    }
}
impl Game {
    pub fn roots(&self, p: IVec3) -> Roots {
        Roots::gather(&self.world, &self.fauna, p, self.storm)
    }
    pub fn site(&self, p: IVec3) -> Site {
        [self.world.realm as i32, p.x, p.y, p.z]
    }
    pub fn local_firing(&self) -> Option<(Site, Firing)> {
        let at = self.player.p.floor().as_ivec3();
        self.fires
            .iter()
            .filter(|(k, _)| {
                k[0] == self.world.realm as i32
                    && position(k).as_i64vec3().distance_squared(at.as_i64vec3()) <= 16
            })
            .min_by_key(|(k, _)| position(k).as_i64vec3().distance_squared(at.as_i64vec3()))
            .map(|(k, v)| (*k, *v))
    }
    /// One running batch must never make unrelated patterns look active.
    pub fn pattern_label(&self, index: usize) -> (bool, &'static str) {
        let r = &RECIPES[index];
        if !self.station(r.near) {
            return (false, r.near.name());
        }
        let enough = r.parts.iter().all(|&(k, n)| self.pack.count(k) >= n);
        if r.near != Hearth || self.creative {
            return if enough { (true, "MAKE") } else { (false, "") };
        }
        let at = self.player.p.floor().as_ivec3().as_i64vec3();
        let same = self
            .fires
            .iter()
            .filter(|(k, f)| {
                k[0] == self.world.realm as i32
                    && f.matches(index)
                    && position(k).as_i64vec3().distance_squared(at) <= 16
            })
            .min_by(|(_, a), (_, b)| a.left.total_cmp(&b.left));
        let active = same.map(|(_, f)| if f.left == 0. { "COLLECT" } else { "FIRING" });
        if self.free_kiln().is_none() {
            return (false, active.unwrap_or("BUSY"));
        }
        if enough {
            (true, if active.is_some() { "FIRE +" } else { "FIRE" })
        } else {
            (false, active.unwrap_or(""))
        }
    }
    pub fn free_kiln(&self) -> Option<Site> {
        let at = self.player.p.floor().as_ivec3();
        let mut closest = None;
        let mut cost = 17;
        for dz in -4..=4 {
            for dy in -4..=4 {
                for dx in -4..=4 {
                    let offset = ivec3(dx, dy, dz);
                    let d = offset.length_squared();
                    if d >= cost {
                        continue;
                    }
                    let p = at + offset;
                    if self.world.get(p) == Hearth && !self.fires.contains_key(&self.site(p)) {
                        cost = d;
                        closest = Some(self.site(p));
                    }
                }
            }
        }
        closest
    }
    /// Reserve whole batches with no partial debit. A job holds exactly one
    /// output stack; removing the kiln is prohibited until the player collects.
    pub fn start_firing(&mut self, id: usize, pattern: &Pattern) {
        let Some(site) = self.free_kiln() else {
            self.tip(if self.local_firing().is_some() {
                "The kiln is occupied. Close the kit while it fires."
            } else {
                "Stand within four paces of a kiln."
            });
            return;
        };
        let maximum = self.keys.shift();
        let stock = self.pack.reserve(pattern, maximum);
        if stock.empty() {
            self.tip("Check your materials and free space.");
            return;
        }
        let firing = Firing::start(id, stock, false);
        let span = firing.span;
        self.fires.insert(site, firing);
        self.tip(format!(
            "{}  ·  Close the kit to fire for {span:.1} s",
            stock.kind.name()
        ));
        self.cues.push(Cue::Craft);
    }
    pub fn fire_step(&mut self, dt: f32) {
        if self.fires.is_empty() {
            return;
        }
        let realm = self.world.realm as i32;
        let feet = self.player.p.floor().as_ivec3();
        let mut got = None;
        let pack = &mut self.pack;
        self.fires.retain(|site, firing| {
            firing.left = (firing.left - dt).max(0.);
            if firing.left <= 0.
                && !firing.automated
                && site[0] == realm
                && position(site)
                    .as_i64vec3()
                    .distance_squared(feet.as_i64vec3())
                    <= 16
            {
                let stock = firing.stock;
                firing.stock = pack.add(stock);
                let n = stock.n - firing.stock.n;
                if n > 0 {
                    got = Some((n, stock.kind));
                }
            }
            !firing.stock.empty()
        });
        if let Some((n, k)) = got {
            self.tip(format!("Fired  ·  {n} × {}", k.name()));
            self.cues.push(Cue::Collect);
        }
    }
    pub fn sow(&mut self) {
        let Some(hit) = self.focus else { return };
        if !soil(hit.k) || hit.normal != IVec3::Y {
            self.tip("Plant on top of soil, grass or moss.");
            return;
        }
        let p = hit.p + IVec3::Y;
        if self.world.get(p) != Air || !self.world.edit(p, Seedling) {
            return;
        }
        if !self.creative {
            self.pack.selected_mut().take(1);
        }
        self.garden.insert(self.site(p), 0);
        self.motion.begin(crate::hold::Gesture::Pour, Berry);
        self.swing = 0.;
        self.lift = 0.;
        self.tip(if self.prefs.hints {
            "Roseberry planted  ·  Rain and visiting moths help it grow."
        } else {
            "Roseberry planted"
        });
        self.cues.push(Cue::Build);
    }
    /// One physical plant becomes one seedling. A second picker (whether
    /// person, skipper or machine) sees the empty branch, even on this tick.
    pub fn pick_crop(&mut self, p: IVec3) -> bool {
        if self.world.get(p) != Bush || !self.world.edit(p, Seedling) {
            return false;
        }
        self.garden.insert(self.site(p), 0);
        true
    }
    pub fn reap(&mut self, p: IVec3) {
        if self.world.get(p) != Bush {
            return;
        }
        let mut next = self.pack.clone();
        if !next.add(Stack::new(Berry, 3)).empty() {
            self.tip("Make room for three roseberries.");
            return;
        }
        if !self.pick_crop(p) {
            return;
        }
        self.pack = next;
        self.motion.begin(crate::hold::Gesture::Collect, Berry);
        self.swing = 0.;
        self.lift = 0.;
        self.tip(if self.prefs.hints {
            "Harvested 3 berries  ·  Shift + right-click soil to plant."
        } else {
            "+ 3  Roseberries"
        });
        self.cues.push(Cue::Collect);
    }
    /// Four garden pulses per second. Water, rainfall and pollinators are
    /// local; loaded crops grow on bare soil too. No offline-time shortcuts.
    pub fn garden_step(&mut self, dt: f32) {
        if self.garden.is_empty() {
            return;
        }
        self.growth_clock += dt;
        if self.growth_clock < 0.25 {
            return;
        }
        self.growth_clock -= 0.25;
        let realm = self.world.realm as i32;
        let world = &mut self.world;
        let storm = self.storm;
        let fauna = &self.fauna;
        let mut bloom = None;
        let feet = self.player.p;
        self.garden.retain(|site, n| {
            if site[0] != realm {
                return true;
            }
            let p = position(site);
            if !world.chunks.contains_key(&key_at(p)) {
                return true;
            }
            let current = world.get(p);
            if !matches!(current, Seedling | BerryBloom) {
                return false;
            }
            if !world.get(p - IVec3::Y).solid() {
                world.edit(p, Air);
                return false;
            }
            let center = p.as_vec3() + Vec3::splat(0.5);
            *n += Roots::gather(world, fauna, p, storm).rate();
            if *n >= FRUIT {
                world.edit(p, Bush);
                return false;
            }
            if *n >= FLOWER {
                if current != BerryBloom {
                    world.edit(p, BerryBloom);
                }
                if center.distance_squared(feet) < 26. * 26. {
                    bloom = Some(center);
                }
            }
            true
        });
        if let Some(flower) = bloom
            && let Some(a) = self
                .fauna
                .iter_mut()
                .filter(|a| a.style == 2)
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(flower)
                        .total_cmp(&b.pos.distance_squared(flower))
                })
        {
            a.goal = flower;
            a.mood = 0.75;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pack::CAPACITY,
        sim::{Action, Game, Pane},
        terrain::{Realm, SEED},
        world::Hit,
    };
    use winit::keyboard::KeyCode::*;
    fn station() -> (Game, IVec3) {
        let mut g = Game::new(SEED, false);
        let p = ivec3(1, 16, 4);
        assert!(g.world.edit(p, Hearth));
        g.pack.add(Stack::new(Vein, 1));
        g.action(Action::Craft(15), false);
        (g, p)
    }
    #[test]
    fn one_active_batch_never_marks_every_visible_pattern_as_firing() {
        let (mut g, site) = station();
        for (i, r) in RECIPES.iter().enumerate().filter(|(_, r)| r.near == Hearth) {
            assert_eq!(
                g.pattern_label(i),
                (false, if r.product == Bar { "FIRING" } else { "BUSY" })
            );
        }
        let key = g.site(site);
        g.fires.get_mut(&key).unwrap().recipe = None; // old writer used only product.
        assert_eq!(g.pattern_label(15), (false, "FIRING"));
        g.world.edit(ivec3(1, 16, 5), Hearth);
        g.pack.add(Stack::new(Vein, 1));
        g.pack.add(Stack::new(Ochre, 3));
        g.pack.add(Stack::new(Loam, 1));
        assert_eq!(g.pattern_label(15), (true, "FIRE +"));
        assert_eq!(g.pattern_label(14), (true, "FIRE"));
        g.action(Action::Craft(14), false);
        assert_eq!(g.pattern_label(14), (false, "FIRING"));
        assert_eq!(g.pattern_label(15), (false, "FIRING"));
        assert_eq!(g.pattern_label(17), (false, "BUSY"));
        g.fires.get_mut(&key).unwrap().left = 0.;
        assert_eq!(g.pattern_label(15), (false, "COLLECT"));
        let mut wrong = g.fires[&key];
        wrong.recipe = Some(17);
        assert!(!wrong.valid());
    }
    #[test]
    fn distant_complete_batch_is_not_delivered_by_wrapping_distance() {
        let (mut g, p) = station();
        let key = g.site(p);
        g.player.p += Vec3::X * 65536.;
        assert!(g.local_firing().is_none());
        g.fire_step(8.);
        assert_eq!(g.pack.count(Bar), 0);
        assert_eq!(g.fires[&key].stock.n, 3);
        g.player.p -= Vec3::X * 65536.;
        g.fire_step(0.);
        assert_eq!(g.pack.count(Bar), 3);
        assert!(g.fires.is_empty());
    }
    #[test]
    fn kiln_charges_once_stops_in_menus_and_never_throws_away_a_batch() {
        let (mut g, p) = station();
        let key = g.site(p);
        assert_eq!(g.pack.count(Vein), 0);
        assert_eq!(g.pack.count(Bar), 0);
        let fire = g.fires[&key];
        assert_eq!(fire.stock, Stack::new(Bar, 3));
        assert!(fire.valid());
        g.open(Pane::Pack);
        for _ in 0..120 {
            g.tick(0.1);
        }
        assert_eq!(g.fires[&key], fire);
        g.pack.add(Stack::new(Vein, 1));
        g.action(Action::Craft(15), false);
        assert_eq!(g.pack.count(Vein), 1);
        g.open(Pane::Play);
        g.pack.slots = vec![Stack::new(Boards, 64); CAPACITY];
        g.fire_step(8.);
        assert_eq!(g.fires[&key].stock.n, 3);
        g.pack.slots[2] = Stack::new(Bar, 63);
        g.fire_step(0.1);
        assert_eq!(g.fires[&key].stock.n, 2);
        assert_eq!(g.pack.count(Bar), 64);
        g.pack.slots[3] = Stack::default();
        g.fire_step(0.1);
        assert!(g.fires.is_empty());
        assert_eq!(g.pack.count(Bar), 66);
        g.fire_step(8.);
        assert_eq!(g.pack.count(Bar), 66);
    }
    #[test]
    fn no_remote_collection_and_no_unpaid_products() {
        let (mut g, p) = station();
        let key = g.site(p);
        g.world.cross(Realm::Hollow, glam::IVec2::ZERO);
        g.fire_step(9.);
        assert!(g.fires.contains_key(&key));
        assert_eq!(g.pack.count(Bar), 0);
        g.world.cross(Realm::Sound, glam::IVec2::ZERO);
        g.fire_step(0.1);
        assert_eq!(g.pack.count(Bar), 3);
        g.action(Action::Craft(15), false);
        assert!(g.fires.is_empty());
    }
    #[test]
    fn sow_bloom_harvest_and_regrow() {
        let mut g = Game::new(SEED, false);
        let soil_at = ivec3(0, 15, 4);
        g.world.edit(soil_at, Loam);
        g.world.edit(soil_at + IVec3::Y, Air);
        g.pack.add(Stack::new(Berry, 1));
        g.press(ShiftLeft, true);
        g.focus = Some(Hit {
            p: soil_at,
            k: Loam,
            normal: IVec3::Y,
            dist: 1.9,
        });
        g.sow();
        g.press(ShiftLeft, false);
        assert_eq!(g.pack.count(Berry), 0);
        let plant = soil_at + IVec3::Y;
        assert_eq!(g.world.get(plant), Seedling);
        g.fauna.clear();
        for _ in 0..FLOWER {
            g.garden_step(0.25);
        }
        assert_eq!(g.world.get(plant), BerryBloom);
        for _ in 0..FRUIT {
            g.garden_step(0.25);
        }
        assert_eq!(g.world.get(plant), Bush);
        g.reap(plant);
        g.reap(plant);
        assert_eq!(g.pack.count(Berry), 3);
        assert_eq!(g.world.get(plant), Seedling);
    }
}
