//! Rig-locked flecks and contact shading. No texture atlas, model files
//! or secondary render pass: the nearest animals use a small tessellated
//! skin which rotates with each joint. Every coat's pattern is stable.
use super::{Game, Joint, Vec3, vec3};
use crate::{
    mesh::{DIR, EXPOSED, U, V, Vertex, X, Y},
    terrain::{Chunk, key_at, unit},
    tiles::{Wash, facet, rgb},
};
use glam::IVec3;

// Markings belong to the joint: two sides share the same wool points,
// a loose band crosses both shoulders, the shell's lip climbs its back.
// Layer the accents over a quiet dye; random freckles alone have no form.
fn fleece(c: u32, p: Vec3) -> (u32, f32) {
    let h = p.y;
    let x = p.x.abs();
    let z = p.z;
    let rib = ((z + 0.5) * 12.).floor() as i32;
    let w = (rib * 3).rem_euclid(5) as f32 * 0.029;
    match c {
        // A light jaw and throat, darker dorsal guard hairs.
        0xb65a32 if h > 0.22 + w && x < 0.44 => (0x74372f, 0.64),
        0xb65a32 if h < -0.29 + w => (0xf6cb90, 0.67),
        0xb65a32 if z > 0.19 && h < 0.27 => (0xda8642, 0.32),
        0xcc7243 if h < -0.18 || (x < 0.095 && z < -0.1) => (0xffe6ad, 0.68),
        // Layered breast feathers, bare red margin beneath the wings.
        0xf1dfd0 if h < -0.17 + w => (0xe4b3b0, 0.42),
        0xf1dfd0 if z > 0.03 && x > 0.18 && h > -0.07 + w => (0x98a0bc, 0.40),
        0xcf4a38 if h > 0.05 && (rib % 3 == 1 || x < 0.13) => (0xffae5b, 0.58),
        // Gill sockets and dapples on newt and thistle.
        0x8e91d6 | 0x506cb8 if h < -0.24 + w => (0xc684da, 0.66),
        0x8e91d6 | 0x506cb8 if h > 0.12 && (rib + (x * 14.) as i32) % 5 == 1 => (0x72dae9, 0.61),
        0xc7a3a2 | 0xa06e76 | 0xe4b68f if h < -0.18 + w => (0xffefd0, 0.58),
        0xc7a3a2 | 0xe4b68f if x < 0.14 && h > 0. => (0xf7ccbf, 0.48),
        // Cooled, ribbed edges on the ceramic sentinels.
        0x28375a | 0x31445e | 0x4c2859 if rib == 1 || rib == 10 => (0x76a8c4, 0.35),
        0x6a2840 | 0xd34431 if h > 0.28 || x < 0.06 => (0xff9659, 0.42),
        _ => (c, 0.),
    }
}

pub(super) fn coat(m: &mut Joint<'_>, size: Vec3, c: u32, detailed: bool) {
    if !detailed {
        m.part(Vec3::ZERO, size, c);
        return;
    }
    let base = rgb(c);
    // Keep the density in physical units: small cheeks don't look like
    // television static and a long flank doesn't get stretched patches.
    for f in 0..6 {
        let n = DIR[f].as_vec3();
        let normal = m.q * n;
        let u = U[f].as_vec3();
        let v = V[f].as_vec3();
        let extent = |axis: Vec3| (axis.abs().dot(size) * 23.).round().clamp(2., 11.) as i32;
        let nx = extent(u);
        let ny = extent(v);
        let sx = 1. / nx as f32;
        let sy = 1. / ny as f32;
        let seed = c ^ (f as u32 * 0x1234);
        for y in 0..ny {
            for x in 0..nx {
                let strand = unit(x / 2, y / 2, seed);
                let freckle = unit(x, y, seed ^ 0x2a2a);
                let pen = 0.877 + 0.162 * strand + 0.082 * freckle;
                let tip = if freckle > 0.95 { 0.085 } else { 0. };
                let hub =
                    n * 0.5 + u * ((x as f32 + 0.5) * sx - 0.5) + v * ((y as f32 + 0.5) * sy - 0.5);
                let (dye, alpha) = fleece(c, hub);
                let accent = rgb(dye);
                let swatch: [f32; 3] = std::array::from_fn(|i| {
                    base[i] as f32 * (1. - alpha) + accent[i] as f32 * alpha
                });
                // Air's flat, white tile preserves our own per-cell tints.
                m.g.emit(
                    std::array::from_fn(|i| {
                        let h = ((x + (X[i] + 1) / 2) as f32 * sx) - 0.5;
                        let k = ((y + (Y[i] + 1) / 2) as f32 * sy) - 0.5;
                        let local = n * 0.5 + u * h + v * k;
                        let stain = pen + tip + 0.195 * local.y;
                        let colour = swatch.map(|b| (b * stain).round() as u8);
                        Vertex::new(
                            m.p + m.q * (local * size * m.s),
                            normal,
                            [0; 2],
                            0,
                            m.flags,
                            colour,
                            1.,
                            0,
                        )
                    }),
                    false,
                );
            }
        }
    }
}

// Reproject the *actual* top material in world UVs, multiplying its vertex
// shade by a soft falloff. The footprint stops at tile edges if the next
// rock is missing. Terrain AO, roof height and the rain-exposed flag matter
// here; a dark solid plate would look pasted on, especially in the rain.
pub(super) fn contact(m: &mut Joint<'_>, g: &Game, origin: Vec3, radius: f32, amount: f32) {
    let square = Vec3::new(radius, 0., radius);
    let lo = (m.p - square).floor().as_ivec3();
    let hi = (m.p + square).floor().as_ivec3();
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            let at = IVec3::new(x, lo.y, z);
            let above = at + origin.as_ivec3();
            let floor = above - IVec3::Y;
            let kind = g.world.get(floor);
            if !kind.opaque() || g.world.get(above).solid() {
                continue;
            }
            let Some(ch) = g.world.chunks.get(&key_at(floor)) else {
                continue;
            };
            let index = Chunk::id(floor.x, floor.z);
            let roof = i32::from(ch.roof[index]);
            let sky = if above.y > roof {
                1.
            } else {
                (0.8 - (roof - above.y) as f32 * 0.12).max(0.08)
            };
            let flag = kind.glow()
                | if i32::from(ch.eaves[index]) == floor.y {
                    EXPOSED
                } else {
                    0
                };
            let base = Wash::column(floor.x, floor.z, g.world.seed).colour(kind, true);
            let surface = facet(kind, true, floor, g.world.seed);
            let occ = |dx: i32, dz: i32| {
                let a = g.world.get(above + IVec3::X * dx).opaque();
                let b = g.world.get(above + IVec3::Z * dz).opaque();
                let corner = g.world.get(above + IVec3::new(dx, 0, dz)).opaque();
                let index = if a && b {
                    3
                } else {
                    a as usize + b as usize + corner as usize
                };
                [1., 0.87, 0.75, 0.60][index]
            };
            let ao = [occ(-1, -1), occ(1, -1), occ(-1, 1), occ(1, 1)];
            let center = m.p - at.as_vec3();
            const STEPS: i32 = 6;
            // Snapping every grid point to its 1/255 UV ensures adjacent
            // quads really sample the same texel even while an animal moves.
            let cut = |c: f32, i: i32| {
                ((c + radius * (i as f32 * 2. / STEPS as f32 - 1.)) * 255.).round() as u8
            };
            for iz in 0..STEPS {
                let v0 = cut(center.z, iz);
                let v1 = cut(center.z, iz + 1);
                if v0 == v1 {
                    continue;
                }
                for ix in 0..STEPS {
                    let u0 = cut(center.x, ix);
                    let u1 = cut(center.x, ix + 1);
                    if u0 == u1 {
                        continue;
                    }
                    m.g.emit(
                        [[u0, v1], [u1, v1], [u1, v0], [u0, v0]].map(|uv| {
                            let [u, v] = uv.map(|s| s as f32 / 255.);
                            let pos = at.as_vec3() + vec3(u, 0.0025, v);
                            let d = (pos - m.p).length_squared() / (radius * radius);
                            let fade = (1. - d).max(0.).powi(2);
                            let tint = (ao[0] * (1. - u) + ao[1] * u) * (1. - v)
                                + (ao[2] * (1. - u) + ao[3] * u) * v;
                            let shade =
                                base.map(|q| (q as f32 * tint * (1. - fade * amount)) as u8);
                            Vertex::new(pos, Vec3::Y, uv, surface, flag, shade, sky, 0)
                        }),
                        false,
                    );
                }
            }
        }
    }
}
