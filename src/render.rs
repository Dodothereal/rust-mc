//! Native Metal / Vulkan / DX12 renderer. One renderer and exactly the same
//! pipelines serve both desktop presentation and the repeatable film runner.
#[path = "bearing.rs"]
mod bearing;
#[cfg(test)]
#[path = "delivery.rs"]
pub(crate) mod delivery;
#[cfg(test)]
#[path = "dry_room.rs"]
mod dry_room;
#[cfg(test)]
#[path = "pass_probe.rs"]
mod pass_probe;
#[path = "still.rs"]
mod still;
#[cfg(test)]
#[path = "still_trials.rs"]
mod still_trials;
#[cfg(test)]
#[path = "sunward.rs"]
mod sunward;
use crate::{
    mesh::{self, Geometry, Land, Vertex},
    terrain::*,
    tiles,
    world::World,
};
use anyhow::{Context, Result, bail};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use std::collections::BTreeMap;
use wgpu::{util::DeviceExt, *};

#[path = "first_response.rs"]
pub(crate) mod first_response;
#[path = "vistas.rs"]
mod vistas;
pub use vistas::VISTA_CHUNKS;

const COLOUR: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const MAP: u32 = 2048;

/// Shared by the hand shader and the projected hand-off envelope.
pub(crate) fn rig_lens(aspect: f32) -> Mat4 {
    Mat4::perspective_rh(58f32.to_radians(), aspect, 0.01, 8.)
}
#[derive(Clone, Copy)]
pub struct View {
    pub eye: Vec3,
    pub origin: Vec3,
    pub carry: Vec3,
    pub forward: Vec3,
    pub fov: f32,
    pub clock: f32,
    pub time: f32,
    pub water: f32,
    pub keel: [f32; 4],
    pub trail: [[f32; 4]; 12],
    pub lamp: [f32; 4],
    pub carried: [f32; 4],
    pub companion: [f32; 4],
    pub storm: f32,
    pub hurt: f32,
    pub passage: f32,
    pub quality: u8,
}
impl Default for View {
    fn default() -> Self {
        Self {
            eye: Vec3::new(0.5, 17.64, 5.5),
            origin: Vec3::ZERO,
            carry: Vec3::ZERO,
            forward: Vec3::new(-0.15, -0.05, -1.).normalize(),
            fov: 66.0,
            clock: 0.31,
            time: 0.,
            water: 0.,
            keel: [0.; 4],
            trail: [[0.; 4]; 12],
            lamp: [0.; 4],
            carried: [0.; 4],
            companion: [0.; 4],
            storm: 0.,
            hurt: 0.,
            passage: 0.,
            quality: 2,
        }
    }
}
impl View {
    pub fn local_eye(self) -> Vec3 {
        (self.eye - self.origin) + self.carry
    }
    pub fn slide(&mut self, delta: Vec3) {
        let local = self.local_eye() + delta;
        self.eye = self.origin + local;
        self.carry = local - (self.eye - self.origin);
    }
    pub fn cell(self, delta: Vec3) -> glam::IVec3 {
        self.origin.as_ivec3() + (self.local_eye() + delta).floor().as_ivec3()
    }
    // Spend the first fixed-size batch on surfaces in front of the
    // eye and their casters. Work in a nearby origin on far expeditions.
    fn landing_bias(self, w: &World) -> glam::Vec2 {
        let flat = |v: Vec3| glam::vec2(v.x, v.z);
        let direction = flat(self.forward);
        if direction.length_squared() < 0.04 || !direction.is_finite() {
            return glam::Vec2::ZERO;
        }
        let offset = (flat(self.local_eye())
            + (flat(self.origin) - w.center.as_vec2() * SIDE as f32))
            / SIDE as f32
            - glam::Vec2::splat(0.5);
        let sun = self.sun();
        let shade = if self.quality != 0 && w.realm != Realm::Hollow && sun.y > 0.015 {
            flat(sun).normalize_or_zero() * (flat(sun).length() / sun.y).min(1.)
        } else {
            glam::Vec2::ZERO
        };
        (direction.normalize() * 1.5 + offset + shade).clamp_length_max(3.)
    }
    pub fn projection(self, ratio: f32) -> Mat4 {
        Mat4::perspective_rh(
            self.fov.to_radians(),
            ratio,
            0.043,
            (VISTA_CHUNKS * SIDE + 384) as f32,
        ) * Mat4::look_to_rh(self.local_eye(), self.forward, Vec3::Y)
    }
    pub fn sun(self) -> Vec3 {
        let a = (self.clock - 0.25) * std::f32::consts::TAU;
        Vec3::new(-a.cos() * 0.46, a.sin(), -a.cos() * 0.8 - 0.17).normalize()
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    clip: [f32; 16],
    inv: [f32; 16],
    light: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    viewport: [f32; 4],
    weather: [f32; 4],
    keel: [f32; 4],
    trail: [[f32; 4]; 12],
    lamp: [f32; 4],
    carried: [f32; 4],
    rig: [f32; 16],
    region: [f32; 4],
    phase: [f32; 4],
    tide: [f32; 4],
    foam: [f32; 4],
    companion: [f32; 4],
    chart: [i32; 4],
    optics: [f32; 4],
    full: [[u32; 4]; 32],
}
struct GpuMesh {
    v: Buffer,
    format: IndexFormat,
    i: Buffer,
    count: u32,
}
impl GpuMesh {
    fn bind(device: &Device, m: &Geometry) -> Self {
        let v = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("quad vertices"),
            contents: bytemuck::cast_slice(&m.vertices),
            usage: BufferUsages::VERTEX,
        });
        // A patch is an independent draw, so its indices need only span
        // that patch. Keep the 32-bit fallback for very dense structures.
        let make = |bytes: &[u8]| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("quad indices"),
                contents: bytes,
                usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
            })
        };
        let (i, format) = if m.vertices.len() <= usize::from(u16::MAX) + 1 {
            let indices = m.indices.iter().map(|&i| i as u16).collect::<Vec<_>>();
            (make(bytemuck::cast_slice(&indices)), IndexFormat::Uint16)
        } else {
            (make(bytemuck::cast_slice(&m.indices)), IndexFormat::Uint32)
        };
        Self {
            v,
            i,
            format,
            count: m.indices.len() as u32,
        }
    }
    fn stream(device: &Device) -> Self {
        let mk = |usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some("dynamic rig"),
                size: 64 * 1024,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            v: mk(BufferUsages::VERTEX),
            i: mk(BufferUsages::INDEX),
            format: IndexFormat::Uint32,
            count: 0,
        }
    }
    fn upload(&mut self, device: &Device, queue: &Queue, m: &Geometry) {
        self.count = m.indices.len() as u32;
        if self.count == 0 {
            return;
        }
        let up = |b: &mut Buffer, data: &[u8]| {
            if b.size() < data.len() as u64 {
                *b = device.create_buffer(&BufferDescriptor {
                    label: Some("expanded stream"),
                    size: data.len().next_power_of_two() as u64,
                    usage: b.usage(),
                    mapped_at_creation: false,
                });
            }
            queue.write_buffer(b, 0, data);
        };
        up(&mut self.v, bytemuck::cast_slice(&m.vertices));
        up(&mut self.i, bytemuck::cast_slice(&m.indices));
    }
    fn draw(&self, pass: &mut RenderPass<'_>, instance: u32) {
        if self.count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.v.slice(..));
        pass.set_index_buffer(self.i.slice(..), self.format);
        pass.draw_indexed(0..self.count, 0, instance..instance + 1);
    }
}
struct Resident {
    ground: Option<GpuMesh>,
    bearing: bearing::Bearing,
    water: Option<GpuMesh>,
    glass: Option<GpuMesh>,
    center: Vec3,
    region: Vec3,
    extent: Vec3,
}
impl Resident {
    fn new(gpu: &Device, m: Land) -> Self {
        let height = (m.max - m.min).max(0) as f32 * 0.5;
        let extent = Vec3::new(8.5, height + 1., 8.5);
        let center = Vec3::new(
            (m.ck.x * SIDE + 8) as f32,
            m.min as f32 + height,
            (m.ck.y * SIDE + 8) as f32,
        );
        Self {
            ground: (!m.ground.indices.is_empty()).then(|| GpuMesh::bind(gpu, &m.ground)),
            bearing: bearing::Bearing::from(&m.ground),
            water: (!m.water.indices.is_empty()).then(|| GpuMesh::bind(gpu, &m.water)),
            glass: (!m.glass.indices.is_empty()).then(|| GpuMesh::bind(gpu, &m.glass)),
            center,
            region: crate::meridian::tile_origin(m.ck).as_vec3(),
            extent,
        }
    }
    // The base instance is a signed 9×9 patch offset, not a second
    // vertex stream. Index zero is reserved for camera-relative actors.
    fn instance(&self, origin: Vec3) -> u32 {
        let n = ((self.region - origin) / crate::meridian::INNER).as_ivec3();
        debug_assert!(n.x.abs() <= 4 && n.z.abs() <= 4);
        (1 + (n.x + 4) + (n.z + 4) * 9) as u32
    }
    fn visible(&self, planes: &[Vec4; 6], origin: Vec3) -> bool {
        planes.iter().all(|p| {
            p.dot((self.center - origin).extend(1.)) + p.truncate().abs().dot(self.extent) >= 0.
        })
    }
}
fn frustum(m: Mat4) -> [Vec4; 6] {
    let (x, y, z, w) = (m.row(0), m.row(1), m.row(2), m.row(3));
    [w + x, w - x, w + y, w - y, z, w - z]
}
struct Image {
    view: TextureView,
}
impl Image {
    fn new(
        device: &Device,
        w: u32,
        h: u32,
        format: TextureFormat,
        usage: TextureUsages,
        name: &str,
    ) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some(name),
            format,
            size: Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            view_formats: &[],
            usage: TextureUsages::RENDER_ATTACHMENT | usage,
        });
        let view = texture.create_view(&Default::default());
        Self { view }
    }
}
struct Screen {
    w: u32,
    h: u32,
    scene: Image,
    depth: Image,
    wet: Image,
    rig_depth: Image,
    water_bind: BindGroup,
    grade_bind: BindGroup,
    air: Image,
    air_bind: BindGroup,
}
fn entry<'a>(binding: u32, resource: BindingResource<'a>) -> BindGroupEntry<'a> {
    BindGroupEntry { binding, resource }
}
impl Screen {
    fn new(d: &Device, w: u32, h: u32, l: &BindGroupLayout, scatter: &BindGroupLayout) -> Self {
        let scene = Image::new(d, w, h, COLOUR, TextureUsages::TEXTURE_BINDING, "shore");
        let depth = Image::new(
            d,
            w,
            h,
            DEPTH,
            TextureUsages::TEXTURE_BINDING,
            "shore depth",
        );
        let wet = Image::new(d, w, h, COLOUR, TextureUsages::TEXTURE_BINDING, "tide");
        let rig_depth = Image::new(d, w, h, DEPTH, TextureUsages::empty(), "rig depth");
        let sampler = d.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let bind = |img: &Image| {
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("screen sources"),
                layout: l,
                entries: &[
                    entry(0, BindingResource::TextureView(&img.view)),
                    entry(1, BindingResource::TextureView(&depth.view)),
                    entry(2, BindingResource::Sampler(&sampler)),
                ],
            })
        };
        let water_bind = bind(&scene);
        let grade_bind = bind(&wet);
        let air = Image::new(
            d,
            w.div_ceil(3),
            h.div_ceil(3),
            COLOUR,
            TextureUsages::TEXTURE_BINDING,
            "sun paths",
        );
        let air_bind = d.create_bind_group(&BindGroupDescriptor {
            label: Some("sun paths"),
            layout: scatter,
            entries: &[entry(0, BindingResource::TextureView(&air.view))],
        });
        Self {
            w,
            h,
            scene,
            depth,
            wet,
            rig_depth,
            water_bind,
            grade_bind,
            air,
            air_bind,
        }
    }
}
struct Pipelines {
    shadow: RenderPipeline,
    sky: RenderPipeline,
    field: RenderPipeline,
    air: RenderPipeline,
    terrain: RenderPipeline,
    transfer: RenderPipeline,
    water: RenderPipeline,
    shower: RenderPipeline,
    glass: RenderPipeline,
    rig: RenderPipeline,
    grade: RenderPipeline,
}
impl Pipelines {
    fn new(d: &Device, format: TextureFormat, l: [&BindGroupLayout; 4]) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Cairncurrent"),
            #[cfg(not(test))]
            source: ShaderSource::Wgsl(include_str!("coast.wgsl").into()),
            #[cfg(test)]
            source: ShaderSource::Wgsl(dry_room::surface(include_str!("coast.wgsl"))),
        });
        let make = |vs: &str,
                    fs: &str,
                    n: usize,
                    colour: Option<TextureFormat>,
                    depth: bool,
                    cull: bool| {
            let layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some(fs),
                bind_group_layouts: &l[..n].iter().map(|l| Some(*l)).collect::<Vec<_>>(),
                immediate_size: 0,
            });
            let targets = colour.map(|format| {
                Some(ColorTargetState {
                    format,
                    blend: matches!(fs, "glazing" | "shower").then_some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })
            });
            let buffers = [Some(if vs == "relief" {
                vistas::Prism::LAYOUT
            } else {
                Vertex::LAYOUT
            })];
            let ds = DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(!matches!(fs, "sky" | "shower")),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: if fs == "shadow_cut" {
                    DepthBiasState {
                        constant: 2,
                        slope_scale: 1.75,
                        clamp: 0.,
                    }
                } else {
                    Default::default()
                },
            };
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers: if vs == "sheet" { &[] } else { &buffers },
                    compilation_options: Default::default(),
                },
                primitive: PrimitiveState {
                    cull_mode: cull.then_some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: depth.then_some(ds),
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: targets.as_slice(),
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            shadow: make("shadow_vs", "shadow_cut", 1, None, true, true),
            sky: make("sheet", "sky", 2, Some(COLOUR), true, false),
            terrain: make("vertex", "solid", 2, Some(COLOUR), true, true),
            field: make("relief", "distant", 1, Some(COLOUR), true, false),
            air: make("sheet", "scatter", 3, Some(COLOUR), false, false),
            transfer: make("sheet", "transfer", 3, Some(COLOUR), false, false),
            water: make("vertex", "sea", 3, Some(COLOUR), false, false),
            shower: make("vertex", "shower", 1, Some(COLOUR), true, false),
            glass: make("vertex", "glazing", 3, Some(COLOUR), false, true),
            rig: make("hand", "solid", 2, Some(COLOUR), true, true),
            grade: make("sheet", "grade", 4, Some(format), false, false),
        }
    }
}
pub struct Renderer {
    #[cfg(test)]
    trace: Option<pass_probe::Trace>,
    #[cfg(test)]
    reach: Option<delivery::Reach>,
    pub gpu: Device,
    pub queue: Queue,
    pub format: TextureFormat,
    pub ctx: egui::Context,
    gui: egui_wgpu::Renderer,
    screen: Screen,
    still: still::Still,
    pub(crate) retained_world: bool,
    layout: BindGroupLayout,
    scatter: BindGroupLayout,
    pub(crate) home: Edition,
    vistas: vistas::Vista,
    #[cfg(test)]
    mute_shafts: bool,
    #[cfg(test)]
    mute_carried: bool,
    #[cfg(test)]
    whole_patches: bool,
    face_order: Vec<u16>,
    #[cfg(test)]
    relief_cutoff: Option<f32>,
    pipes: Pipelines,
    ubo: Buffer,
    uniform: BindGroup,
    shadow: Image,
    light: BindGroup,
    patches: BTreeMap<(i32, i32), Resident>,
    horizon: crate::horizon::Horizon,
    actors: GpuMesh,
    drops: GpuMesh,
    shower: Geometry,
    /// A/B capture control. Never set in interactive play.
    pub(crate) withhold_drops: bool,
    hand: GpuMesh,
    epoch: u32,
    pub draw_calls: usize,
    pub triangles: usize,
    last_sun: Vec3,
    last_wind: f32,
    last_eye: Vec3,
    last_origin: Vec3,
    last_light: Mat4,
    pub gpu_name: String,
    pub native: [u32; 2],
}
fn binding(binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    }
}
fn tex_binding(depth: bool, layers: bool) -> BindingType {
    BindingType::Texture {
        multisampled: false,
        sample_type: if depth {
            TextureSampleType::Depth
        } else {
            TextureSampleType::Float { filterable: true }
        },
        view_dimension: if layers {
            TextureViewDimension::D2Array
        } else {
            TextureViewDimension::D2
        },
    }
}
fn colour(view: &TextureView, load: LoadOp<Color>) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load,
            store: StoreOp::Store,
        },
    })
}
fn depth(view: &TextureView) -> Option<RenderPassDepthStencilAttachment<'_>> {
    Some(RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(Operations {
            load: LoadOp::Clear(1.),
            store: StoreOp::Store,
        }),
        stencil_ops: None,
    })
}
impl Renderer {
    pub fn new(
        instance: &Instance,
        surface: Option<&Surface<'_>>,
        width: u32,
        height: u32,
    ) -> Result<(Self, Option<SurfaceConfiguration>)> {
        Self::configured(
            instance,
            surface,
            width,
            height,
            crate::chart_house::generation(SEED),
        )
    }
    fn configured(
        instance: &Instance,
        surface: Option<&Surface<'_>>,
        width: u32,
        height: u32,
        home: Edition,
    ) -> Result<(Self, Option<SurfaceConfiguration>)> {
        let vistas = vistas::Vista::opening(home);
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        }))
        .context("No suitable native graphics device")?;
        let information = adapter.get_info();
        let gpu_name = format!("{} · {:?}", information.name, information.backend);
        let (gpu, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            label: Some("Cairncurrent"),
            #[cfg(test)]
            required_features: pass_probe::required(&adapter)?,
            ..Default::default()
        }))?;
        let surface_cfg = if let Some(s) = surface {
            let mut cfg = s
                .get_default_config(&adapter, width, height)
                .context("No surface configuration")?;
            cfg.format = s
                .get_capabilities(&adapter)
                .formats
                .into_iter()
                .find(|f| !f.is_srgb())
                .context("Linear presentation target required")?;
            cfg.present_mode = PresentMode::AutoVsync;
            s.configure(&gpu, &cfg);
            Some(cfg)
        } else {
            None
        };
        let format = surface_cfg.as_ref().map_or(COLOUR, |c| c.format);
        let make_layout = |name, entries: &[BindGroupLayoutEntry]| {
            gpu.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some(name),
                entries,
            })
        };
        let l0 = make_layout(
            "field",
            &[
                binding(
                    0,
                    BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                binding(1, tex_binding(false, true)),
                binding(3, tex_binding(false, true)),
                binding(2, BindingType::Sampler(SamplerBindingType::Filtering)),
            ],
        );
        let l1 = make_layout(
            "sun",
            &[
                binding(0, tex_binding(true, false)),
                binding(1, BindingType::Sampler(SamplerBindingType::Comparison)),
            ],
        );
        let layout = make_layout(
            "screen",
            &[
                binding(0, tex_binding(false, false)),
                binding(1, tex_binding(true, false)),
                binding(2, BindingType::Sampler(SamplerBindingType::Filtering)),
            ],
        );
        let ubo = gpu.create_buffer(&BufferDescriptor {
            label: Some("Frame"),
            size: std::mem::size_of::<Frame>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (view, relief) = tiles::create_array(&gpu, &queue);
        let point = gpu.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniform = gpu.create_bind_group(&BindGroupDescriptor {
            label: Some("islands"),
            layout: &l0,
            entries: &[
                entry(0, ubo.as_entire_binding()),
                entry(1, BindingResource::TextureView(&view)),
                entry(3, BindingResource::TextureView(&relief)),
                entry(2, BindingResource::Sampler(&point)),
            ],
        });
        let shadow = Image::new(
            &gpu,
            MAP,
            MAP,
            DEPTH,
            TextureUsages::TEXTURE_BINDING,
            "sun shadows",
        );
        let cmp = gpu.create_sampler(&SamplerDescriptor {
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            compare: Some(CompareFunction::LessEqual),
            ..Default::default()
        });
        let light = gpu.create_bind_group(&BindGroupDescriptor {
            label: Some("shadow map"),
            layout: &l1,
            entries: &[
                entry(0, BindingResource::TextureView(&shadow.view)),
                entry(1, BindingResource::Sampler(&cmp)),
            ],
        });
        let scatter = make_layout("inscatter", &[binding(0, tex_binding(false, false))]);
        let pipes = Pipelines::new(&gpu, format, [&l0, &l1, &layout, &scatter]);
        let ctx = egui::Context::default();
        let gui = egui_wgpu::Renderer::new(&gpu, format, Default::default());
        let screen = Screen::new(&gpu, width, height, &layout, &scatter);
        let actors = GpuMesh::stream(&gpu);
        let hand = GpuMesh::stream(&gpu);
        let drops = GpuMesh::stream(&gpu);
        Ok((
            Self {
                #[cfg(test)]
                trace: pass_probe::Trace::new(&gpu, &queue),
                #[cfg(test)]
                reach: None,
                gpu,
                queue,
                format,
                ctx,
                gui,
                screen,
                still: Default::default(),
                retained_world: false,
                layout,
                scatter,
                home,
                vistas,
                #[cfg(test)]
                mute_shafts: false,
                #[cfg(test)]
                mute_carried: false,
                #[cfg(test)]
                whole_patches: false,
                face_order: Vec::new(),
                #[cfg(test)]
                relief_cutoff: None,
                pipes,
                ubo,
                uniform,
                shadow,
                light,
                patches: BTreeMap::new(),
                horizon: Default::default(),
                actors,
                hand,
                drops,
                shower: Geometry::default(),
                withhold_drops: false,
                epoch: u32::MAX,
                draw_calls: 0,
                triangles: 0,
                last_sun: Vec3::ZERO,
                last_wind: 0.,
                last_eye: Vec3::splat(1e9),
                last_origin: Vec3::ZERO,
                last_light: Mat4::IDENTITY,
                gpu_name,
                native: [width, height],
            },
            surface_cfg,
        ))
    }
    pub fn resize(&mut self, w: u32, h: u32, quality: u8) {
        self.native = [w, h];
        let cap = match quality {
            0 => 700.,
            1 => 960.,
            2 => 1440.,
            _ => 8192.,
        };
        let scale = (cap / h as f32).min(1.).min(8192. / w as f32);
        let (w, h) = (
            ((w as f32 * scale).round() as u32).max(1),
            ((h as f32 * scale).round() as u32).max(1),
        );
        if w != self.screen.w || h != self.screen.h {
            self.still.invalidate();
            self.screen = Screen::new(&self.gpu, w, h, &self.layout, &self.scatter);
        }
    }
    pub fn synchronize(&mut self, world: &mut World, all: bool) -> bool {
        self.survey_frame(world, all, glam::Vec2::ZERO)
    }
    fn survey_frame(&mut self, world: &mut World, all: bool, focus: glam::Vec2) -> bool {
        let fresh = world.epoch != self.epoch;
        if fresh || all || !world.removed.is_empty() {
            self.still.invalidate();
        }
        if fresh {
            self.patches.clear();
            self.epoch = world.epoch;
        }
        for k in world.removed.drain(..) {
            self.patches.remove(&(k.x, k.y));
        }
        if fresh || all {
            self.horizon.flush(world, fresh);
        }
        let mut near = fresh;
        if all {
            let keys = world.take_dirty(usize::MAX);
            // Bound temporary memory even on a full-radius film warm-up.
            for group in keys.chunks(32) {
                for land in mesh::bake_many(world, group) {
                    near |= self.install(land, world.center);
                }
            }
        } else {
            let covered = |k: Key| self.patches.contains_key(&(k.x, k.y));
            for land in self.horizon.stream_nearest(world, fresh, focus, covered) {
                near |= self.install(land, world.center);
            }
        }
        self.vistas.synchronize(world, &self.gpu, all);
        // A prewarm may consume all dirty chunk flags before the next draw.
        if near && all {
            self.last_sun = Vec3::ZERO;
        }
        near
    }
    fn install(&mut self, land: Land, center: Key) -> bool {
        // Even a new mesh at the same key can change a distant silhouette.
        // Never proxy this with the near-shadow bit or the resident count.
        self.still.invalidate();
        let k = land.ck;
        #[cfg(test)]
        let _bind = delivery::Span::new(k, "bind");
        self.patches
            .insert((k.x, k.y), Resident::new(&self.gpu, land));
        k.as_i64vec2().distance_squared(center.as_i64vec2()) < 30
    }
    pub fn detail_mesh_count(&self) -> usize {
        self.patches.len()
    }
    pub fn pending_meshes(&self) -> usize {
        self.horizon.outstanding()
    }
    pub fn picture(&self) -> Texture {
        self.gpu.create_texture(&TextureDescriptor {
            label: Some("film frame"),
            format: self.format,
            size: Extent3d {
                width: self.native[0],
                height: self.native[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            view_formats: &[],
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        })
    }
    // Even a layout-only frame can allocate the first page of the type
    // atlas. The next rendered frame may carry only a partial glyph patch.
    pub fn sync_atlas(&mut self, delta: &mut egui::TexturesDelta) {
        for (id, patches) in delta.set.drain() {
            for part in &patches {
                self.gui.update_texture(&self.gpu, &self.queue, id, part);
            }
        }
    }
    pub fn free_atlas(&mut self, delta: &mut egui::TexturesDelta) {
        for id in delta.free.drain() {
            self.gui.free_texture(&id);
        }
        debug_assert!(delta.is_empty());
    }
    pub fn draw(
        &mut self,
        target: &TextureView,
        world: &mut World,
        v: View,
        actors: &Geometry,
        hand: &Geometry,
        hud: egui::FullOutput,
    ) {
        self.compose(target, world, v, (actors, hand), hud, false);
    }
    pub(crate) fn compose(
        &mut self,
        target: &TextureView,
        world: &mut World,
        v: View,
        (actors, hand): (&Geometry, &Geometry),
        mut hud: egui::FullOutput,
        paused: bool,
    ) {
        self.sync_atlas(&mut hud.textures_delta);
        self.resize(self.native[0], self.native[1], v.quality);
        let focus = if world.epoch != self.epoch {
            v.landing_bias(world)
        } else {
            glam::Vec2::ZERO
        };
        let changes = self.survey_frame(world, false, focus);
        if self.withhold_drops {
            self.shower.clear()
        } else {
            crate::squall::shower(&mut self.shower, world, &v);
        }
        let s = &self.screen;
        let ratio = s.w as f32 / s.h as f32;
        let clip = v.projection(ratio);
        let sun = v.sun();
        let recast = v.quality > 0
            && (changes
                || self.last_sun.distance_squared(sun) > 0.000017
                || (v.quality >= 2 && (v.time - self.last_wind).abs() >= 0.104)
                || self.last_origin != v.origin
                || self.last_eye.distance_squared(v.eye) > 7.);
        if recast {
            // Snap the light-space axes, not world coordinates, so a moving
            // camera cannot drag sub-texel patterns through a canopy. Refresh
            // independently of walking when leaves are moving in the breeze.
            let right = Vec3::Y.cross(sun).normalize_or_zero();
            let up = sun.cross(right);
            let at = v.local_eye();
            let texel = 106. / MAP as f32;
            let snap = |v: Vec3| (at.dot(v) / texel).round() * texel - at.dot(v);
            let at = at + right * snap(right) + up * snap(up);
            self.last_wind = v.time;
            self.last_origin = v.origin;
            let from = at + sun * 118.;
            let ortho = Mat4::orthographic_rh(-53., 53., -53., 53., 1., 262.);
            self.last_light = ortho * Mat4::look_at_rh(from, at, Vec3::Y);
            self.last_sun = sun;
            self.last_eye = v.eye;
        }
        if v.quality == 0 {
            self.last_sun = Vec3::ZERO;
        }
        let fog = world.radius as f32 * SIDE as f32 * 0.94;
        let coverage = self.vistas.anchor() - glam::ivec2(v.origin.x as i32, v.origin.z as i32);
        let near = world.center - glam::ivec2(v.origin.x as i32, v.origin.z as i32) / SIDE;
        let shafts = v.quality > 0
            && sun.y > 0.015
            && world.realm != Realm::Hollow
            && v.water < 1.
            && v.storm < 1.;
        #[cfg(test)]
        let shafts = shafts && !self.mute_shafts;
        let carried = v.carried;
        #[cfg(test)]
        let carried = if self.mute_carried { [0.; 4] } else { carried };
        let (mut phase, tide, mut foam) = crate::meridian::cycles(v.origin);
        foam[3] = crate::meridian::breeze(&mut phase, v.time);
        let cutoff = vistas::REACH as f32;
        #[cfg(test)]
        let cutoff = self.relief_cutoff.unwrap_or(cutoff);
        let frame = Frame {
            clip: clip.to_cols_array(),
            inv: clip.inverse().to_cols_array(),
            light: self.last_light.to_cols_array(),
            eye: v.local_eye().extend(v.time).to_array(),
            region: v.origin.extend(crate::meridian::INNER).to_array(),
            phase,
            tide,
            foam,
            sun: sun.extend(world.realm as u8 as f32).to_array(),
            viewport: [s.w as f32, s.h as f32, fog * (1. - v.water * 0.82), v.water],
            weather: [v.storm, v.hurt, v.passage, v.quality as f32],
            keel: v.keel,
            trail: v.trail,
            lamp: v.lamp,
            carried,
            companion: v.companion,
            chart: [coverage.x, coverage.y, near.x, near.y],
            optics: [
                vistas::REACH as f32,
                if shafts { 1. } else { 0. },
                cutoff,
                WATER as f32 + 1.,
            ],
            full: vistas::resident_bitmap(world.center, self.patches.keys()),
            rig: rig_lens(ratio).to_cols_array(),
        };
        let mut enc = self.gpu.create_command_encoder(&Default::default());
        let eligible = paused && world.dirty.is_empty() && self.horizon.outstanding() == 0;
        if !eligible || recast {
            self.still.invalidate();
        }
        self.retained_world = eligible
            && self.still.matches_or_replace(
                &frame,
                world,
                self.native,
                [actors, hand, &self.shower],
            );
        if self.retained_world {
            return self.present(target, enc, hud);
        }
        self.drops.upload(&self.gpu, &self.queue, &self.shower);
        self.actors.upload(&self.gpu, &self.queue, actors);
        self.hand.upload(&self.gpu, &self.queue, hand);
        self.queue
            .write_buffer(&self.ubo, 0, bytemuck::bytes_of(&frame));
        self.draw_calls = 0;
        self.triangles = 0;
        let camera = frustum(clip);
        let lamp = frustum(self.last_light);
        let active = (0.0..=1.0).contains(&v.storm) && v.time.is_finite();
        #[cfg(test)]
        let active = active && !self.whole_patches;
        let shade = bearing::Bearing::hidden(self.last_sun, Vec3::ZERO, 0.005);
        let mut seen = Vec::new();
        let mut casters = Vec::new();
        for p in self.patches.values_mut() {
            let lit = v.quality > 0 && p.visible(&lamp, v.origin);
            let visible = p.visible(&camera, v.origin);
            if !(visible || lit && recast) {
                continue;
            }
            if let Some(ref mut ground) = p.ground {
                let hide = if !active {
                    0
                } else if visible {
                    let eye = v.local_eye() - (p.center - v.origin);
                    bearing::Bearing::hidden(eye, p.extent, 0.25)
                } else {
                    63
                };
                if visible {
                    p.bearing
                        .update(&self.queue, ground, hide, &mut self.face_order);
                }
                if recast && lit {
                    p.bearing.split(
                        &self.gpu,
                        &self.queue,
                        if active { shade } else { 0 },
                        &mut self.face_order,
                    );
                }
            }
            if visible {
                seen.push(&*p);
            }
            if lit && recast {
                casters.push(&*p);
            }
        }
        if recast {
            let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("sun occluders"),
                #[cfg(test)]
                timestamp_writes: self.trace.as_ref().map(|t| t.markers(0)),
                color_attachments: &[],
                depth_stencil_attachment: depth(&self.shadow.view),
                ..Default::default()
            });
            r.set_bind_group(0, &self.uniform, &[]);
            r.set_pipeline(&self.pipes.shadow);
            for patch in casters {
                if let Some(ref mesh) = patch.ground {
                    patch.bearing.shadow(mesh, &mut r, patch.instance(v.origin))
                }
            }
        }
        seen.sort_unstable_by(|a, b| {
            a.center
                .distance_squared(v.eye)
                .total_cmp(&b.center.distance_squared(v.eye))
        });
        {
            let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("terrain"),
                #[cfg(test)]
                occlusion_query_set: self.reach.as_ref().map(|t| &t.set),
                #[cfg(test)]
                timestamp_writes: self.trace.as_ref().map(|t| t.markers(1)),
                color_attachments: &[colour(&s.scene.view, LoadOp::Clear(Color::BLACK))],
                depth_stencil_attachment: depth(&s.depth.view),
                ..Default::default()
            });
            r.set_bind_group(0, &self.uniform, &[]);
            r.set_bind_group(1, &self.light, &[]);
            r.set_pipeline(&self.pipes.terrain);
            for p in &seen {
                if let Some(ref mesh) = p.ground {
                    #[cfg(test)]
                    if let Some(trace) = &mut self.reach {
                        trace.begin(&mut r, p.center);
                    }
                    mesh.draw(&mut r, p.instance(v.origin));
                    #[cfg(test)]
                    if self.reach.is_some() {
                        r.end_occlusion_query();
                    }
                    self.triangles += mesh.count as usize / 3;
                    self.draw_calls += 1;
                }
            }
            self.actors.draw(&mut r, 0);
            #[cfg(test)]
            if let Some(t) = self.trace.as_ref() {
                drop(r);
                r = t.resume(&mut enc, &s.scene.view, &s.depth.view, 6, "far survey");
                r.set_bind_group(0, &self.uniform, &[]);
                r.set_bind_group(1, &self.light, &[]);
            }
            r.set_pipeline(&self.pipes.field);
            let (calls, tris) = self.vistas.draw(&mut r, v, clip, world.center, &frame.full);
            self.draw_calls += calls;
            self.triangles += tris;
            #[cfg(test)]
            if let Some(t) = self.trace.as_ref() {
                drop(r);
                r = t.resume(&mut enc, &s.scene.view, &s.depth.view, 7, "sky");
                r.set_bind_group(0, &self.uniform, &[]);
            }
            r.set_pipeline(&self.pipes.sky);
            r.set_bind_group(1, &self.light, &[]);
            r.draw(0..3, 0..1);
            // Rain has already stopped at the first receiving surface.
            // Depth test streaks against the scene, without casting or
            // writing shadows; water and glass can see the result.
            if self.drops.count > 0 {
                r.set_pipeline(&self.pipes.shower);
                self.drops.draw(&mut r, 0);
                self.draw_calls += 1;
                self.triangles += self.drops.count as usize / 3;
            }
        }
        {
            let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("shallow water"),
                #[cfg(test)]
                timestamp_writes: self.trace.as_ref().map(|t| t.markers(2)),
                color_attachments: &[colour(&s.wet.view, LoadOp::Clear(Color::BLACK))],
                ..Default::default()
            });
            r.set_bind_group(0, &self.uniform, &[]);
            r.set_bind_group(1, &self.light, &[]);
            r.set_bind_group(2, &s.water_bind, &[]);
            // A transfer encoder between the opaque and refracting passes
            // creates a long scheduling bubble on some tiled devices. Put
            // those exact source texels into this same attachment instead.
            r.set_pipeline(&self.pipes.transfer);
            r.draw(0..3, 0..1);
            r.set_pipeline(&self.pipes.water);
            for p in seen.iter().rev() {
                if let Some(ref mesh) = p.water {
                    mesh.draw(&mut r, p.instance(v.origin));
                    self.draw_calls += 1;
                    self.triangles += mesh.count as usize / 3;
                }
            }
            r.set_pipeline(&self.pipes.glass);
            for p in seen.iter().rev() {
                if let Some(ref mesh) = p.glass {
                    mesh.draw(&mut r, p.instance(v.origin));
                    self.draw_calls += 1;
                    self.triangles += mesh.count as usize / 3;
                }
            }
        }
        if shafts {
            let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("shadow-clipped solar volume"),
                #[cfg(test)]
                timestamp_writes: self.trace.as_ref().map(|t| t.markers(3)),
                color_attachments: &[colour(&s.air.view, LoadOp::Clear(Color::BLACK))],
                ..Default::default()
            });
            r.set_bind_group(0, &self.uniform, &[]);
            r.set_bind_group(1, &self.light, &[]);
            r.set_bind_group(2, &s.water_bind, &[]);
            r.set_pipeline(&self.pipes.air);
            r.draw(0..3, 0..1);
        }
        if self.hand.count > 0 {
            let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("view rig"),
                #[cfg(test)]
                timestamp_writes: self.trace.as_ref().map(|t| t.markers(4)),
                color_attachments: &[colour(&s.wet.view, LoadOp::Load)],
                depth_stencil_attachment: depth(&s.rig_depth.view),
                ..Default::default()
            });
            r.set_bind_group(0, &self.uniform, &[]);
            r.set_bind_group(1, &self.light, &[]);
            r.set_pipeline(&self.pipes.rig);
            self.hand.draw(&mut r, 0);
        }
        self.present(target, enc, hud);
    }
    // Never cache a target, cursor, screen overlay, recipe or glyph. This is
    // also the only path which consumes egui's ordered set/free texture deltas.
    fn present(
        &mut self,
        target: &TextureView,
        mut enc: CommandEncoder,
        mut hud: egui::FullOutput,
    ) {
        let s = &self.screen;
        let desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: self.native,
            pixels_per_point: hud.pixels_per_point,
        };
        let jobs = self.ctx.tessellate(hud.shapes, hud.pixels_per_point);
        let extras = self
            .gui
            .update_buffers(&self.gpu, &self.queue, &mut enc, &jobs, &desc);
        {
            let mut r = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("presentation"),
                #[cfg(test)]
                timestamp_writes: self.trace.as_ref().map(|t| t.markers(5)),
                color_attachments: &[colour(target, LoadOp::Clear(Color::BLACK))],
                ..Default::default()
            });
            r.set_bind_group(0, &self.uniform, &[]);
            r.set_bind_group(1, &self.light, &[]);
            r.set_bind_group(2, &s.grade_bind, &[]);
            r.set_bind_group(3, &s.air_bind, &[]);
            r.set_pipeline(&self.pipes.grade);
            r.draw(0..3, 0..1);
            if !jobs.is_empty() {
                self.gui.render(&mut r.forget_lifetime(), &jobs, &desc);
            }
        }
        #[cfg(test)]
        if let Some(t) = &self.trace {
            t.resolve(&mut enc);
        }
        #[cfg(test)]
        if let Some(t) = &self.reach {
            t.resolve(&mut enc);
        }
        self.queue.submit(extras.into_iter().chain([enc.finish()]));
        #[cfg(test)]
        if let Some(t) = &self.trace {
            t.collect(self).expect("GPU pass readback");
        }
        self.free_atlas(&mut hud.textures_delta);
    }
    pub fn wait(&self) -> Result<()> {
        self.gpu.poll(PollType::wait_indefinitely())?;
        Ok(())
    }
    pub fn pixels(&self, texture: &Texture) -> Result<Vec<u8>> {
        let [w, h] = self.native;
        if texture.width() != w || texture.height() != h {
            bail!("frame size changed before readback")
        }
        let row = (w * 4).div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT) * COPY_BYTES_PER_ROW_ALIGNMENT;
        let buf = self.gpu.create_buffer(&BufferDescriptor {
            label: Some("capture"),
            size: row as u64 * h as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.gpu.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buf,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buf.slice(..).map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.wait()?;
        rx.recv()??;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        {
            let view = buf.slice(..).get_mapped_range()?;
            for row in view.chunks_exact(row as usize) {
                rgba.extend_from_slice(&row[..w as usize * 4]);
            }
        }
        buf.unmap();
        if self.format == TextureFormat::Bgra8Unorm {
            for px in rgba.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
        }
        Ok(rgba)
    }
}
pub fn png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut out = enc.write_header()?;
    out.write_image_data(rgba)?;
    out.finish()?;
    Ok(())
}
#[cfg(test)]
#[path = "vistas_tests.rs"]
mod vistas_tests;
