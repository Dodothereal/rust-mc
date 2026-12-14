use crate::{
    catalogue::Kind::{self, *},
    terrain::*,
    tiles::{Wash, facet, rgb, tile},
    world::{LIGHT_HALO, World},
};
use bytemuck::{Pod, Zeroable};
#[cfg(test)]
use glam::IVec2;
use glam::{IVec3, Quat, Vec3};
use rayon::prelude::*;

#[path = "briar.rs"]
mod briar;
pub const WIND: u8 = 16;
pub const GRASS: u8 = 32;
pub const EXPOSED: u8 = 64;
pub const GHOST: u8 = 128;
pub const QUAD_UV: [[u8; 2]; 4] = [[0, 255], [255, 255], [255, 0], [0, 0]];
pub const DIR: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];
pub const U: [IVec3; 6] = [
    IVec3::NEG_Z,
    IVec3::Z,
    IVec3::X,
    IVec3::X,
    IVec3::X,
    IVec3::NEG_X,
];
pub const V: [IVec3; 6] = [
    IVec3::Y,
    IVec3::Y,
    IVec3::NEG_Z,
    IVec3::Z,
    IVec3::Y,
    IVec3::Y,
];
pub const X: [i32; 4] = [-1, 1, 1, -1];
pub const Y: [i32; 4] = [-1, -1, 1, 1];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pos: [f32; 3],
    tex: [u8; 4],    // UV in 1/255 units, array layer, material flags
    norm: [i8; 4],   // xyz signed normals, sky visibility 0..127
    colour: [u8; 4], // tinted albedo × ambient occlusion, local glow
}
impl Vertex {
    // All low plants, even the ones with axial lighting normals, are
    // double-sided and must survive the broad visibility filter.
    pub(crate) fn sided(&self) -> Option<usize> {
        if self.tex[3] & GRASS != 0 {
            return None;
        }
        match self.norm {
            [127, 0, 0, _] => Some(0),
            [-127, 0, 0, _] => Some(1),
            [0, 127, 0, _] => Some(2),
            [0, -127, 0, _] => Some(3),
            [0, 0, 127, _] => Some(4),
            [0, 0, -127, _] => Some(5),
            _ => None,
        }
    }
    #[cfg(test)]
    pub(crate) fn coordinates(&self) -> [f32; 3] {
        self.pos
    }
    #[cfg(test)]
    pub(crate) fn water_drift(&self) -> [u8; 3] {
        [self.colour[0], self.colour[1], self.colour[2]]
    }
    /// Negative sky visibility is reserved for the moving pickup pass.
    /// Decoded on both backends as `abs(sky)`; no UV or light bit is stolen.
    pub(crate) fn pickup(&mut self, visibility: f32) {
        self.norm[3] = -((visibility.clamp(0.08, 1.) * 127.).round() as i8);
    }
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Uint8x4,2=>Snorm8x4,3=>Unorm8x4],
    };
    #[inline]
    #[expect(
        clippy::too_many_arguments,
        reason = "One argument per attribute in the packed terrain vertex, also shared by rig geometry."
    )]
    pub fn new(
        p: Vec3,
        n: Vec3,
        uv: [u8; 2],
        layer: u8,
        flag: u8,
        tint: [u8; 3],
        sky: f32,
        lamp: u8,
    ) -> Self {
        Self {
            pos: p.to_array(),
            tex: [uv[0], uv[1], layer, flag],
            norm: [
                (n.x * 127.) as i8,
                (n.y * 127.) as i8,
                (n.z * 127.) as i8,
                (sky * 127.) as i8,
            ],
            colour: [tint[0], tint[1], tint[2], lamp],
        }
    }
}
#[derive(Default)]
pub struct Geometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
impl Geometry {
    /// Lower the entire posed assembly as one rigid translation. y + w is
    /// linear across each triangle, so the extremal vertex bounds the glove,
    /// cuff, held model and any articulated detail. The soft maximum matches
    /// slope at both shoulders and never leaves a corner above the limit.
    pub fn tuck_below(&mut self, first: usize, lens: glam::Mat4, limit: f32) {
        let bottom = lens.row(1) + lens.row(3);
        let top = self.vertices[first..]
            .iter()
            .map(|v| bottom.dot(Vec3::from(v.pos).extend(1.)))
            .fold(f32::NEG_INFINITY, f32::max);
        const BLEND: f32 = 0.070;
        let error = top - limit;
        if error <= -BLEND {
            return;
        }
        let lower = if error < BLEND {
            (error + BLEND).powi(2) / (4. * BLEND)
        } else {
            error
        } / bottom.y;
        for v in &mut self.vertices[first..] {
            v.pos[1] -= lower;
        }
    }
    pub fn mirror_wrist(&mut self, vertex: usize, index: usize) {
        for v in &mut self.vertices[vertex..] {
            v.pos[0] = -v.pos[0];
            v.norm[0] = -v.norm[0];
        }
        for tri in self.indices[index..].as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    }
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear()
    }
    #[inline]
    pub fn emit(&mut self, v: [Vertex; 4], flip: bool) {
        let s = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&v);
        self.indices.extend_from_slice(&if flip {
            [s, s + 1, s + 3, s + 1, s + 2, s + 3]
        } else {
            [s, s + 1, s + 2, s, s + 2, s + 3]
        });
    }
    pub fn cuboid(&mut self, p: Vec3, size: Vec3, q: Quat, c: u32, kind: Kind, flag: u8) {
        let tint = rgb(c);
        for f in 0..6 {
            let layer = tile(kind, f == 2 || f == 3);
            let n = q * DIR[f].as_vec3();
            self.emit(
                std::array::from_fn(|i| {
                    let offset = (DIR[f] + U[f] * X[i] + V[f] * Y[i]).as_vec3() * size * 0.5;
                    Vertex::new(
                        p + q * offset,
                        n,
                        QUAD_UV[i],
                        layer,
                        flag | kind.glow(),
                        tint,
                        1.,
                        0,
                    )
                }),
                false,
            );
        }
    }
}

pub struct Land {
    pub ck: Key,
    pub ground: Geometry,
    pub water: Geometry,
    pub glass: Geometry,
    pub min: i32,
    pub max: i32,
}
const D: i32 = SIDE + 2 * LIGHT_HALO;
const H: i32 = TOP - BASE + 2;
const Q: usize = (D * D * H) as usize;
const fn off(d: IVec3) -> i32 {
    (d.z * D + d.x) * H + d.y
}
#[inline]
fn idx(x: i32, y: i32, z: i32) -> usize {
    (((z + LIGHT_HALO) * D + x + LIGHT_HALO) * H + y - BASE + 1) as usize
}
/// Small immutable window held by a terrain worker. An edit forks at most
/// one 16×16 chunk, not an entire world. The halo also carries its neighbours
/// because both lighting and face visibility depend on their cells.
pub(crate) struct Neighbourhood {
    ck: Key,
    seed: u32,
    realm: Realm,
    epoch: u32,
    chunks: [Option<std::sync::Arc<Chunk>>; 9],
}
impl Neighbourhood {
    fn addr(ck: Key, index: usize) -> Key {
        ck + Key::new(index as i32 % 3 - 1, index as i32 / 3 - 1)
    }
    pub(crate) fn capture(world: &World, ck: Key) -> Self {
        Self {
            ck,
            seed: world.seed,
            realm: world.realm,
            epoch: world.epoch,
            chunks: std::array::from_fn(|i| world.chunks.get(&Self::addr(ck, i)).cloned()),
        }
    }
    /// Pointer identity is safe against ABA: we keep the old allocation
    /// alive until this comparison, including through remove and reload.
    pub(crate) fn current(&self, world: &World) -> bool {
        self.epoch == world.epoch
            && self.realm == world.realm
            && self.seed == world.seed
            && self.chunks.iter().enumerate().all(|(i, arc)| {
                match (arc, world.chunks.get(&Self::addr(self.ck, i))) {
                    (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
            })
    }
    #[inline]
    fn column_owner(&self, x: i32, z: i32) -> Option<&Chunk> {
        let d = key(x, z) - self.ck;
        debug_assert!(d.abs().max_element() <= 1);
        self.chunks[(d.x + 3 * d.y + 4) as usize].as_deref()
    }
    #[inline]
    fn get(&self, p: IVec3) -> Kind {
        if p.y < BASE && self.realm == Realm::Orchard {
            return Air;
        }
        self.column_owner(p.x, p.z)
            .map_or(Bed, |c| c.at(p.x, p.y, p.z))
    }
    // Each bit we skip is either air or inside a closed opaque shell.
    // The lower halo is solid and the top halo is empty. A missing
    // horizontal neighbour remains open, exactly like the padded grid.
    #[inline]
    fn exposed(&self, x: i32, z: i32) -> u128 {
        let Some(col) = self.column_owner(x, z) else {
            return 0;
        };
        let walls = |x, z| self.column_owner(x, z).map_or(0, |c| c.walls(x, z));
        let m = col.walls(x, z);
        let buried = m
            & ((m << 1) | 1)
            & (m >> 1)
            & walls(x - 1, z)
            & walls(x + 1, z)
            & walls(x, z - 1)
            & walls(x, z + 1);
        col.occupied(x, z) & !buried
    }
    /// Evaluate by the shared integer corner rather than by the owning
    /// face. In particular x=15 and x=16 see the same four water columns.
    /// Return the waterline and a current encoded in the otherwise unused
    /// colour bytes. Arc/terrain cache keys already include the flow front.
    /// No new streams, extra triangles or per-frame CPU animation.
    fn water_profile(&self, corner: IVec3) -> (f32, [u8; 3]) {
        let mut sum = 0.;
        let mut count = 0u32;
        let mut levels = [None; 4];
        let mut covered = false;
        let mut falling = false;
        for (i, side) in [IVec3::ZERO, IVec3::X, IVec3::Z, IVec3::X + IVec3::Z]
            .into_iter()
            .enumerate()
        {
            let p = corner - side;
            let Some(chunk) = self.column_owner(p.x, p.z) else {
                continue;
            };
            if chunk.at(p.x, p.y, p.z) != Tide {
                continue;
            }
            let n = chunk
                .runoff
                .get(&Chunk::index(p.x, p.y, p.z))
                .copied()
                .unwrap_or(0);
            let drop = n == crate::world::swash::DROP;
            // A waterfall feeds the floor (stage one) on its landing.
            // Treat it like a donor, not the end of a sideways channel.
            levels[i] = Some(if drop { 0i16 } else { n as i16 });
            falling |= drop;
            covered |= chunk.at(p.x, p.y + 1, p.z) == Tide;
            sum += crate::world::swash::height(n);
            count += 1;
        }
        let height = if covered {
            1.
        } else if count == 0 {
            0.875
        } else {
            sum / count as f32
        };
        let slope = |a: usize, b: usize| match (levels[a], levels[b]) {
            (Some(from), Some(to)) => (to - from).signum(),
            _ => 0,
        };
        let pack = |v: i16| (128 + 127 * v.signum()) as u8;
        let x = pack(slope(1, 0) + slope(3, 2));
        let z = pack(slope(2, 0) + slope(3, 1));
        (height, [x, z, if falling { 255 } else { 0 }])
    }
    pub(crate) fn draw(&self) -> Land {
        #[cfg(test)]
        let _geometry = crate::render::delivery::Span::new(self.ck, "mesh");
        bake_view(self)
    }
}

struct Pad {
    cells: Vec<Kind>,
    roof: [i32; (D * D) as usize],
    glows: Vec<u8>,
}
impl Pad {
    #[cfg(test)]
    fn gather(world: &World, ck: Key) -> Self {
        Self::from_scene(&Neighbourhood::capture(world, ck))
    }
    fn from_scene(world: &Neighbourhood) -> Self {
        let ck = world.ck;
        let mut p = Self {
            cells: vec![Air; Q],
            roof: [BASE; (D * D) as usize],
            glows: vec![0; Q],
        };
        let origin = ck * SIDE;
        let mut light = vec![];
        for z in -LIGHT_HALO..SIDE + LIGHT_HALO {
            for x in -LIGHT_HALO..SIDE + LIGHT_HALO {
                let wx = origin.x + x;
                let wz = origin.y + z;
                let index = idx(x, BASE, z);
                p.cells[index - 1] = Bed;
                if let Some(chunk) = world.column_owner(wx, wz) {
                    let column = chunk.column(wx, wz);
                    p.cells[index..index + column.len()].copy_from_slice(column);
                    p.roof[index / H as usize] = chunk.roof[Chunk::id(wx, wz)] as i32;
                    let mut lamps = chunk.lights(wx, wz);
                    while lamps != 0 {
                        let n = lamps.trailing_zeros() as usize;
                        lamps &= lamps - 1;
                        if DIR.into_iter().any(|d| {
                            let v = IVec3::new(wx, BASE + n as i32, wz) + d;
                            !world.get(v).opaque()
                        }) {
                            light.push((index + n, column[n].glow()));
                        }
                    }
                }
            }
        }
        // Breadth-first attenuation through air. Padded boundaries prevent
        // changes at the player’s feet from waiting on a distant job.
        let mut head = 0;
        while head < light.len() {
            let (at, v) = light[head];
            head += 1;
            if p.glows[at] >= v {
                continue;
            }
            p.glows[at] = v;
            if v <= 2 {
                continue;
            }
            let x = (at / H as usize) % D as usize;
            let z = at / (H * D) as usize;
            for (f, d) in DIR.iter().enumerate() {
                if (f == 0 && x == D as usize - 1)
                    || (f == 1 && x == 0)
                    || (f == 4 && z == D as usize - 1)
                    || (f == 5 && z == 0)
                {
                    continue;
                }
                let u = (at as i32 + off(*d)) as usize;
                if u >= Q || u.is_multiple_of(H as usize) || u % H as usize == H as usize - 1 {
                    continue;
                }
                if p.glows[u] < v - 2 && !p.cells[u].opaque() {
                    light.push((u, v - 2));
                }
            }
        }
        p
    }
    #[inline]
    fn sky(&self, i: usize, y: i32) -> f32 {
        let top = self.roof[i / H as usize];
        if y > top {
            1.
        } else {
            (0.8 - (top - y) as f32 * 0.12).max(0.08)
        }
    }
}
fn sprig(geo: &mut Geometry, p: IVec3, k: Kind, region: IVec3, tint: [u8; 3], sky: f32, glow: u8) {
    if matches!(k, Seedling | BerryBloom | Bush) {
        briar::plant(geo, p, k, region, sky, glow);
        return;
    }
    let (h, pivot, r, height) = sprig_pose(p, k, region);
    for angle in [0., 1.5707964] {
        let a = angle + (h % 41) as f32 * 0.093;
        let side = Vec3::new(a.sin(), 0., a.cos()) * r;
        let up = Vec3::Y * height;
        let vertices = [
            pivot - side,
            pivot + side,
            pivot + side + up,
            pivot - side + up,
        ];
        for inv in [false, true] {
            let corners = std::array::from_fn(|i| {
                let j = if inv { 3 - i } else { i };
                let normal = Vec3::new(-a.cos() * 0.32, 0.94, a.sin() * 0.32);
                Vertex::new(
                    vertices[j],
                    normal,
                    QUAD_UV[j],
                    tile(k, false),
                    GRASS | k.glow(),
                    if j < 2 {
                        tint.map(|c| ((c as u16 * 7) / 10) as u8)
                    } else {
                        tint
                    },
                    sky,
                    glow,
                )
            });
            geo.emit(corners, false);
        }
    }
}
#[inline]
fn contour(open: [bool; 4]) -> u8 {
    u8::from(open[0])
        | (u8::from(open[1]) << 1)
        | (u8::from(open[2]) << 2)
        | (u8::from(open[3]) << 3)
}
/// Only a full, stationary face is allowed to borrow the unused UV range.
/// Decode before interpolation so mip gradients retain their original slope.
#[inline]
fn contour_uv(i: usize, edge: u8) -> [u8; 2] {
    let [u, v] = QUAD_UV[i];
    if edge == 0 {
        return [u, v];
    }
    let word = 16 | edge;
    [if u == 0 { word } else { 255 - word }, v]
}
pub fn bake_many(world: &World, keys: &[Key]) -> Vec<Land> {
    keys.par_iter()
        .filter(|k| world.chunks.contains_key(k))
        .map(|&k| bake(world, k))
        .collect()
}
fn bake(world: &World, ck: Key) -> Land {
    Neighbourhood::capture(world, ck).draw()
}
fn bake_view(world: &Neighbourhood) -> Land {
    let ck = world.ck;
    let flowing = world
        .chunks
        .iter()
        .flatten()
        .any(|chunk| !chunk.runoff.is_empty());
    let pad = Pad::from_scene(world);
    let origin = ck * SIDE;
    let region = crate::meridian::tile_origin(ck);
    let mut land = Land {
        ck,
        ground: Geometry::default(),
        water: Geometry::default(),
        glass: Geometry::default(),
        min: TOP,
        max: BASE,
    };
    let c = &pad.cells;
    for z in 0..SIDE {
        for x in 0..SIDE {
            let px = origin.x + x;
            let pz = origin.y + z;
            let wash = Wash::column(px, pz, world.seed);
            let ceiling = world
                .column_owner(px, pz)
                .map_or(TOP, |c| i32::from(c.eaves[Chunk::id(px, pz)]));

            let first = idx(x, BASE, z);
            let mut candidates = world.exposed(px, pz);
            while candidates != 0 {
                let level = candidates.trailing_zeros();
                candidates &= candidates - 1;
                let y = BASE + level as i32;
                let at = first + level as usize;
                let k = c[at];
                debug_assert_ne!(k, Air);
                let p = IVec3::new(px, y, pz);
                if k == IrisOpen {
                    for (mid, ext) in crate::terrain::gate_posts(p - region) {
                        land.ground
                            .cuboid(mid, ext * 2., Quat::IDENTITY, 0x538b82, Air, 0);
                        for y in [-0.39, 0.39] {
                            land.ground.cuboid(
                                mid + Vec3::Y * y,
                                ext * Vec3::new(2.07, 0.15, 2.07),
                                Quat::IDENTITY,
                                0xf5c478,
                                Air,
                                5,
                            );
                        }
                    }
                    land.max = land.max.max(y + 1);
                    land.min = land.min.min(y);
                    continue;
                }
                if k.sprig() {
                    sprig(
                        &mut land.ground,
                        p,
                        k,
                        region,
                        wash.colour(k, true),
                        pad.sky(at, y),
                        pad.glows[at] * 17,
                    );
                    land.max = land.max.max(y + 1);
                    land.min = land.min.min(y);
                    continue;
                }
                let water = k == Tide;
                let clear = k == Bellglass;
                for f in 0..6 {
                    let face = (at as i32 + off(DIR[f])) as usize;
                    let other = c[face];
                    if other.opaque()
                        || (water && other == Tide)
                        || (clear && other == Bellglass)
                        || (k.canopy() && other.canopy())
                    {
                        continue;
                    }
                    if water && (f == 3 || (f != 2 && other.solid())) {
                        continue;
                    }
                    let u = off(U[f]);
                    let v = off(V[f]);
                    let normal = DIR[f].as_vec3();
                    let center = (p - region).as_vec3() + Vec3::splat(0.5) + normal * 0.5;
                    let base = if f == 3 {
                        match k {
                            Sward | Turf => Loam,
                            Velvet => Fossil,
                            Frost => Cloud,
                            _ => k,
                        }
                    } else {
                        k
                    };
                    let lid = f == 2 || f == 3;
                    let layer = facet(base, lid, p, world.seed);
                    let tint = wash.colour(base, lid);
                    // u-, u+, v+, v- in texture orientation. Where the next
                    // surface is coplanar there is no glint; this includes
                    // peers across a chunk boundary in the padded lattice.
                    let trim = if k.opaque() {
                        contour([-u, u, v, -v].map(|step| !c[(at as i32 + step) as usize].opaque()))
                    } else {
                        0
                    };
                    let flag = k.glow()
                        | if k.canopy() { WIND } else { 0 }
                        | if y == ceiling && (clear || f == 2) {
                            EXPOSED
                        } else {
                            0
                        };
                    let mut occlusion = [0; 4];
                    let sky = pad.sky(face, y + DIR[f].y);
                    let mut lum = pad.glows[face] * 17;
                    if water {
                        lum = if c[at - 1].solid() {
                            215
                        } else if c[at - 2].solid() {
                            90
                        } else {
                            0
                        };
                    }
                    let vertices = std::array::from_fn(|i| {
                        let du = X[i] * u;
                        let dv = Y[i] * v;
                        let a = (face as i32 + du) as usize;
                        let b = (face as i32 + dv) as usize;
                        let corner = (face as i32 + du + dv) as usize;
                        let sa = c[a].opaque();
                        let sb = c[b].opaque();
                        let occ = if sa && sb {
                            3
                        } else {
                            sa as usize + sb as usize + c[corner].opaque() as usize
                        };
                        occlusion[i] = occ;
                        let mut pos = center + (U[f] * X[i] + V[f] * Y[i]).as_vec3() * 0.5;
                        let mut current = [128, 128, 0];
                        if water {
                            let top = f == 2 || Y[i] > 0 && c[at + 1] != Tide;
                            if flowing && (top || f != 3) {
                                let mut corner =
                                    p + (DIR[f] + U[f] * X[i] + V[f] * Y[i] + IVec3::ONE) / 2;
                                corner.y = p.y;
                                let (depth, drift) = world.water_profile(corner);
                                current = drift;
                                if top {
                                    pos.y -= 1. - depth;
                                }
                            } else if top {
                                pos.y -= 0.125;
                            }
                        }
                        let ao = if water {
                            1.
                        } else {
                            [1., 0.87, 0.75, 0.60][occ]
                        };
                        let colour = if water {
                            current
                        } else {
                            tint.map(|t| (t as f32 * ao) as u8)
                        };
                        let lamp = if water {
                            lum
                        } else {
                            // Both sides of any shared vertex use exactly the same four
                            // light samples, even if they belong to different chunks.
                            let sum = pad.glows[face] as u16
                                + pad.glows[a] as u16
                                + pad.glows[b] as u16
                                + pad.glows[corner] as u16;
                            ((sum * 17 + 2) / 4) as u8
                        };
                        Vertex::new(
                            pos,
                            normal,
                            contour_uv(i, trim),
                            layer,
                            flag,
                            colour,
                            sky,
                            lamp,
                        )
                    });
                    let dst = if clear {
                        &mut land.glass
                    } else if water {
                        &mut land.water
                    } else {
                        &mut land.ground
                    };
                    dst.emit(
                        vertices,
                        occlusion[0] + occlusion[2] > occlusion[1] + occlusion[3],
                    );
                    land.max = land.max.max(y + 1);
                    land.min = land.min.min(y);
                }
            }
        }
    }
    land
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_late_patch_can_never_cover_a_player_edit_or_another_realm() {
        let mut world = World::new(SEED, Realm::Sound, IVec2::ZERO, 3, Default::default());
        let target = IVec3::new(0, 79, 0);
        let before = Neighbourhood::capture(&world, -IVec2::ONE);
        let distant = Neighbourhood::capture(&world, IVec2::splat(2));
        let geometry = before.draw();
        assert!(before.current(&world));
        assert!(world.edit(target, Lamp));
        assert_eq!(before.get(target), Air);
        assert_eq!(world.get(target), Lamp);
        assert!(!before.current(&world));
        assert!(distant.current(&world));
        assert_eq!(before.draw().ground.indices, geometry.ground.indices);
        let after = Neighbourhood::capture(&world, IVec2::ZERO);
        assert!(world.edit(target, Air));
        assert!(!after.current(&world));
        assert!(
            !before.current(&world),
            "Even a reversed edit must invalidate a late job"
        );
        let retired = Neighbourhood::capture(&world, IVec2::ZERO);
        world.cross(Realm::Hollow, IVec2::ZERO);
        assert!(!retired.current(&world));
    }
    #[test]
    fn an_emitter_lights_through_four_chunks_and_edits_revoke_it() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 3, Default::default());
        let light = IVec3::new(14, 79, 14);
        w.take_dirty(usize::MAX);
        assert!(w.edit(light, Lamp));
        let affected = w.take_dirty(0);
        let sample = |w: &World, ck: IVec2, x: i32, z: i32| {
            let p = Pad::gather(w, ck);
            p.glows[idx(x - ck.x * SIDE, light.y, z - ck.y * SIDE)]
        };
        for area in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
            assert!(
                affected.contains(&area),
                "Missing light invalidation at {area:?}"
            );
            assert_eq!(sample(&w, area, 16, 16), 7);
            assert_eq!(sample(&w, area, 14, 19), 5);
            assert_eq!(sample(&w, area, 17, 14), 9);
            assert_eq!(sample(&w, area, 14, 21), 1);
            assert_eq!(sample(&w, area, 14, 22), 0);
        }
        // A non-emissive edit also changes reachable cells in the next patch.
        assert!(w.edit(IVec3::new(15, 79, 14), Boards));
        assert!(w.take_dirty(0).contains(&IVec2::X));
        assert_eq!(sample(&w, IVec2::X, 17, 14), 5);
        assert!(w.edit(light, Air));
        assert!(w.take_dirty(0).contains(&IVec2::ONE));
        assert_eq!(sample(&w, IVec2::ONE, 16, 16), 0);
    }
    #[test]
    fn lighting_matches_on_the_shared_edge_of_adjacent_meshes() {
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 2, Default::default());
        for x in 10..=20 {
            for z in 6..=10 {
                w.edit(IVec3::new(x, 75, z), Boards);
            }
        }
        w.edit(IVec3::new(13, 77, 8), Lamp);
        let mut pairs = Vec::new();
        for ck in [IVec2::ZERO, IVec2::X] {
            let patch = bake(&w, ck);
            let mut seam: Vec<_> = patch
                .ground
                .vertices
                .iter()
                .filter(|v| v.pos[0] == 16. && v.pos[1] == 76. && v.norm[1] == 127)
                .map(|v| (v.pos[2] as i32, v.colour[3]))
                .collect();
            seam.sort_unstable();
            seam.dedup();
            pairs.push(seam);
        }
        assert!(pairs[0].len() >= 5 && pairs[0].iter().all(|v| v.1 > 0));
        assert_eq!(pairs[0], pairs[1]);
    }
    #[test]
    fn coplanar_stone_join_crosses_into_the_next_chunk_without_a_bevel() {
        for mask in 0u8..=15 {
            for (i, [u, v]) in QUAD_UV.into_iter().enumerate() {
                let [x, y] = contour_uv(i, mask);
                let code = x.min(255 - x);
                assert_eq!(code & 15, mask);
                assert_eq!([if x > 127 { 255 } else { 0 }, y], [u, v]);
            }
        }
        let mut w = World::new(SEED, Realm::Sound, IVec2::ZERO, 2, Default::default());
        let left = IVec3::new(SIDE - 1, 74, 7);
        let right = left + IVec3::X;
        let edge = |world: &World, ck: IVec2| {
            let geo = bake(world, ck).ground;
            let vs = geo
                .vertices
                .iter()
                .filter(|v| v.pos[1] == 75. && v.norm[1] == 127)
                .collect::<Vec<_>>();
            assert_eq!(vs.len(), 4);
            let mode = vs[0].tex[0].min(255 - vs[0].tex[0]) & 15;
            for v in vs {
                assert_eq!(mode, v.tex[0].min(255 - v.tex[0]) & 15)
            }
            mode
        };
        assert!(w.edit(left, Slate));
        assert_eq!(edge(&w, IVec2::ZERO), 15);
        assert!(w.edit(right, Slate));
        assert_eq!(edge(&w, IVec2::ZERO), 13);
        assert_eq!(edge(&w, IVec2::X), 14);
        assert!(w.edit(left, Air));
        assert_eq!(edge(&w, IVec2::X), 15);
    }
    #[test]
    fn faces_are_ccw_and_compact() {
        for i in 0..6 {
            assert_eq!(U[i].cross(V[i]), DIR[i]);
        }
        assert_eq!(std::mem::size_of::<Vertex>(), 24);
    }
    #[test]
    fn valid_indices_even_for_cave_boundaries() {
        for r in Realm::all() {
            let w = World::new(SEED, r, IVec2::ZERO, 2, Default::default());
            for l in bake_many(&w, &[IVec2::ZERO, IVec2::new(1, -1)]) {
                for g in [l.ground, l.water, l.glass] {
                    assert_eq!(g.indices.len() % 6, 0);
                    assert!(g.indices.iter().all(|&i| (i as usize) < g.vertices.len()));
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn no_column_skips_an_exposed_corner_or_garden() {
    use crate::{
        chart_house,
        terrain::{Realm, SEED},
    };
    for realm in [Realm::Sound, Realm::Hollow, Realm::Orchard] {
        let w = World::charted(
            SEED,
            realm,
            IVec2::ZERO,
            2,
            Default::default(),
            chart_house::generation(SEED),
        );
        for &key in w.chunks.keys() {
            let view = Neighbourhood::capture(&w, key);
            let pad = Pad::from_scene(&view);
            for z in 0..SIDE {
                for x in 0..SIDE {
                    let marks = view.exposed(key.x * SIDE + x, key.y * SIDE + z);
                    let mut original = 0;
                    for y in BASE..TOP {
                        let at = idx(x, y, z);
                        let k = pad.cells[at];
                        if k != Air
                            && (!k.opaque()
                                || DIR
                                    .iter()
                                    .any(|&v| !pad.cells[(at as i32 + off(v)) as usize].opaque()))
                        {
                            original |= 1u128 << (y - BASE);
                        }
                    }
                    assert_eq!(marks, original, "{realm:?} {key:?} {x} {z}");
                }
            }
        }
    }
}
