//! Stride in physical metres, not idle-clock radians. Deriving it from a
//! crossing keeps the gait reversible through shelf reopens. Clients can
//! sample at any rate: a planted toe remains anchored through intervening
//! updates. A traveller stepping over a lip folds its feet during the rise.
use super::{Joint, Quat, Vec3, vec3};
use crate::{catalogue::Kind::Air, terrain::smooth};
use std::f32::consts::{PI, TAU};

#[derive(Default, Clone, Copy)]
pub(super) struct Gait {
    axis: Vec3,
    travel: f32,
    lift: f32,
    pub(super) turn: f32,
}
impl Gait {
    pub(super) fn on_edge((step, delta): (Vec3, Vec3), yaw: f32, sideways: bool) -> Self {
        if delta.length_squared() < 0.5 {
            return Self::default();
        }
        let along = delta.with_y(0.);
        let aim = if sideways {
            Vec3::Y.cross(along)
        } else {
            along
        };
        let turn = (aim.x.atan2(-aim.z) - yaw + PI).rem_euclid(TAU) - PI;
        let u = step.dot(along).clamp(0., 1.);
        let h = step.y.abs().min(1.);
        Self {
            axis: Quat::from_rotation_y(yaw) * along,
            travel: u,
            lift: (4. * h * (1. - h)).max(0.),
            turn: turn.clamp(-1.3, 1.3),
        }
    }
    pub(super) fn free(to: Vec3, yaw: f32) -> Self {
        let d = to.with_y(0.);
        if d.length_squared() < 0.08 {
            return Self::default();
        }
        let heading = d.normalize();
        Self::on_edge((heading * (1. - d.length().fract()), heading), yaw, false)
    }
    /// Anchor groups differ by half of one full pair of steps. A half-swing
    /// at departure and arrival brings *both* feet to rest without sliding
    /// the trailing one back into position. Positive values are airborne.
    pub(super) fn toe(self, second: bool, pairs: usize, height: f32) -> Vec3 {
        let phase = if second { 0.5 } else { 0. };
        let p = pairs as f32;
        let at = self.travel * p;
        let a = (at - phase).floor() + phase;
        let b = a + 1.;
        let left = (a + 0.25).max(0.);
        let right = (b - 0.25).min(p);
        let u = ((at - left) / (right - left)).clamp(0., 1.);
        let stride = a.max(0.) + (b.min(p) - a.max(0.)) * smooth(u);
        let lift = (4. * u * (1. - u)).powi(2);
        self.axis * ((stride - at) / p) + Vec3::Y * height * lift.max(self.lift)
    }
    pub(super) fn sway(self, pairs: usize) -> f32 {
        (self.travel * pairs as f32 * TAU).sin()
    }
    pub(super) fn rock(self, pairs: usize) -> f32 {
        let a = self.sway(pairs);
        (a * a).max(self.lift)
    }
}

impl Joint<'_> {
    /// Joint-to-joint shafts keep the far end of each limb attached during
    /// flexion. The small overlap is intentional at the knee, never the sole.
    pub(super) fn shaft(&mut self, from: Vec3, to: Vec3, w: f32, z: f32, c: u32) {
        let dir = to - from;
        let len = dir.length();
        if len <= 0.0001 {
            return;
        }
        let q = Quat::from_rotation_arc(Vec3::NEG_Y, dir / len);
        self.paint((from + to) * 0.5, vec3(w, len + 0.009, z), q, c, Air)
    }
}

/// A bend perpendicular to the line from hip to ankle, with shortening on
/// extension. The two sides of the animal can therefore fold differently.
pub(super) fn bend(hip: Vec3, ankle: Vec3, axis: Vec3, reach: f32) -> Vec3 {
    let line = ankle - hip;
    let dir = line.normalize_or_zero();
    let outward = (axis - dir * dir.dot(axis)).normalize_or_zero();
    let depth = (reach * reach - line.length_squared()).max(0.).sqrt() * 0.5;
    hip.lerp(ankle, 0.48) + outward * depth.min(reach * 0.31)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planted_toes_do_not_slide_and_trailing_limb_settles() {
        for pairs in 2..=4 {
            for axis in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                for side in [true, false] {
                    let direction = if side { Vec3::Y.cross(axis) } else { axis };
                    let yaw = direction.x.atan2(-direction.z);
                    let mut prior: [Option<Vec3>; 2] = [None, None];
                    let mut lifts = 0;
                    let mut planted = 0;
                    for i in 0..=600 {
                        let shift = axis * smooth(i as f32 / 600.);
                        let p = Gait::on_edge((shift, axis), yaw, side);
                        for (foot, prev) in prior.iter_mut().enumerate() {
                            let leg = p.toe(foot == 1, pairs, 0.083);
                            assert!(leg.is_finite() && leg.y >= 0. && leg.y <= 0.08301);
                            let at = shift + Quat::from_rotation_y(-yaw) * leg;
                            if i == 0 || i == 600 {
                                assert!(at.distance(shift) < 0.00001)
                            }
                            if leg.y == 0. {
                                if let Some(q) = prev {
                                    assert!(
                                        at.distance(*q) < 0.00001,
                                        "{pairs}: {i} drift {q:?} → {at:?}"
                                    );
                                }
                                *prev = Some(at);
                                planted += 1;
                            } else {
                                lifts += usize::from(prev.take().is_some());
                            }
                        }
                        assert!(prior.iter().any(Option::is_some));
                    }
                    assert_eq!(lifts, pairs * 2 + 1);
                    assert!(planted >= 600);
                }
            }
        }
    }
    #[test]
    fn folded_on_vertical_travel_but_not_while_at_rest() {
        for up in [-1., 1.] {
            let gait = Gait::on_edge((vec3(0., 0.5 * up, 0.), vec3(0., up, -1.)), 0., false);
            for second in [false, true] {
                assert_eq!(gait.toe(second, 2, 0.079), Vec3::Y * 0.079);
                assert_eq!(Gait::default().toe(second, 2, 0.079), Vec3::ZERO);
            }
        }
    }
}
