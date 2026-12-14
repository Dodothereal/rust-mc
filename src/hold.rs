//! Ephemeral first-person animation state. Never owns an inventory item and
//! never enters a save. An interrupted flourish cannot run a gameplay action.
use crate::catalogue::Kind::{self, *};
use glam::{Vec2, vec2};

// One quarter second from first movement to full recovery at rest.
pub(crate) const EQUIP_RATE: f32 = 4.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gesture {
    Present,
    Eat,
    Reach,
    Pour,
    Collect,
}
impl Gesture {
    fn duration(self) -> f32 {
        match self {
            Self::Eat => 0.54,
            Self::Present => 0.18,
            Self::Reach => 0.22,
            Self::Pour => 0.37,
            Self::Collect => 0.39,
        }
    }
}

#[derive(Default)]
pub struct Motion {
    pub drift: Vec2,
    impulse: Vec2,
    retired: Option<(Kind, f32)>,
    pub cue: Option<(Gesture, Kind, f32)>,
    strike: Option<Kind>,
}
impl Motion {
    /// Actual item selection changes at key-down. Only the image of the
    /// previous slot dips below the frame, never its ability to operate.
    pub fn exchange(&mut self, from: Kind) -> f32 {
        // If another detent arrives mid-travel, keep the visible model
        // and its actual dip. Reverse a rising hand, but don't jerk a
        // descending one back to its starting point. The transition at
        // 0.5 occurs wholly below the picture.
        let u = self
            .retired
            .map(|(_, v)| v.min(1. - v).min(0.49999997))
            .unwrap_or(0.);
        self.retired = Some((self.model(from), u));
        self.cue = None;
        self.strike = None;
        1. - u
    }
    /// One at either endpoint, zero exactly as the pocket changes model.
    /// This clock belongs to item exchanges only, not reel or action poses.
    pub fn swap_distance(&self) -> Option<f32> {
        self.retired.map(|(_, u)| (2. * u - 1.).abs())
    }
    /// A hand-held flame casts into the visible field only. Follow the
    /// model on this wrist, including the swap's hidden trough. A powered
    /// device has to be placed; a loose hearth cannot burn in the pack.
    pub fn radiance(&self, choice: Kind) -> glam::Vec3 {
        let k = self.model(choice);
        let tint = match k {
            Lamp | PearlShade | Amber => glam::vec3(1., 0.584, 0.221),
            BlueShade | SeaGlass | Glint => glam::vec3(0.282, 0.840, 1.),
            MilkGlass | Pearl => glam::vec3(0.824, 0.923, 1.),
            Glowcap => glam::vec3(0.382, 1., 0.664),
            _ => return glam::Vec3::ZERO,
        };
        let x = (self.swap_distance().unwrap_or(1.) * 1.52).min(1.);
        tint * ((f32::from(k.glow()) / 15.).powi(2) * x * x * (3. - 2. * x))
    }
    pub fn begin(&mut self, cue: Gesture, k: Kind) {
        self.retired = None;
        self.strike = None;
        self.cue = Some((cue, k, 0.));
    }
    pub fn strike(&mut self, k: Kind) {
        self.retired = None;
        self.cue = None;
        self.strike = Some(match k {
            Pick | Ax | Spade => k,
            _ => Air,
        });
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// A harvest credits the pack, not necessarily the selected pocket.
    /// Let a free hand gather it without unequipping the working item or its light.
    pub(crate) fn gathering(&self, active: Kind) -> Option<f32> {
        match self.cue {
            Some((Gesture::Collect, Berry, t)) if !matches!(active, Air | Berry) => Some(t),
            _ => None,
        }
    }
    pub fn model(&self, active: Kind) -> Kind {
        if let Some(k) = self.strike {
            return k;
        }
        if let Some((g, k, u)) = self.cue {
            return match g {
                Gesture::Reach => Air,
                Gesture::Present | Gesture::Pour if u >= 0.43 && active != k => Air,
                Gesture::Collect if self.gathering(active).is_some() => active,
                Gesture::Collect if u <= 0.4 => Air,
                Gesture::Eat if u >= 0.74 && active != k => Air,
                _ => k,
            };
        }
        if let Some((old, u)) = self.retired
            && u < 0.5
        {
            return old;
        }
        active
    }
    /// The encoded yaw & pitch never depend on animation. This bounded
    /// spring supplies a small counter-turn for the shoulder and wrist only.
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        self.impulse = (self.impulse + vec2(-yaw, pitch) * 1.45).clamp_length_max(0.69);
    }
    pub fn step(&mut self, dt: f32, mining: bool, swing: f32) {
        self.impulse += (-self.drift * 210. - self.impulse * 22.) * dt;
        self.drift = (self.drift + self.impulse * dt).clamp_length_max(0.025);
        if self.strike.is_some() && !mining && swing <= 0.01 {
            self.strike = None;
        }
        if let Some((old, u)) = self.retired {
            let next = u + dt * EQUIP_RATE;
            self.retired = (next < 1.).then_some((old, next));
        }
        if let Some((kind, k, u)) = self.cue {
            let next = u + dt / kind.duration();
            self.cue = (next < 1.).then_some((kind, k, next));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flame_tracks_the_visible_model_and_follows_the_pocket() {
        let mut m = Motion::default();
        for k in [Hearth, LensOn, Beacon, Air, Pick, Boards] {
            assert_eq!(m.radiance(k), glam::Vec3::ZERO);
        }
        let warm = m.radiance(Lamp);
        let cool = m.radiance(BlueShade);
        assert!(warm.x > warm.z && cool.z > cool.x);
        m.exchange(Lamp);
        assert_eq!(m.radiance(BlueShade), warm);
        m.step(0.125, false, 0.);
        assert_eq!(m.radiance(BlueShade), glam::Vec3::ZERO);
        m.step(0.125, false, 0.);
        assert_eq!(m.radiance(BlueShade), cool);
        m.strike(BlueShade);
        assert_eq!(m.radiance(BlueShade), glam::Vec3::ZERO);
    }
    #[test]
    fn real_slot_is_never_delayed_by_a_change_or_rapid_second_use() {
        let mut m = Motion::default();
        m.exchange(Pick);
        assert_eq!(m.model(Berry), Pick);
        m.step(0.19, false, 0.);
        assert_eq!(m.model(Berry), Berry);
        m.exchange(Berry);
        m.begin(Gesture::Present, Boards);
        assert_eq!(m.model(Air), Boards);
        m.step(0.1, false, 0.);
        assert_eq!(m.model(Air), Air);
        m.strike(Ax);
        assert_eq!(m.model(Air), Ax);
        m.step(0.3, false, 0.);
        assert_eq!(m.model(Air), Air);
        m.strike(Berry);
        assert_eq!(m.model(Berry), Air);
    }
    #[test]
    fn rapid_wheel_reverses_the_current_reach_instead_of_restarting_it() {
        let mut m = Motion::default();
        let mut visible = Pick;
        assert_eq!(m.exchange(visible), 1.);
        let mut chosen = Berry;
        for (ticks, following) in [
            (7, Cedar),
            (4, Boards),
            (8, Lamp),
            (4, Pick),
            (9, Bar),
            (8, Spade),
            (2, Air),
        ] {
            for _ in 0..ticks {
                m.step(1. / 120., false, 0.)
            }
            visible = m.model(chosen);
            let u = m.retired.map(|r| r.1).unwrap_or(1.);
            let remaining = m.exchange(chosen);
            assert_eq!(m.model(following), visible);
            assert!((remaining - (1. - u.min(1. - u))).abs() < 1e-6);
            chosen = following;
        }
        for _ in 0..31 {
            m.step(1. / 120., false, 0.)
        }
        assert!(m.retired.is_none());
        assert_eq!(m.model(chosen), Air);
    }
    #[test]
    fn turn_response_stays_bounded_and_decays_without_mouse_input() {
        let mut m = Motion::default();
        for _ in 0..960 {
            m.turn(2., -3.);
            m.step(1. / 120., false, 0.);
            assert!(m.drift.length() <= 0.02501);
            assert!(m.drift.x < 0.);
        }
        for _ in 0..120 {
            m.step(1. / 120., false, 0.)
        }
        assert!(m.drift.length() < 0.00001);
    }
}
