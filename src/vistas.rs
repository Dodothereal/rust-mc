//! A camera atlas, not another world. Draw the same seeded terrain out to
//! 100 chunks as a 2/4/8/16 m relief print, including exposed sea, islands,
//! a separate cave roof and a small set of simplified tree silhouettes.
//! No physics, underground resources, NPCs or save edits are simulated here.
//! The complete chunk takes over on *GPU installation*, not generation.
use super::{View, frustum};
use crate::{catalogue::Kind, terrain::*, tiles::rgb, world::World};
use bytemuck::{Pod, Zeroable};
use glam::{IVec2, Mat4, Vec3, Vec4};
use rayon::prelude::*;
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use wgpu::{util::DeviceExt, *};

pub const VISTA_CHUNKS: i32 = 100;
pub(super) const REACH: i32 = VISTA_CHUNKS * SIDE;
const STEP: i32 = 64;
const BAND: i32 = STEP * 4;
const APRON: i32 = STEP * 3;
const BANDS: i32 = (REACH + APRON) / BAND;
const WET: u8 = 32;
// The high three bits encode one plot class, never independent flags.
#[cfg(test)]
const CLASS: u8 = 0xe0;
const LEAF: u8 = 64;
const TURF: u8 = 96;
const CEILING: u8 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chart {
    seed: u32,
    realm: Realm,
    edition: Edition,
    anchor: IVec2,
}
impl Chart {
    fn new(w: &World) -> Self {
        let p = w.center * SIDE + IVec2::splat(SIDE / 2);
        // Keep every sample on a world-anchored lattice even below zero.
        let anchor = (p + IVec2::splat(STEP / 2)).div_euclid(IVec2::splat(STEP)) * STEP;
        Self {
            seed: w.seed,
            realm: w.realm,
            edition: w.edition,
            anchor,
        }
    }
    fn carries(&self, other: &Self) -> bool {
        // Work in i64: ordinary map warps can exceed 2^31 squared metres.
        self.same_land(other)
            && self
                .anchor
                .as_i64vec2()
                .distance_squared(other.anchor.as_i64vec2())
                <= i64::from((APRON - STEP).pow(2))
    }
    fn same_land(&self, other: &Self) -> bool {
        self.seed == other.seed && self.realm == other.realm && self.edition == other.edition
    }
    fn sample(&self, x: i32, z: i32) -> Plot {
        let c = Trail::surface(x, z, self.realm, self.seed, self.edition);
        let mut h = c.h;
        let mut k = c.surface;
        let roof = skyline(x, z, self.realm, self.seed, self.edition);
        if let Some((y, material)) = roof {
            h = y;
            k = material;
        }
        let wet = self.realm != Realm::Orchard && h < WATER;
        if wet {
            h = WATER;
            k = Kind::Tide;
        }
        Plot {
            top: h + 1,
            base: c.base,
            ceiling: c.ceiling,
            material: k,
            grove: if roof.is_some()
                || c.base == TOP
                || h <= WATER + 2
                || h + 17 >= c.ceiling
                || k == Kind::Path
                || (x.abs() <= 10 && z.abs() < 13)
                || ((x - TOWER.x).abs() <= 9 && (z - TOWER.y).abs() <= 10)
                || ((x + 15).abs() <= 4 && (z - 7).abs() <= 5)
                || (self.realm == Realm::Sound
                    && self.edition.southern(self.seed)
                    && Trail::dresses(x, z))
            {
                None
            } else {
                Some(c.wet)
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Plot {
    top: i32,
    base: i32,
    ceiling: i32,
    material: Kind,
    grove: Option<f32>,
}

/// Three visible quad faces from one packed relief column. Each side
/// terminates at the neighbouring level; at sector boundaries use a skirt.
/// Edges are integer world coordinates, not two separately rounded floats.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub(super) struct Prism {
    local: [i16; 4], // anchor-relative x z, global bottom / top
    dye: [u8; 4],    // colour metadata and width | class
    skirt: [i8; 4],  // west east north south, or crown cap/side tile IDs
}
impl Prism {
    pub(super) const LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
        array_stride: std::mem::size_of::<Self>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0=>Sint16x4,1=>Uint8x4,2=>Sint8x4],
    };
    fn new(pos: IVec2, lo: i32, hi: i32, material: Kind, width: u8, skirt: [i32; 4]) -> Self {
        debug_assert!(lo <= hi && lo >= BASE && hi <= TOP);
        let [r, g, b] = rgb(material.color());
        Self {
            local: [pos.x as i16, pos.y as i16, lo as i16, hi as i16],
            dye: [r, g, b, width],
            skirt: skirt.map(|h| h as i8),
        }
    }
}

/// A 64 m sector never crosses another sampling level. Neighbours in the
/// sector can share heights; a boundary skirt is also required anywhere a
/// 16 m cell can retire in favour of a complete interactive patch.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Cut {
    stride: i32,
    edge: i32,
    crown: Option<bool>,
}
fn cut(corner: IVec2) -> Option<Cut> {
    let r2 = (corner + IVec2::splat(STEP / 2)).length_squared();
    if r2 > (REACH + APRON + STEP).pow(2) {
        return None;
    }
    let stride = match r2 {
        d if d <= 192 * 192 => 2,
        d if d <= 448 * 448 => 4,
        d if d <= 928 * 928 => 8,
        _ => 16,
    };
    let edge = if r2 <= (SIDE * 32).pow(2) { SIDE } else { STEP };
    // At 4 m spacing some tree crowns change shape inside the 320 m
    // circle, even though their terrain level does not. Recut any sector
    // straddling that circle, and never conflate its two sides.
    let crown = if stride == 4 {
        let hi = corner + IVec2::splat(STEP - stride);
        let nearest = IVec2::ZERO.clamp(corner, hi);
        let furthest = corner.abs().max(hi.abs());
        if nearest.length_squared() >= 320 * 320 {
            Some(false)
        } else if furthest.length_squared() < 320 * 320 {
            Some(true)
        } else {
            None
        }
    } else {
        Some(stride == 2)
    };
    Some(Cut {
        stride,
        edge,
        crown,
    })
}
fn sector(chart: Chart, corner: IVec2, into: &mut Vec<Prism>) {
    let Some(Cut {
        stride,
        edge: edges,
        ..
    }) = cut(corner)
    else {
        return;
    };
    let side = STEP / stride;
    let offset = chart.anchor + corner;
    let plots: Vec<_> = (0..side * side)
        .map(|i| {
            chart.sample(
                offset.x + (i % side) * stride + stride / 2,
                offset.y + (i / side) * stride + stride / 2,
            )
        })
        .collect();
    for i in 0..side * side {
        let p = plots[i as usize];
        if p.base == TOP {
            continue;
        }
        let local = IVec2::new(i % side, i / side) * stride;
        let tor = corner + local;
        let at = offset + local;
        let edge = |q: i32| q.rem_euclid(edges) == 0;
        let skirt = |d: i32, boundary: bool| {
            if boundary {
                p.base
            } else {
                let b = plots[(i + d) as usize];
                if b.base == TOP {
                    p.base
                } else {
                    b.top.clamp(p.base, p.top)
                }
            }
        };
        let sides = if chart.realm == Realm::Orchard {
            [p.base; 4]
        } else {
            [
                skirt(-1, edge(at.x)),
                skirt(1, edge(at.x + stride)),
                skirt(-side, edge(at.y)),
                skirt(side, edge(at.y + stride)),
            ]
        };
        // Cave rock may reach its roof; in that case draw just one pillar.
        if p.ceiling < TOP && p.top >= p.ceiling {
            into.push(Prism::new(
                tor,
                p.base,
                TOP,
                Kind::Basalt,
                stride as u8,
                [p.base; 4],
            ));
            continue;
        }
        let class = match p.material {
            Kind::Tide => WET,
            Kind::Turf | Kind::Sward => TURF,
            _ => 0,
        };
        let mut tile = Prism::new(tor, p.base, p.top, p.material, stride as u8 | class, sides);
        if class == TURF {
            // Grazing flight exposes both the green cap and the soil
            // under the grass seam. Keep both plates and a one-byte
            // quantization of this plot's biome value in the same stride.
            let center = at + IVec2::splat(stride / 2);
            let wash =
                crate::tiles::Wash::column(center.x, center.y, chart.seed).colour(p.material, true);
            tile.dye[0] = crate::tiles::tile(p.material, true);
            tile.dye[1] = crate::tiles::tile(p.material, false);
            tile.dye[2] = (38 + i32::from(wash[0]) - i32::from(wash[2])).clamp(0, 90) as u8;
        }
        into.push(tile);
        if p.ceiling < TOP {
            into.push(Prism::new(
                tor,
                p.ceiling,
                TOP,
                Kind::Basalt,
                stride as u8 | CEILING,
                [p.ceiling; 4],
            ));
        }
        if p.grove.is_some() || in_shoulder(tor, stride) {
            trees(chart, into, tor, stride, p.top, p.grove.unwrap_or_default());
        }
    }
}
fn in_shoulder(cell: IVec2, stride: i32) -> bool {
    stride == 2 || (stride == 4 && cell.length_squared() < 320 * 320)
}

fn trees(chart: Chart, into: &mut Vec<Prism>, corner: IVec2, stride: i32, y: i32, wet: f32) {
    let lo = chart.anchor + corner;
    let hi = lo + IVec2::splat(stride - 1);
    // Keep roots in phase with the six-metre lattice of Chunk::for_chart.
    // In the outer two bands the silhouettes stand for groups, not entities.
    let s = chart.realm.seed(chart.seed) ^ 147;
    let start = lo.div_euclid(IVec2::splat(6));
    let end = hi.div_euclid(IVec2::splat(6));
    for v in start.y..=end.y {
        for u in start.x..=end.x {
            let q = bits(u, v, s);
            let p = IVec2::new(u * 6 + (q % 5) as i32, v * 6 + ((q >> 5) % 5) as i32);
            if p.cmplt(lo).any() || p.cmpgt(hi).any() {
                continue;
            }
            use Kind::{Birch, Blossom, Cap, Cedar, Coral, Needles, Starleaf};
            let near = in_shoulder(corner, stride);
            let floor = y;
            let (y, wet) = if near {
                let Some(c) = grove_site(p.x, p.y, chart.realm, chart.seed, chart.edition) else {
                    continue;
                };
                (c.h + 1, c.wet)
            } else {
                (y, wet)
            };
            let Some((kind, h)) = crown_spec(q, wet, chart.realm) else {
                continue;
            };
            let root = p - chart.anchor;
            // The six-metre grove candidate, not the current survey anchor,
            // owns the tint. A tree cannot change colour as its plot retires.
            let wash = crate::tiles::Wash::column(p.x, p.y, chart.seed).colour(kind, true);
            let mut add = |shift: IVec2, r: i32, bottom: i32, top: i32, k: Kind, flags: u8| {
                let mut piece = Prism::new(
                    root + shift - IVec2::splat(r),
                    bottom,
                    top,
                    k,
                    flags | (r * 2 + 1) as u8,
                    [bottom; 4],
                );
                if flags == LEAF {
                    // Crowns already have a uniform bottom at local.z.
                    // Carry two atlas IDs in those otherwise repeated
                    // bytes. Keep 16 bytes per instance at every range.
                    piece.dye[..3].copy_from_slice(&wash);
                    piece.skirt[0] = crate::tiles::tile(k, true) as i8;
                    piece.skirt[1] = crate::tiles::tile(k, false) as i8;
                }
                into.push(piece);
            };
            let zero = IVec2::ZERO;
            if near {
                // Both levels now share root, species, height and exact
                // terminal leaf samples. Keep one or two compact volumes
                // per lobe, not a hollow cube or a second detailed mesh.
                let at = floor.min(y);
                let axis = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];
                if kind == Needles {
                    add(zero, 0, at, y + 3, Cedar, 0);
                    add(zero, 1, y + 3, y + h, kind, LEAF);
                    for d in axis {
                        let mut shoulder = y + 3;
                        let mut lower = y + h;
                        let mut upper = y;
                        for j in 2..h - 2 {
                            let radius = spray_radius(h, j);
                            let level = y + h - j;
                            if shoulder == y + 3
                                && radius >= 2
                                && leaf_sample(p, d * 2, level, radius, q)
                            {
                                shoulder = level + 1;
                            }
                            if radius == 3 && leaf_sample(p, d * 3, level, radius, q) {
                                lower = lower.min(level);
                                upper = upper.max(level + 1);
                            }
                        }
                        if shoulder > y + 3 {
                            add(d, 1, y + 3, shoulder, kind, LEAF);
                        }
                        if upper > lower {
                            add(d * 2, 1, lower, upper, kind, LEAF);
                        }
                    }
                    add(zero, 0, y + h, y + h + 2, kind, LEAF);
                } else if kind == Cap {
                    add(zero, 0, at, y + h, Kind::Stalk, 0);
                    add(zero, 2, y + h, y + h + 1, kind, LEAF);
                    for d in axis {
                        if leaf_sample(p, d * 3, y + h, 3, q) {
                            add(d * 2, 1, y + h, y + h + 1, kind, LEAF);
                        }
                    }
                    add(zero, 1, y + h + 1, y + h + 2, kind, LEAF);
                } else {
                    let trunk = match kind {
                        Coral => Kind::Stalk,
                        Blossom | Starleaf => Birch,
                        _ => Cedar,
                    };
                    add(zero, 0, at, y + h, trunk, 0);
                    add(zero, 2, y + h - 1, y + h + 1, kind, LEAF);
                    for (i, d) in axis.into_iter().enumerate() {
                        let b = y + h - 2 + ((q >> (3 * i)) % 3) as i32;
                        let edge = leaf_sample(p + d * 2, d * 2, b, 2, q);
                        add(d * 2, 1, b, b + 2, kind, LEAF);
                        if edge {
                            add(d * 4, 0, b, b + 1, kind, LEAF);
                        }
                    }
                    add(zero, 1, y + h + 1, y + h + 2, kind, LEAF);
                }
            } else if stride <= 4 {
                if kind == Needles {
                    let waist = y + h - (h / 2);
                    add(zero, 0, y, y + 3, Cedar, 0);
                    add(zero, 3, y + 3, waist, kind, LEAF);
                    add(zero, 2, waist, y + h - 1, kind, LEAF);
                    add(zero, 1, y + h - 1, y + h, kind, LEAF);
                    add(zero, 0, y + h, y + h + 2, kind, LEAF);
                } else {
                    let trunk = match kind {
                        Cap | Coral => Kind::Stalk,
                        Blossom | Starleaf => Birch,
                        _ => Cedar,
                    };
                    add(zero, 0, y, y + h - 2, trunk, 0);
                    add(zero, 2, y + h - 2, y + h + 1, kind, LEAF);
                    add(zero, 3, y + h - 2, y + h, kind, LEAF);
                    add(zero, 1, y + h + 1, y + h + 2, kind, LEAF);
                }
            } else {
                // The dark foot of the crown meets the ground, avoiding subpixel
                // speckle from trunks and the false impression of floating trees.
                add(
                    zero,
                    if stride == 8 { 3 } else { 4 },
                    y,
                    y + h + 1,
                    kind,
                    LEAF,
                );
                if stride == 16 && (q & 1) == 0 {
                    continue;
                }
                return;
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Batch {
    middle: IVec2,
    width: i32,
    span: Range<u32>,
}
struct Print {
    chart: Chart,
    batches: Vec<Batch>,
    columns: Vec<Prism>,
    cuts: Vec<u32>,
}
impl Print {
    // The survey loops over 256 m bands; each band holds sixteen 64 m
    // sectors. Look up a sector in the *previous* anchor's local frame.
    fn transfer(&self, corner: IVec2, shift: IVec2, into: &mut Vec<Prism>) -> bool {
        let old = corner + shift;
        let edge = REACH + APRON;
        if old.min_element() < -edge || old.max_element() >= edge {
            return false;
        }
        let Some(new) = cut(corner) else { return false };
        if new.crown.is_none() || Some(new) != cut(old) {
            return false;
        }
        let grid = (old + IVec2::splat(edge)) / STEP;
        let row = BAND / STEP;
        let band = (grid.y / row) * (2 * BANDS) + grid.x / row;
        let index = (band * row * row + grid.y % row * row + grid.x % row) as usize;
        let start = into.len();
        into.extend_from_slice(
            &self.columns[self.cuts[index] as usize..self.cuts[index + 1] as usize],
        );
        for p in &mut into[start..] {
            p.local[0] -= shift.x as i16;
            p.local[1] -= shift.y as i16;
        }
        true
    }
    fn survey(chart: Chart) -> Self {
        Self::resurvey(chart, None)
    }
    fn resurvey(chart: Chart, installed: Option<&Self>) -> Self {
        #[cfg(test)]
        let _survey = super::delivery::Span::new(chart.anchor, "survey-worker");
        let previous = installed.filter(|p| p.chart.carries(&chart));
        let shift = previous.map_or(IVec2::ZERO, |p| chart.anchor - p.chart.anchor);
        let side = BANDS * 2;
        let strips: Vec<_> = (0..side * side)
            .into_par_iter()
            .map(|i| {
                let corner = (IVec2::new(i % side, i / side) - IVec2::splat(BANDS)) * BAND;
                let mut columns = vec![];
                let mut batches = vec![];
                let mut cuts = [0; (BAND / STEP * (BAND / STEP)) as usize];
                let split = (corner + IVec2::splat(BAND / 2)).abs().max_element() <= BAND / 2;
                for z in 0..BAND / STEP {
                    for x in 0..BAND / STEP {
                        let local = corner + IVec2::new(x, z) * STEP;
                        let start = columns.len() as u32;
                        if !previous.is_some_and(|p| p.transfer(local, shift, &mut columns)) {
                            sector(chart, local, &mut columns);
                        }
                        let stop = columns.len() as u32;
                        cuts[(z * (BAND / STEP) + x) as usize] = stop;
                        if split && start < stop {
                            batches.push(Batch {
                                middle: local + IVec2::splat(STEP / 2),
                                width: STEP,
                                span: start..stop,
                            });
                        }
                    }
                }
                if !split && !columns.is_empty() {
                    batches.push(Batch {
                        middle: corner + IVec2::splat(BAND / 2),
                        width: BAND,
                        span: 0..columns.len() as u32,
                    });
                }
                (batches, columns, cuts)
            })
            .collect();
        let mut batches = Vec::with_capacity(strips.len() + 64);
        let mut columns = Vec::with_capacity(strips.iter().map(|(_, list, _)| list.len()).sum());
        let mut cuts = Vec::with_capacity(1 + ((2 * BANDS * BAND / STEP).pow(2)) as usize);
        cuts.push(0);
        for (pieces, list, ends) in strips {
            let start = columns.len() as u32;
            cuts.extend(ends.into_iter().map(|end| end + start));
            columns.extend_from_slice(&list);
            batches.extend(pieces.into_iter().map(|mut b| {
                b.span = (b.span.start + start)..(b.span.end + start);
                b
            }));
        }
        Self {
            chart,
            batches,
            columns,
            cuts,
        }
    }
}

struct Installed {
    // One resident CPU copy. No history, no disk and no player edits.
    print: Arc<Print>,
    data: Buffer,
}
impl Installed {
    fn bind(device: &Device, print: Print) -> Self {
        #[cfg(test)]
        let _survey = super::delivery::Span::new(print.chart.anchor, "survey-bind");
        let data = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("outer chart · relief"),
            contents: bytemuck::cast_slice(&print.columns),
            usage: BufferUsages::VERTEX,
        });
        Self {
            print: Arc::new(print),
            data,
        }
    }
}
#[derive(Default)]
pub(super) struct Vista {
    installed: Option<Installed>,
    index: Option<Buffer>,
    pending: Option<Receiver<Print>>,
}
impl Vista {
    pub(super) fn opening(edition: Edition) -> Self {
        // Begin the matching title survey while the graphics pipelines compile.
        let chart = Chart {
            seed: SEED,
            realm: Realm::Sound,
            edition,
            anchor: IVec2::ZERO,
        };
        let (tx, rx) = mpsc::channel();
        rayon::spawn_fifo(move || {
            let _ = tx.send(Print::survey(chart));
        });
        Self {
            pending: Some(rx),
            ..Self::default()
        }
    }
    pub(super) fn receipt(&self, world: &World) -> Option<(usize, u64)> {
        self.installed
            .as_ref()
            .filter(|s| s.print.chart.carries(&Chart::new(world)))
            .map(|s| (s.print.batches.len(), s.data.size()))
    }
    // At most one background job. Keep drawing the previous atlas, with
    // 192 m of extra edge coverage, while the next atlas is prepared.
    pub(super) fn synchronize(&mut self, world: &World, device: &Device, settle: bool) {
        if self.index.is_none() {
            self.index = Some(device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("outer chart · three facing quads"),
                contents: bytemuck::cast_slice(&[
                    0u16, 1, 2, 2, 3, 0, 4, 5, 6, 6, 7, 4, 8, 9, 10, 10, 11, 8,
                ]),
                usage: BufferUsages::INDEX,
            }));
        }
        let next = Chart::new(world);
        // Film prewarms request the exact anchor. Interactive movement
        // never waits on a worker while the current apron covers the view.
        let legal = |c: &Chart| if settle { *c == next } else { c.carries(&next) };
        if !self
            .installed
            .as_ref()
            .is_some_and(|s| legal(&s.print.chart))
        {
            let opening = self.pending.take().filter(|_| {
                (settle || self.installed.is_none()) && rayon::current_thread_index().is_none()
            });
            let print = opening
                .and_then(|rx| {
                    #[cfg(test)]
                    let _wait = super::delivery::Span::new(next.anchor, "survey-wait");
                    rx.recv().ok()
                })
                .filter(|p| legal(&p.chart))
                .unwrap_or_else(|| {
                    #[cfg(test)]
                    let _urgent = super::delivery::Span::new(next.anchor, "survey-inline");
                    Print::resurvey(next, self.installed.as_ref().map(|s| s.print.as_ref()))
                });
            self.installed = Some(Installed::bind(device, print));
            return;
        }
        if settle {
            self.pending = None;
            return;
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(print) => {
                    // A reversal can put us back over the current anchor
                    // before a background survey finishes. Never regress.
                    let old = self.installed.as_ref().unwrap().print.chart;
                    if legal(&print.chart)
                        && print.chart.anchor.distance_squared(next.anchor)
                            < old.anchor.distance_squared(next.anchor)
                    {
                        self.installed = Some(Installed::bind(device, print));
                    }
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(mpsc::TryRecvError::Empty) => return,
            }
        }
        let data = &self.installed.as_ref().unwrap().print;
        if data.chart.anchor != next.anchor {
            let previous = Arc::clone(data);
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            rayon::spawn_fifo(move || {
                let _ = tx.send(Print::resurvey(next, Some(&previous)));
            });
        }
    }
    pub(super) fn anchor(&self) -> IVec2 {
        self.installed.as_ref().unwrap().print.chart.anchor
    }
    pub(super) fn draw(
        &self,
        pass: &mut RenderPass<'_>,
        v: View,
        clip: Mat4,
        world_center: Key,
        bitmap: &[[u32; 4]; 32],
    ) -> (usize, usize) {
        let s = self.installed.as_ref().unwrap();
        let planes = frustum(clip);
        let mut calls = 0;
        let mut count = 0;
        pass.set_index_buffer(self.index.as_ref().unwrap().slice(..), IndexFormat::Uint16);
        pass.set_vertex_buffer(0, s.data.slice(..));
        let mut range = 0..0;
        for b in &s.print.batches {
            let width = b.width as f32 * 0.5 + 5.;
            let ext = Vec3::new(width, (TOP - BASE) as f32 * 0.5 + 1., width);
            let at = s.print.chart.anchor + b.middle;
            let centre = Vec3::new(at.x as f32, (TOP + BASE) as f32 * 0.5, at.y as f32) - v.origin;
            if !inside(centre, ext, &planes) || b.width == STEP && covered(at, world_center, bitmap)
            {
                continue;
            }
            if range.end == b.span.start {
                range.end = b.span.end;
            } else {
                if !range.is_empty() {
                    pass.draw_indexed(0..18, 0, range);
                    calls += 1;
                }
                range = b.span.clone();
            }
            count += b.span.len() * 6;
        }
        if !range.is_empty() {
            pass.draw_indexed(0..18, 0, range);
            calls += 1;
        }
        (calls, count)
    }
}
// Near sectors are split on 64 m boundaries. If every patch in a sector
// and its one-chunk canopy fringe has arrived, skip the *vertex* work too.
// A partial sector still consults the equivalent per-column mask on GPU.
fn covered(middle: IVec2, center: Key, bits: &[[u32; 4]; 32]) -> bool {
    let base = middle / SIDE - center + IVec2::splat(32);
    let extent = STEP / (SIDE * 2) + 1;
    if base.min_element() < extent || base.max_element() > 64 - extent {
        return false;
    }
    for y in (base.y - extent)..(base.y + extent) {
        for x in (base.x - extent)..(base.x + extent) {
            let bit = (y * 64 + x) as usize;
            if bits[bit / 128][(bit / 32) % 4] & (1 << (bit % 32)) == 0 {
                return false;
            }
        }
    }
    true
}
fn inside(centre: Vec3, ext: Vec3, planes: &[Vec4; 6]) -> bool {
    planes
        .iter()
        .all(|p| p.dot(centre.extend(1.)) + p.truncate().abs().dot(ext) >= 0.)
}
/// One bit per installed chunk; this 64² map encloses the largest permitted
/// 24-chunk radius, eviction margin and either sign of the coordinate axes.
pub(super) fn resident_bitmap<'a>(
    center: Key,
    keys: impl Iterator<Item = &'a (i32, i32)>,
) -> [[u32; 4]; 32] {
    let mut mask = [[0u32; 4]; 32];
    for &(x, z) in keys {
        let k = IVec2::new(x, z) - center + IVec2::splat(32);
        if k.cmpge(IVec2::ZERO).all() && k.cmplt(IVec2::splat(64)).all() {
            let n = (k.y * 64 + k.x) as usize;
            mask[n / 128][(n / 32) % 4] |= 1 << (n % 32);
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::ivec2;
    fn home() -> Chart {
        Chart {
            seed: SEED,
            realm: Realm::Sound,
            edition: Edition::Channel,
            anchor: IVec2::ZERO,
        }
    }

    #[test]
    fn canopy_pigment_tracks_the_real_root_and_not_the_recast_anchor() {
        use crate::catalogue::Kind::{Blossom, Cap, Coral, Leaves, Needles, Starleaf};
        use crate::tiles::{Wash, tile};
        assert_eq!(std::mem::size_of::<Prism>(), 16);
        let mut species = std::collections::BTreeSet::new();
        for realm in [Realm::Sound, Realm::Hollow, Realm::Orchard] {
            for z in -19..=19 {
                for x in -18..=19 {
                    let chart = Chart { realm, ..home() };
                    let t = ivec2(x * 6, z * 6);
                    let q = bits(x, z, chart.realm.seed(chart.seed) ^ 147);
                    let p = t + ivec2((q % 5) as i32, ((q >> 5) % 5) as i32);
                    for wet in [0.31, 0.45, 0.73] {
                        let mut cells = Vec::new();
                        trees(chart, &mut cells, p, 1, 7, wet);
                        let Some(leaf) = cells.iter().find(|p| p.dye[3] & CLASS == LEAF) else {
                            continue;
                        };
                        let anchor = ivec2(-STEP, STEP);
                        let mut next = Vec::new();
                        trees(Chart { anchor, ..chart }, &mut next, p - anchor, 1, 7, wet);
                        assert_eq!(cells.len(), next.len());
                        for (a, b) in cells.iter().zip(next) {
                            assert_eq!((a.dye, a.skirt), (b.dye, b.skirt));
                            assert_eq!(a.local[0] as i32, b.local[0] as i32 + anchor.x);
                            assert_eq!(a.local[1] as i32, b.local[1] as i32 + anchor.y);
                        }
                        let k = match realm {
                            Realm::Sound if wet < 0.34 => Blossom,
                            Realm::Sound if wet < 0.60 && q % 7 < 3 => Leaves,
                            Realm::Sound => Needles,
                            Realm::Orchard if q % 4 == 1 => Blossom,
                            Realm::Orchard => Starleaf,
                            Realm::Hollow if q.is_multiple_of(4) => Coral,
                            Realm::Hollow => Cap,
                        };
                        species.insert(k as u8);
                        assert_eq!(
                            &leaf.dye[..3],
                            &Wash::column(p.x, p.y, SEED).colour(k, true)
                        );
                        assert_eq!(leaf.skirt[0] as u8, tile(k, true));
                        assert_eq!(leaf.skirt[1] as u8, tile(k, false));
                    }
                }
            }
        }
        assert_eq!(species.len(), 6);
    }

    #[test]
    fn shoulder_follows_the_real_terminals_on_both_sides_of_the_stride_cut() {
        use Kind::{Cap, Needles};
        let mut species = std::collections::BTreeSet::new();
        let mut rooted = 0;
        let mut absent = 0;
        let mut over_edge = 0;
        let mut branch_lengths = std::collections::BTreeSet::new();
        for realm in Realm::all() {
            let chart = Chart {
                realm,
                edition: Edition::Districts(None),
                ..home()
            };
            let mut cells = Vec::new();
            for a in -25..=24 {
                for b in -25..=24 {
                    let coarse = ivec2(a, b) * 4;
                    // Identical 4×4 area with an arbitrary much lower turf
                    // sample. Only the foot of the stem follows that floor.
                    let mut wide = Vec::new();
                    trees(chart, &mut wide, coarse, 4, 0, 0.);
                    let mut fine = Vec::new();
                    for d in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
                        trees(chart, &mut fine, coarse + d * 2, 2, 0, 1.);
                    }
                    let bag = |pieces: &[Prism]| {
                        let mut out: Vec<[u8; 16]> =
                            pieces.iter().copied().map(bytemuck::cast).collect();
                        out.sort_unstable();
                        out
                    };
                    assert_eq!(bag(&wide), bag(&fine));
                    let q = bits(a, b, realm.seed(SEED) ^ 147);
                    let p = ivec2(a * 6 + (q % 5) as i32, b * 6 + ((q >> 5) % 5) as i32);
                    // Any two roots are at least two cells apart in one
                    // axis, so a 2×2 square rooted here contains at most one.
                    cells.clear();
                    trees(chart, &mut cells, p, 2, 0, 1.);
                    let spec = grove_site(p.x, p.y, realm, SEED, chart.edition)
                        .and_then(|c| crown_spec(q, c.wet, realm).map(|(k, h)| (k, h, c.h + 1)));
                    let Some((kind, h, y)) = spec else {
                        assert!(cells.is_empty());
                        absent += 1;
                        continue;
                    };
                    let pos = |e: &Prism| ivec2(e.local[0] as i32, e.local[1] as i32);
                    assert_eq!(pos(&cells[0]), p);
                    assert!(cells.len() <= 11);
                    assert!(cells.iter().all(|e| e.local[2] < e.local[3]));
                    assert_eq!(
                        cells.iter().map(|e| e.local[3]).max(),
                        Some((y + h + 2) as i16)
                    );
                    assert_eq!(cells[0].local[2], 0);
                    species.insert(kind as u8);
                    rooted += 1;
                    for (i, d) in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y]
                        .into_iter()
                        .enumerate()
                    {
                        let reach = if matches!(kind, Needles | Cap) { 3 } else { 4 };
                        let tip = p + d * reach;
                        let expected = match kind {
                            Needles => (2..h - 2).any(|j| {
                                spray_radius(h, j) == 3 && leaf_sample(p, d * 3, y + h - j, 3, q)
                            }),
                            Cap => leaf_sample(p, d * 3, y + h, 3, q),
                            _ => leaf_sample(
                                p + d * 2,
                                d * 2,
                                y + h - 2 + ((q >> (3 * i)) % 3) as i32,
                                2,
                                q,
                            ),
                        };
                        let actual = cells.iter().filter(|e| e.dye[3] & CLASS == LEAF).any(|e| {
                            let delta = tip - pos(e);
                            delta.min_element() >= 0
                                && delta.max_element() < i32::from(e.dye[3] & 31)
                        });
                        assert_eq!(expected, actual);
                        if expected && key(tip.x, tip.y) != key(p.x, p.y) {
                            over_edge += 1
                        }
                        branch_lengths.insert((kind as u8, actual));
                    }
                }
            }
        }
        assert_eq!(species.len(), 6);
        assert_eq!(branch_lengths.len(), 12);
        assert!(rooted > 400 && absent > 400 && over_edge > 100);
    }

    fn identical(a: &Print, b: &Print) {
        assert_eq!(a.chart, b.chart);
        assert_eq!(a.cuts, b.cuts);
        assert_eq!(a.batches, b.batches);
        assert_eq!(a.columns.len(), b.columns.len());
        if let Some((i, (x, y))) = a
            .columns
            .iter()
            .zip(&b.columns)
            .enumerate()
            .find(|(_, (x, y))| x != y)
        {
            panic!("Wrong prism at {i}: {x:?} vs {y:?}, {:?}", a.chart);
        }
    }

    #[test]
    fn new_sector_cache_reprojects_every_prism_exactly_in_all_shores() {
        let cases = [
            (SEED, Realm::Sound, Edition::Districts(None), ivec2(0, 0)),
            (5194, Realm::Hollow, Edition::Coast(None), ivec2(-512, 448)),
            (
                1234,
                Realm::Orchard,
                Edition::Districts(None),
                ivec2(2048, -2048),
            ),
            (
                u32::MAX,
                Realm::Sound,
                Edition::Meridian(1),
                ivec2(16_776_640, -16_776_576),
            ),
        ];
        for (seed, realm, edition, anchor) in cases {
            let mut plate = Print::survey(Chart {
                seed,
                realm,
                edition,
                anchor,
            });
            for step in [ivec2(1, 0), ivec2(1, -1), ivec2(-2, 0), ivec2(0, 1)] {
                let next = Chart {
                    anchor: plate.chart.anchor + step * STEP,
                    ..plate.chart
                };
                let full = Print::survey(next);
                let mut copied = vec![];
                let mut eligible = 0;
                for y in -BANDS * 4..BANDS * 4 {
                    for x in -BANDS * 4..BANDS * 4 {
                        let corner = ivec2(x, y) * STEP;
                        if plate.transfer(corner, step * STEP, &mut copied) {
                            eligible += 1;
                        }
                    }
                }
                assert!(eligible > 2000, "{eligible} sectors");
                assert!(copied.len() > full.columns.len() / 3);
                let carried = Print::resurvey(next, Some(&plate));
                identical(&full, &carried);
                plate = carried;
            }
        }
    }
    #[test]
    fn recycled_survey_never_moves_a_landmark_between_unrelated_charts() {
        let first = Print::survey(home());
        for next in [
            Chart {
                seed: SEED + 1,
                ..home()
            },
            Chart {
                realm: Realm::Hollow,
                ..home()
            },
            Chart {
                edition: Edition::Districts(None),
                ..home()
            },
            Chart {
                anchor: ivec2(32_000_000, -32_000_000),
                ..home()
            },
        ] {
            assert!(!first.chart.carries(&next));
            identical(&Print::survey(next), &Print::resurvey(next, Some(&first)));
        }
        let dense = cut(ivec2(192, 0)).unwrap();
        let boundary = cut(ivec2(256, 64)).unwrap();
        let far = cut(ivec2(320, 0)).unwrap();
        assert_eq!((dense.stride, dense.crown), (4, Some(true)));
        assert_eq!((boundary.stride, boundary.crown), (4, None));
        assert_eq!((far.stride, far.crown), (4, Some(false)));
    }

    #[test]
    #[ignore = "explicit CPU recenter timing, Rayon 3-worker pool"]
    fn measure_recenter_work() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(3)
            .build()
            .unwrap();
        pool.install(|| {
            use std::time::Instant;
            let mut plate = Print::survey(Chart {
                edition: Edition::Districts(None),
                ..home()
            });
            for (i, d) in [
                ivec2(1, 0),
                ivec2(1, 1),
                ivec2(0, 1),
                ivec2(-1, 0),
                ivec2(-1, 1),
                ivec2(0, -1),
                ivec2(-1, -1),
                ivec2(1, -1),
            ]
            .into_iter()
            .cycle()
            .take(24)
            .enumerate()
            {
                let next = Chart {
                    anchor: plate.chart.anchor + d * STEP,
                    ..plate.chart
                };
                let measure = |old| {
                    let t = Instant::now();
                    let p = Print::resurvey(next, old);
                    (p, t.elapsed().as_secs_f64() * 1000.)
                };
                let ((all, a), (carry, b)) = if i % 2 == 0 {
                    (measure(None), measure(Some(&plate)))
                } else {
                    let v = measure(Some(&plate));
                    (measure(None), v)
                };
                identical(&all, &carry);
                let mut transferred = vec![];
                for y in -BANDS * 4..BANDS * 4 {
                    for x in -BANDS * 4..BANDS * 4 {
                        plate.transfer(ivec2(x, y) * STEP, d * STEP, &mut transferred);
                    }
                }
                println!(
                    "TURN {i} {} {} {:.4} {:.4} {} {} {}",
                    d.x,
                    d.y,
                    a,
                    b,
                    transferred.len(),
                    all.columns.len(),
                    all.columns.len() * 16 + all.cuts.len() * 4
                );
                plate = carry;
            }
        });
    }
    #[test]
    fn relief_columns_cover_the_hundredth_chunk_with_no_gaps_or_duplicates() {
        let map = Print::survey(home());
        assert_eq!(std::mem::size_of::<Prism>(), 16);
        assert!(map.columns.len() * 16 < 8 * 1024 * 1024);
        assert_eq!(
            map.batches.iter().map(|b| b.span.len()).sum::<usize>(),
            map.columns.len()
        );
        let half = REACH + APRON;
        let mut raster = vec![false; (half * half) as usize];
        let index = |x: i32, z: i32| {
            (((z + half).div_euclid(2) * half) + (x + half).div_euclid(2)) as usize
        };
        let mut widths = [false; 17];
        for p in &map.columns {
            let [x, z, lo, hi] = p.local.map(i32::from);
            assert!((BASE..=TOP).contains(&lo) && lo <= hi && hi <= TOP);
            let w = i32::from(p.dye[3] & 31);
            if p.dye[3] & CLASS == LEAF {
                // All four sides use local.z; two repeated skirt entries
                // now hold the two authored atlas layers, not Y values.
                let [cap, wall, north, south] = p.skirt;
                let k = crate::catalogue::ALL[wall as u8 as usize];
                assert!(matches!(
                    k,
                    Kind::Needles
                        | Kind::Leaves
                        | Kind::Blossom
                        | Kind::Cap
                        | Kind::Coral
                        | Kind::Starleaf
                ));
                assert_eq!(cap as u8, crate::tiles::tile(k, true));
                assert_eq!([i32::from(north), i32::from(south)], [lo, lo]);
                assert_eq!(w % 2, 1);
                continue;
            }
            assert!(
                p.skirt
                    .iter()
                    .all(|&y| i32::from(y) >= lo && i32::from(y) <= hi)
            );
            if w == 1 {
                continue;
            }
            assert!(matches!(w, 2 | 4 | 8 | 16));
            assert_eq!(x.rem_euclid(w) + z.rem_euclid(w), 0);
            widths[w as usize] = true;
            let plot = map.chart.sample(x + w / 2, z + w / 2);
            assert_eq!(hi, plot.top);
            assert_eq!(p.dye[3] & CLASS == WET, plot.material == Kind::Tide);
            assert_eq!(
                p.dye[3] & CLASS == TURF,
                matches!(plot.material, Kind::Turf | Kind::Sward)
            );
            if p.dye[3] & CLASS == TURF {
                assert_eq!(p.dye[0], crate::tiles::tile(plot.material, true));
                assert_eq!(p.dye[1], crate::tiles::tile(plot.material, false));
                assert!(p.dye[2] <= 90);
            }
            for dz in (0..w).step_by(2) {
                for dx in (0..w).step_by(2) {
                    let ix = index(x + dx, z + dz);
                    assert!(!raster[ix], "double coverage at {x},{z}");
                    raster[ix] = true;
                }
            }
        }
        assert!([2, 4, 8, 16].iter().all(|&w| widths[w]));
        // Include the full permitted drift while the next data set is in flight.
        for z in (-half..half).step_by(2) {
            for x in (-half..half).step_by(2) {
                if x * x + z * z <= (REACH + APRON - 4).pow(2) {
                    assert!(raster[index(x, z)], "no relief at {x},{z}");
                }
            }
        }
    }

    #[test]
    fn roof_is_separate_and_cloud_islands_keep_their_underside() {
        let mut chart = Chart {
            realm: Realm::Hollow,
            ..home()
        };
        let mut cells = Vec::new();
        sector(chart, ivec2(-STEP, 0), &mut cells);
        assert!(
            cells
                .iter()
                .any(|c| c.dye[3] & CLASS == CEILING && i32::from(c.local[3]) == TOP)
        );
        chart.realm = Realm::Orchard;
        cells.clear();
        sector(chart, ivec2(0, -STEP), &mut cells);
        assert!(
            cells
                .iter()
                .any(|c| i32::from(c.local[2]) > BASE && c.dye[3] & CLASS != LEAF)
        );
        assert!(
            cells
                .iter()
                .all(|c| !matches!(c.dye[3] & CLASS, WET | CEILING))
        );
        for v in cells.iter().filter(|v| v.dye[3] == 2) {
            let [x, z, lo, hi] = v.local.map(i32::from);
            let plot = chart.sample(x + 1, z + 1);
            assert_eq!((lo, hi), (plot.base, plot.top));
        }
    }

    #[test]
    fn only_a_full_sector_with_a_canopy_fringe_skips_submission() {
        let middle = ivec2(-32, 96);
        let center = ivec2(-6, 13);
        let k = middle / SIDE;
        let mut keys = vec![];
        for z in (k.y - 3)..(k.y + 3) {
            for x in (k.x - 3)..(k.x + 3) {
                keys.push((x, z));
            }
        }
        let bits = resident_bitmap(center, keys.iter());
        assert!(covered(middle, center, &bits));
        assert!(!covered(middle + ivec2(STEP, 0), center, &bits));
        assert!(!covered(ivec2(-1_444_960, 120_160), center, &bits));
        keys.pop();
        assert!(!covered(
            middle,
            center,
            &resident_bitmap(center, keys.iter())
        ));
    }
    #[test]
    fn neither_residency_nor_a_stale_atlas_leaks_across_warps() {
        let center = ivec2(124_999, -124_999);
        for x in [-32, -31, -1, 0, 1, 30, 31] {
            for z in [-32, -1, 0, 1, 31] {
                let key = (center.x + x, center.y + z);
                let keys = [key, (center.x + 32, center.y), (center.x, center.y - 33)];
                let flags = resident_bitmap(center, keys.iter());
                let n = ((z + 32) * 64 + x + 32) as usize;
                assert_eq!(
                    flags.iter().flatten().map(|v| v.count_ones()).sum::<u32>(),
                    1
                );
                assert_ne!(flags[n / 128][(n / 32) % 4] & (1 << (n % 32)), 0);
            }
        }
        let source = home();
        let other = Chart {
            anchor: center * SIDE,
            ..home()
        };
        assert!(!source.carries(&other));
        assert!(!source.carries(&Chart {
            seed: SEED + 1,
            ..home()
        }));
        assert!(!source.carries(&Chart {
            edition: Edition::Early,
            ..home()
        }));
        assert!(!source.carries(&Chart {
            realm: Realm::Orchard,
            ..home()
        }));
        assert!(source.carries(&Chart {
            anchor: ivec2(-64, 64),
            ..home()
        }));
        assert!(!source.carries(&Chart {
            anchor: ivec2(128, 128),
            ..home()
        }));
        for c in [
            other,
            Chart {
                anchor: -other.anchor,
                ..other
            },
        ] {
            let mut first = Vec::new();
            let mut next = Vec::new();
            sector(c, ivec2(-STEP, STEP), &mut first);
            sector(c, ivec2(-STEP, STEP), &mut next);
            assert!(!first.is_empty());
            assert_eq!(first, next);
        }
    }
}
