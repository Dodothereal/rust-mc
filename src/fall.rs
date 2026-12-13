//! A short train of drops per loaded XZ column, anchored in world metres.
//! Its phase does not depend on camera yaw, chunk streaming or the weather
//! stops. An edit clips an existing streak; it does not restart a shower.
use crate::{
    catalogue::Kind::*,
    mesh::{Geometry, QUAD_UV, Vertex},
    render::View,
    terrain::{Realm, bits, hash, smooth},
    world::World,
};
use glam::{Vec3, vec3};
const STREAK: u8 = 0;
const CROWN: u8 = 1;
const RING: u8 = 2;

fn quad(g: &mut Geometry, center: Vec3, u: Vec3, v: Vec3, tile: u8, wet: f32, age: f32) {
    let corners = [
        center - u + v,
        center - u - v,
        center + u - v,
        center + u + v,
    ];
    let alpha = (wet.clamp(0., 1.) * 255.) as u8;
    if alpha == 0 {
        return;
    }
    g.emit(
        std::array::from_fn(|i| {
            Vertex::new(
                corners[i],
                Vec3::Y,
                QUAD_UV[(4 - i) % 4],
                tile,
                0,
                [255; 3],
                age,
                alpha,
            )
        }),
        false,
    );
}
#[inline]
fn fraction(x: u32) -> f32 {
    (x >> 8) as f32 * (1. / 16_777_216.)
}

pub fn shower(g: &mut Geometry, w: &World, v: &View) {
    g.clear();
    if v.storm < 0.008 || w.realm != Realm::Sound || v.water >= 0.98 {
        return;
    }
    let eye = v.local_eye();
    let center = v.cell(Vec3::ZERO);
    let extent = [9, 13, 17, 21][v.quality.min(3) as usize];
    let r = extent as f32;
    let lower = eye.y - r * 0.78;
    let top = eye.y + 10. + r * 0.43;
    let right = v.forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let origin = v.origin.as_ivec3();
    for z in center.z - extent..=center.z + extent {
        for x in center.x - extent..=center.x + extent {
            let local_x = (x - origin.x) as f32;
            let local_z = (z - origin.z) as f32;
            let dx = local_x + 0.5 - eye.x;
            let dz = local_z + 0.5 - eye.z;
            let d2 = dx * dx + dz * dz;
            if d2 >= r * r {
                continue;
            }
            let seed = bits(x, z, w.seed ^ 0x6759_62a3);
            if fraction(seed) > 0.26 + 0.74 * v.storm {
                continue;
            }
            let Some((cap, k)) = w.rain_stop(x, z) else {
                continue;
            };
            let floor = (cap + 1 - origin.y) as f32 - if k == Tide { 0.125 } else { 0. };
            if floor > top {
                continue;
            }
            let mix = smooth((r - d2.sqrt()) / (0.44 * r));
            let phase = fraction(hash(seed ^ 23)) as f64;
            let pace = 11. + fraction(hash(seed ^ 41)) as f64 * 7.;
            let stride = 5.1 + fraction(hash(seed ^ 17)) as f64 * 2.7;
            let offset = f64::from(v.time) * pace - phase * stride;
            let mut lane = ((f64::from(lower.max(floor)) + offset) / stride).floor() as i64;
            // A drop always belongs to a single column. Both endpoints and
            // all four corners stay on the same side of each eave.
            loop {
                let y = (lane as f64 * stride - offset) as f32;
                if y >= top {
                    break;
                }
                let h = hash(seed ^ (lane as u32).wrapping_mul(0x9e37_79b9));
                lane += 1;
                if y < lower || y < floor - 3.1 {
                    continue;
                }
                let sharp = fraction(hash(h ^ 18));
                let x0 = 0.185 + 0.63 * fraction(h);
                let z0 = 0.185 + 0.63 * fraction(hash(h));
                let point = vec3(local_x + x0, y, local_z + z0);
                let d = point - eye;
                if d.dot(v.forward) < -0.8 {
                    continue;
                }
                let dist = d.length();
                let strength = mix
                    * smooth((dist - 0.36) * 1.95)
                    * (1. - v.water)
                    * smooth((top - y) * 0.45)
                    * smooth((y - lower) * 0.38);
                if strength < 0.01 {
                    continue;
                }
                let length = 0.23 + 0.31 * sharp;
                let run = (y + length - y.max(floor)).max(0.);
                if run > 0. {
                    let raised = point.with_y(y.max(floor));
                    let shift = vec3(-0.09, 1., 0.033) * run;
                    let width = (0.009 + 0.0015 * dist).min(0.054);
                    quad(
                        g,
                        raised + shift * 0.5,
                        right * width,
                        shift * 0.5,
                        STREAK,
                        strength * (0.62 + 0.38 * sharp),
                        0.,
                    );
                }
                if y < floor && d2 < 121. && !k.canopy() {
                    let age = (floor - y) / (pace as f32 * 0.16);
                    if age >= 1. {
                        continue;
                    }
                    let at = point.with_y(floor + 0.008);
                    let a = strength * (1. - age) * smooth((11. - d2.sqrt()) * 0.35);
                    if k != Tide {
                        let high = 0.024 + (1. - (age * 2. - 1.).powi(2)) * 0.038;
                        quad(
                            g,
                            at + Vec3::Y * high,
                            right * (0.036 + age * 0.095),
                            Vec3::Y * high,
                            CROWN,
                            a,
                            age,
                        );
                    }
                    let radius = 0.023 + age * 0.15;
                    quad(g, at, Vec3::X * radius, Vec3::Z * radius, RING, a, age);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        meridian::origin,
        terrain::{SEED, TOP, key},
    };
    use glam::ivec3;
    #[test]
    fn actual_quads_cannot_pierce_an_eave_even_far_away() {
        for base in [0, -16, 1_572_864, -1_310_720] {
            let mut w = World::new(SEED, Realm::Sound, key(base, 0), 4, Default::default());
            for dx in -3..=3 {
                for z in -5..=2 {
                    assert!(w.edit(
                        ivec3(base + dx, 58, z),
                        if dx % 2 == 0 { Bellglass } else { Boards }
                    ));
                }
            }
            let eye = vec3(base as f32 + 0.5, 56.5, 1.5);
            let mut v = View {
                eye,
                origin: origin(eye),
                storm: 1.,
                quality: 3,
                ..View::default()
            };
            let mut m = Geometry::default();
            let (mut canopy, mut falling) = (0, 0);
            for t in 0..15 {
                v.time = 213. + t as f32 / 30.;
                shower(&mut m, &w, &v);
                assert!(m.vertices.len() < 60_000);
                for q in m.vertices.as_chunks::<4>().0 {
                    let ix = Vec3::from_array(q[0].coordinates()).floor().as_ivec3()
                        + v.origin.as_ivec3();
                    let (tile, k) = w.rain_stop(ix.x, ix.z).unwrap();
                    assert!(tile < TOP);
                    let top = (tile + 1) as f32 - if k == Tide { 0.125 } else { 0. };
                    for p in q {
                        let local = Vec3::from_array(p.coordinates());
                        let i = local.floor().as_ivec3() + v.origin.as_ivec3();
                        assert_eq!((ix.x, ix.z), (i.x, i.z));
                        assert!(local.y + v.origin.y + 0.0001 >= top);
                    }
                    canopy += usize::from(tile == 58);
                    falling += usize::from(tile != 58);
                }
            }
            assert!(canopy >= 100 && falling > 1000);
            v.storm = 0.;
            shower(&mut m, &w, &v);
            assert!(m.indices.is_empty());
            v.storm = 1.;
            v.water = 1.;
            shower(&mut m, &w, &v);
            assert!(m.indices.is_empty());
        }
    }
}
