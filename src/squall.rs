//! Rain Garden. The sky, the ear and the roots ask one question:
//! which tile would catch a falling drop? One i16 per column. Changes,
//! arrivals, restored edits and shutters all use the same height cache.
use crate::{
    catalogue::Kind::{self, *},
    sim::Game,
    terrain::{BASE, Chunk, Realm, key, smooth},
    world::World,
};
use glam::IVec3;

#[path = "fall.rs"]
mod fall;
pub use fall::shower;
pub const SOAK: f32 = 0.45;

impl World {
    /// None means unknown, not open sky. At a streaming boundary never
    /// claim exposed ground or create rain against an unloaded bank.
    #[inline]
    pub fn rain_stop(&self, x: i32, z: i32) -> Option<(i32, Kind)> {
        let c = self.chunks.get(&key(x, z))?;
        let y = i32::from(c.eaves[Chunk::id(x, z)]);
        Some((y, if y < BASE { Air } else { c.at(x, y, z) }))
    }
    #[inline]
    pub fn receives_rain(&self, p: IVec3) -> bool {
        self.realm == Realm::Sound && self.rain_stop(p.x, p.z).is_some_and(|(y, _)| y < p.y)
    }
}
impl Game {
    /// Climate advances only with time played. No growing through menus or
    /// the watch preview. Resuming a voyage reinstates even a half-spent squall.
    pub fn refresh_weather(&mut self) {
        self.storm = if self.prefs.weather && self.world.realm == Realm::Sound {
            strength(self.played)
        } else {
            0.
        };
    }
}
const SWELL: f32 = 137.;
const START: f32 = 0.85;
const SPAN: f32 = 0.15;
fn strength(seconds: f32) -> f32 {
    smooth(((seconds / SWELL).sin() - START) / SPAN)
}
/// Predicted time to the next root-watering threshold, not the first
/// falling drop. Based on the same play clock, never wall-clock time.
pub fn next_change(seconds: f32) -> u32 {
    use std::f32::consts::{PI, TAU};
    // Inverse smoothstep, then inverse sinusoid on the rising limb.
    let x = 0.5 - ((1. - 2. * SOAK).asin() / 3.).sin();
    let rise = (START + SPAN * x).asin();
    let fall = PI - rise;
    let now = (seconds / SWELL).rem_euclid(TAU);
    let next = if now < rise {
        rise
    } else if now < fall {
        fall
    } else {
        TAU + rise
    };
    ((next - now) * SWELL).ceil().max(1.) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        sim::Action,
        terrain::{SEED, TOP, key_at},
    };
    use glam::{IVec2, ivec3};
    #[test]
    fn forecast_matches_each_threshold_in_both_directions() {
        for n in 0..3400 {
            let at = n as f32 + 0.25;
            let before = strength(at) > SOAK;
            let next = next_change(at) as f32;
            assert_eq!(strength(at + next - 1.) > SOAK, before);
            assert_ne!(strength(at + next) > SOAK, before);
        }
    }
    #[test]
    fn canopy_catches_clear_panels_but_open_shutters_pass_rain() {
        let mut g = Game::new(SEED, false);
        g.world.fill(3);
        // Includes four horizontal chunk corners, negative coordinates
        // and the highest buildable layer, not merely the nearest roof.
        for x in [-17, -16, -1, 0, 15, 16] {
            for z in [-17, -16, -1, 0, 15, 16] {
                let p = ivec3(x, 68, z);
                let f = p + IVec3::Y * 3;
                let peak = p.with_y(TOP - 1);
                let sky = || Chunk::id(x, z);
                assert!(g.world.receives_rain(p));
                let original = g.world.chunks[&key_at(p)].roof[sky()];
                assert!(g.world.edit(f, Bellglass));
                assert_eq!(g.world.rain_stop(x, z), Some((f.y, Bellglass)));
                assert!(!g.world.receives_rain(p));
                assert!(g.world.receives_rain(f + IVec3::Y));
                assert_eq!(g.world.chunks[&key_at(p)].roof[sky()], original);
                assert!(g.world.edit(peak, Boards));
                assert_eq!(g.world.rain_stop(x, z), Some((TOP - 1, Boards)));
                assert_eq!(g.world.chunks[&key_at(p)].roof[sky()], (TOP - 1) as i16);
                assert!(g.world.edit(peak, Air));
                assert_eq!(g.world.rain_stop(x, z), Some((f.y, Bellglass)));
                for k in [Sail, SeaGlass, MilkGlass, Leaves, Iris, Tide] {
                    assert!(g.world.edit(f, k));
                    assert_eq!(g.world.rain_stop(x, z), Some((f.y, k)));
                    assert!(!g.world.receives_rain(p));
                }
                for k in [IrisOpen, Fern, Seedling, BerryBloom, Bush, Air] {
                    assert!(g.world.edit(f, k));
                    assert!(g.world.receives_rain(p));
                }
            }
        }
        let unknown = ivec3(200000, 68, 200000);
        assert!(g.world.rain_stop(unknown.x, unknown.z).is_none());
        assert!(!g.world.receives_rain(unknown));
    }
    #[test]
    fn rain_and_tide_are_alternatives_and_a_removable_roof_changes_the_next_pulse() {
        let mut g = Game::new(SEED, false);
        g.fauna.clear();
        g.played = 215.;
        g.refresh_weather();
        assert!(g.storm > 0.99);
        let at = ivec3(0, 68, 3);
        let cell = |i: i32| at + IVec3::X * i * 3;
        let roof = |i: i32| cell(i) + IVec3::Y * 2;
        for i in 0..5 {
            let p = cell(i);
            assert!(g.world.edit(p - IVec3::Y, Loam));
            assert!(g.world.edit(p, Seedling));
            g.garden.insert(g.site(p), 0);
        }
        for (i, k) in [(1, Bellglass), (2, Boards), (3, Bellglass)] {
            assert!(g.world.edit(roof(i), k));
        }
        for i in [3, 4] {
            assert!(g.world.edit(cell(i) - IVec3::Y + IVec3::Z, Tide));
        }
        let tally = |g: &Game| [0, 1, 2, 3, 4].map(|i| g.garden[&g.site(cell(i))]);
        for _ in 0..32 {
            g.garden_step(0.25);
        }
        assert_eq!(tally(&g), [64, 32, 32, 64, 64]);
        assert_eq!(
            [0, 1, 2, 3, 4].map(|i| g.world.get(cell(i))),
            [BerryBloom, Seedling, Seedling, BerryBloom, BerryBloom]
        );
        assert!(g.world.edit(roof(1), Air));
        assert!(g.world.edit(roof(0), Bellglass));
        g.garden_step(0.25);
        assert_eq!(tally(&g), [65, 34, 33, 66, 66]);
        g.action(Action::Weather, false);
        assert_eq!(g.storm, 0.);
        g.garden_step(0.25);
        assert_eq!(tally(&g), [66, 35, 34, 68, 68]);
        g.action(Action::Weather, false);
        assert!(g.storm > 0.99);
        g.world.cross(Realm::Hollow, IVec2::ZERO);
        g.refresh_weather();
        assert_eq!(g.storm, 0.);
        assert!(!g.world.receives_rain(cell(1)));
        for _ in 0..12 {
            g.garden_step(0.25);
        }
        g.world.cross(Realm::Sound, IVec2::ZERO);
        g.refresh_weather();
        assert!(g.storm > 0.99);
        assert_eq!(g.world.rain_stop(at.x, at.z), Some((roof(0).y, Bellglass)));
        g.garden_step(0.25);
        assert_eq!(tally(&g), [67, 37, 35, 70, 70]);
    }
}
