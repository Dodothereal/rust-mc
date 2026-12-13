//! Little folded rosebriars rather than intersecting flat signs. Six curled
//! leaflets, three flower heads and exactly three fruit on a mature plant.
//! One design per soil cell stays put as it grows. Baked once per stage,
//! self-shading and wind taken from the same material pass as the grove.
use super::*;
use glam::vec3;
use std::f32::consts::TAU;

struct Twig<'a> {
    g: &'a mut Geometry,
    base: Vec3,
    scale: Vec3,
    sky: f32,
    glow: u8,
}
impl Twig<'_> {
    /// Coordinates: Y is a fraction of plant height, XZ a fraction of radius.
    /// Keep a common wind weight at shared tips so the folds cannot split.
    fn face(&mut self, corners: [Vec3; 4], dye: [u32; 4], both: bool) {
        let n = (corners[1] - corners[0])
            .cross(corners[3] - corners[0])
            .normalize_or_zero();
        let outward = (Vec3::Y * 0.65 + n * 0.53).normalize();
        let vertices: [Vertex; 4] = std::array::from_fn(|i| {
            let p = corners[i];
            let flex = (p.y * 47.) as u8;
            Vertex::new(
                self.base + self.scale * p,
                outward,
                [0, 255 - flex],
                tile(Air, false),
                GRASS,
                rgb(dye[i]),
                self.sky,
                self.glow,
            )
        });
        self.g.emit(vertices, false);
        if both {
            self.g
                .emit([vertices[3], vertices[2], vertices[1], vertices[0]], false);
        }
    }
    fn stalk(&mut self, root: Vec3, to: Vec3, width: f32) {
        for side in [Vec3::X, Vec3::Z] {
            let d = side * width;
            self.face(
                [root - d, root + d, to + d * 0.54, to - d * 0.54],
                [0x445125, 0x54652f, 0x97a33b, 0x7d9137],
                true,
            );
        }
    }
    fn leaf(&mut self, root: Vec3, dir: Vec3, span: f32, rose: bool) {
        let normal = dir.cross(Vec3::Y);
        let vein = root + dir * span * 0.45 + Vec3::Y * 0.143;
        let tip = root + dir * span + Vec3::Y * 0.095;
        let flank = vein + dir * span * 0.062 - Vec3::Y * 0.045;
        for sign in [-1., 1.] {
            let edge = flank + normal * (span * 0.29 * sign);
            let tint = if rose {
                [0x33603b, 0xaac963, 0x7fb14a, 0x307343]
            } else {
                [0x17472f, 0x74b956, 0x429855, 0x207655]
            };
            self.face([root, vein, tip, edge], tint, true);
        }
    }
    fn flower(&mut self, tip: Vec3, dir: Vec3) {
        let side = dir.cross(Vec3::Y);
        let up = Vec3::Y * 0.69 - dir * 0.73;
        let polar = |a: f32| side * a.cos() + up * a.sin();
        for j in 0..5 {
            let a = TAU * (j as f32 + 0.1) / 5.;
            let rim = dir * 0.058 + Vec3::Y * 0.044;
            self.face(
                [
                    tip,
                    tip + polar(a - 0.65) * 0.154 + rim,
                    tip + polar(a) * 0.192 + rim,
                    tip + polar(a + 0.65) * 0.154 + rim,
                ],
                [0xdb5474, 0xffb0b0, 0xfff1de, 0xffc7bd],
                true,
            );
        }
        let c = tip + dir * 0.045 + Vec3::Y * 0.047;
        self.face(
            [
                c - side * 0.063,
                c - up * 0.063,
                c + side * 0.063,
                c + up * 0.063,
            ],
            [0xea7826, 0xffc246, 0xffed83, 0xffe98a],
            true,
        );
    }
    fn fruit(&mut self, c: Vec3) {
        let polar = |j: i32| {
            let a = TAU * j as f32 / 5.;
            vec3(a.cos(), 0., a.sin())
        };
        let crown = c + Vec3::Y * 0.090;
        let base = c - Vec3::Y * 0.123;
        for j in 0..5 {
            let u = polar(j);
            let v = polar(j + 1);
            let edge = c + u * 0.193;
            let next = c + v * 0.193;
            let top = crown + u * 0.112;
            let after = crown + v * 0.112;
            let bottom = base + u * 0.046;
            let last = base + v * 0.046;
            let glint = if j == 1 || j == 4 { 0xffdfae } else { 0xff7357 };
            self.face(
                [edge, top, after, next],
                [0xd83757, glint, 0xff8961, 0xed3a51],
                false,
            );
            self.face(
                [edge, next, last, bottom],
                [0xe53849, 0xfe5751, 0x861b48, 0x92213d],
                false,
            );
            self.face(
                [bottom, last, base, base],
                [0x92213d, 0x861b48, 0x6a243b, 0x6a243b],
                false,
            );
            self.face(
                [top, crown, crown, after],
                [0xf86551, 0xffb15a, 0xe68c47, 0xfe8153],
                false,
            );
        }
        let stem = crown + Vec3::Y * 0.073;
        for j in [0, 2, 4] {
            let outward = polar(j);
            let side = outward.cross(Vec3::Y);
            self.face(
                [
                    crown - side * 0.06,
                    stem,
                    crown + side * 0.06,
                    c + outward * 0.142 + Vec3::Y * 0.079,
                ],
                [0x476c31, 0xb5ca5b, 0x648f37, 0x416934],
                true,
            );
        }
    }
}
pub(super) fn plant(g: &mut Geometry, p: IVec3, k: Kind, region: IVec3, sky: f32, glow: u8) {
    let (at, half) = local_box(p, k, region);
    let mut shrub = Twig {
        g,
        base: at - Vec3::Y * half.y,
        scale: half * vec3(1., 2., 1.),
        sky,
        glow,
    };
    let phase = unit(p.x, p.z, 0x172b) * TAU;
    let young = k == Seedling;
    let head = Vec3::Y * if young { 0.72 } else { 0.64 };
    shrub.stalk(Vec3::ZERO, head, 0.061);
    for i in 0..if young { 4 } else { 6 } {
        let a = phase + i as f32 * 2.39;
        let dir = vec3(a.cos(), 0., a.sin());
        let root = Vec3::Y * (0.14 + i as f32 * if young { 0.18 } else { 0.083 });
        shrub.leaf(root, dir, 0.92 - i as f32 * 0.047, i % 2 == 0);
    }
    if young {
        shrub.leaf(head, vec3(phase.cos(), 0., phase.sin()), 0.47, true);
        return;
    }
    for j in 0..3 {
        let a = phase + TAU * j as f32 / 3.;
        let dir = vec3(a.sin(), 0., a.cos());
        let base = Vec3::Y * (0.315 + j as f32 * 0.087);
        let bud = dir * (0.61 - 0.08 * j as f32) + Vec3::Y * (0.602 + 0.10 * j as f32);
        shrub.stalk(base, bud, 0.039);
        if k == Bush {
            shrub.fruit(bud);
        } else {
            shrub.flower(bud, dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_berry_stage_stays_inside_its_hit_box() {
        for x in -18..=19 {
            let p = IVec3::new(x, 18, x / 3);
            let region = IVec3::new(x / 16 * 16, 0, 0);
            for k in [Seedling, BerryBloom, Bush] {
                let mut g = Geometry::default();
                plant(&mut g, p, k, region, 0.66, 17);
                assert!((120..=730).contains(&g.indices.len()));
                let (at, r) = local_box(p, k, region);
                for v in g.vertices {
                    let delta = (Vec3::from_array(v.coordinates()) - at).abs();
                    assert!(
                        delta.cmple(r + Vec3::splat(1e-4)).all(),
                        "{k:?}: {delta:?} / {r:?}"
                    );
                    assert!(v.norm[1] > 0);
                }
            }
        }
    }
}
