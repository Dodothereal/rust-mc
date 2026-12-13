//! Air, a soft broad knock under wood, a higher pitched patter on glass.
//! Independent random lane and envelopes: a roof cannot steal a chime
//! voice, change the next footstep or advance the bird-call clock.
use super::{Game, Pluck, RATE, Realm, TAU};
use crate::catalogue::Kind::*;
use glam::{IVec3, Vec3};
#[derive(Clone, Copy, Default)]
pub(super) struct Exposure {
    pub open: f32,
    pub wood: f32,
    pub glass: f32,
}
impl Exposure {
    pub fn gather(g: &Game) -> Self {
        let mut r = Self::default();
        if g.storm <= 0. || g.world.realm != Realm::Sound {
            return r;
        }
        let at = g.view().cell(Vec3::ZERO);
        // Keep the nearest eave dominant. A little sound from four side
        // columns lets you hear a doorway without an instantaneous switch.
        for delta in [IVec3::ZERO, IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z] {
            let p = at + delta;
            let w = g.storm * if delta == IVec3::ZERO { 0.72 } else { 0.07 };
            let Some((roof, tile)) = g.world.rain_stop(p.x, p.z) else {
                continue;
            };
            if roof < p.y {
                r.open += w;
            } else {
                let near = w * (1. - ((roof - p.y - 3).max(0) as f32) * 0.22).max(0.);
                match tile {
                    Bellglass => r.glass += near,
                    Boards | Cedar | Birch | Ivory | Stalk => r.wood += near,
                    _ => {}
                }
            }
        }
        r
    }
    fn fade(&mut self, to: Self) {
        // 45 ms time constant, sample-rate stable and quiet at a hard
        // shelter boundary even if the display misses a frame.
        let rate = 1. / (RATE * 0.045);
        self.open += (to.open - self.open) * rate;
        self.wood += (to.wood - self.wood) * rate;
        self.glass += (to.glass - self.glass) * rate;
    }
}
pub(super) struct Patter {
    pub air: Exposure,
    seed: u32,
    next: u32,
    drops: [Pluck; 4],
}
impl Default for Patter {
    fn default() -> Self {
        Self {
            air: Exposure::default(),
            seed: 0x12d4_8775,
            next: 270,
            drops: [Pluck::default(); 4],
        }
    }
}
impl Patter {
    fn uniform(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16_777_216.
    }
    fn tap(&mut self) {
        let glass = self.uniform() * (self.air.glass + self.air.wood) < self.air.glass;
        let hz = if glass {
            1330. + 2010. * self.uniform()
        } else {
            178. + 355. * self.uniform()
        };
        let length = if glass {
            0.073 + 0.065 * self.uniform()
        } else {
            0.058 + 0.04 * self.uniform()
        };
        let note = Pluck {
            step: TAU * hz / RATE,
            level: (0.013 + 0.03 * self.uniform()) * (self.air.wood + self.air.glass),
            noise: if glass { 0.11 } else { 0.49 },
            pan: (self.uniform() - 0.5) * 1.48,
            bend: if glass { 0.999_986 } else { 0.999_82 },
            fall: (-6.1 / (length * RATE)).exp(),
            ..Default::default()
        };
        let voice = self
            .drops
            .iter_mut()
            .min_by(|a, b| a.level.total_cmp(&b.level))
            .unwrap();
        *voice = note;
    }
    #[inline]
    pub fn sample(&mut self, to: Exposure, fuzz: f32) -> [f32; 2] {
        self.air.fade(to);
        let roof = self.air.wood + self.air.glass;
        if self.next == 0 {
            self.next = ((0.015 + 0.096 * self.uniform()) * RATE * (1.63 - roof * 0.73)) as u32;
            if roof > 0.025 {
                self.tap();
            }
        }
        self.next -= 1;
        let mut s = [0., 0.];
        for note in self.drops.iter_mut().filter(|v| v.level > 0.0001) {
            let t = note.sample(fuzz);
            s[0] += t[0];
            s[1] += t[1];
        }
        s
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Ambience, Mixer};
    use crate::{sim::Pane, terrain::SEED};
    use glam::{ivec3, vec3};
    #[test]
    fn actual_mix_admits_wind_damps_inside_and_taps_by_material() {
        let mut g = Game::new(SEED, false);
        g.during_title = false;
        g.pane = Pane::Play;
        g.player.p = vec3(0.5, 50., 0.5);
        g.played = 215.;
        g.prefs.weather = true;
        g.refresh_weather();
        g.prefs.volume = 100;
        let mut v = vec![];
        for (tile, y) in [
            (Air, 54),
            (Masonry, 54),
            (Boards, 54),
            (Bellglass, 54),
            (Bellglass, 78),
        ] {
            for x in -1..=1 {
                for z in -1..=1 {
                    if y > 54 {
                        assert!(g.world.edit(ivec3(x, 54, z), Air));
                    }
                    if tile != Air {
                        assert!(g.world.edit(ivec3(x, y, z), tile));
                    }
                }
            }
            let a = Ambience::gather(&g);
            let mut mixer = Mixer {
                amb: a,
                ..Default::default()
            };
            let mut pcm = vec![0.; 96_000];
            mixer.render(&mut pcm);
            assert!(pcm.iter().all(|v| v.abs() < 0.3));
            let rms = (pcm.iter().skip(24000).map(|p| p * p).sum::<f32>() / 72000.).sqrt();
            v.push((rms, pcm, mixer.seed));
        }
        assert!(v[0].0 > v[1].0 * 1.6, "{} / {}", v[0].0, v[1].0);
        assert!(v[2].0 > v[1].0 && v[3].0 > v[1].0);
        assert_ne!(v[3].1, v[2].1);
        assert_eq!(v[1].1, v[4].1);
        assert!(
            v.iter().all(|p| p.2 == v[0].2),
            "weather must not steal cue randomness"
        );
    }
    #[test]
    fn doors_crossfade_without_sticking() {
        let mut rain = Patter::default();
        let outside = Exposure {
            open: 1.,
            ..Default::default()
        };
        let inside = Exposure::default();
        for _ in 0..24_000 {
            rain.sample(outside, 1.);
        }
        assert!(rain.air.open > 0.995);
        rain.sample(inside, 1.);
        assert!(rain.air.open > 0.99);
        for _ in 0..24_000 {
            rain.sample(inside, 1.);
        }
        assert!(rain.air.open < 0.0005);
    }
}
