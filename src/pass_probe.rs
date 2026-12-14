//! Offscreen pass-cost probe. Compiled for tests only. Never enable timestamp
//! queries, force GPU readback, or change the device contract in player builds.
//! Tiled GPUs can overlap stages. Per-pass spans must not be added as wall time.
use super::*;
use anyhow::ensure;
use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
const N: usize = 8;
const STEP: u64 = QUERY_RESOLVE_BUFFER_ALIGNMENT;
const BYTES: u64 = N as u64 * STEP;
type Stages = [[u64; 2]; N];
thread_local! {
    static LOG: RefCell<Option<Vec<Stages>>>=const {RefCell::new(None)};
}
pub(super) fn required(adapter: &Adapter) -> Result<Features> {
    if LOG.with(|x| x.borrow().is_some()) {
        ensure!(
            adapter.features().contains(Features::TIMESTAMP_QUERY),
            "This adapter has no render-pass timestamps"
        );
        return Ok(Features::TIMESTAMP_QUERY);
    }
    Ok(Features::empty())
}
pub(super) struct Trace {
    query: QuerySet,
    resolve: Buffer,
    read: Buffer,
    active: Cell<u8>,
    ns: f64,
}
impl Trace {
    pub fn new(gpu: &Device, queue: &Queue) -> Option<Self> {
        if !gpu.features().contains(Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            gpu.create_buffer(&BufferDescriptor {
                label: Some("pass time probe"),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            query: gpu.create_query_set(&QuerySetDescriptor {
                label: Some("pass times"),
                ty: QueryType::Timestamp,
                count: (N * 2) as u32,
            }),
            resolve: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            read: buffer(BufferUsages::COPY_DST | BufferUsages::MAP_READ),
            active: Cell::new(0),
            ns: queue.get_timestamp_period() as f64,
        })
    }
    pub fn markers(&self, p: u32) -> RenderPassTimestampWrites<'_> {
        self.active.set(self.active.get() | (1 << p));
        RenderPassTimestampWrites {
            query_set: &self.query,
            beginning_of_pass_write_index: Some(2 * p),
            end_of_pass_write_index: Some(2 * p + 1),
        }
    }
    // Apple GPUs commonly support pass boundaries but not an arbitrary timestamp
    // inside one pass. Split only in this test, retaining the exact color/depth
    // targets and draw order. The extra store/load cost is diagnostic overhead.
    pub fn resume<'a>(
        &self,
        enc: &'a mut CommandEncoder,
        rgb: &TextureView,
        z: &TextureView,
        index: u32,
        label: &'static str,
    ) -> RenderPass<'a> {
        let mut attachment = depth(z).unwrap();
        attachment.depth_ops.as_mut().unwrap().load = LoadOp::Load;
        enc.begin_render_pass(&RenderPassDescriptor {
            label: Some(label),
            timestamp_writes: Some(self.markers(index)),
            color_attachments: &[colour(rgb, LoadOp::Load)],
            depth_stencil_attachment: Some(attachment),
            ..Default::default()
        })
    }
    pub fn resolve(&self, e: &mut CommandEncoder) {
        for i in 0..N as u32 {
            if self.active.get() & (1 << i) != 0 {
                e.resolve_query_set(
                    &self.query,
                    2 * i..2 * i + 2,
                    &self.resolve,
                    STEP * i as u64,
                );
            }
        }
        e.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, BYTES);
    }
    pub fn collect(&self, r: &Renderer) -> Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.read.slice(..).map_async(MapMode::Read, move |q| {
            let _ = tx.send(q);
        });
        r.wait()?;
        rx.recv()??;
        let mut row = [[0; 2]; N];
        let active = self.active.replace(0);
        {
            let view = self.read.slice(..).get_mapped_range()?;
            for (p, times) in row.iter_mut().enumerate() {
                if active & (1 << p) == 0 {
                    continue;
                }
                let at = p * STEP as usize;
                for (j, time) in times.iter_mut().enumerate() {
                    let offset = at + 8 * j;
                    let raw = u64::from_ne_bytes(view[offset..offset + 8].try_into()?);
                    *time = (raw as f64 * self.ns).round() as u64;
                }
            }
        }
        self.read.unmap();
        LOG.with(|x| x.borrow_mut().as_mut().expect("probe armed").push(row));
        Ok(())
    }
}
#[test]
#[ignore = "Set CAIRNCURRENT_PASS_DIR to a fresh folder. Instrumented timing is not wall time."]
fn costs_over_same_seams() -> Result<()> {
    let dir = std::path::PathBuf::from(
        std::env::var_os("CAIRNCURRENT_PASS_DIR").context("missing new output folder")?,
    );
    std::fs::create_dir(&dir)?;
    LOG.with(|x| *x.borrow_mut() = Some(Vec::new()));
    let run = crate::proof::traverse(&dir);
    let data = LOG.with(|x| x.borrow_mut().take().unwrap());
    run?;
    ensure!(
        data.len() == 1710,
        "unexpected flight length {}",
        data.len()
    );
    let mut tab = String::from("tick");
    let labels = [
        "shadow", "near", "water", "air", "grip", "present", "far", "sky",
    ];
    for name in labels {
        write!(tab, "\t{name}_begin_ns\t{name}_end_ns")?;
    }
    tab.push('\n');
    for (i, row) in data.iter().enumerate() {
        write!(tab, "{i}")?;
        for [start, end] in row {
            write!(tab, "\t{start}\t{end}")?;
        }
        tab.push('\n');
    }
    std::fs::write(dir.join("probe.tsv"), tab)?;
    for (i, label) in labels.iter().enumerate() {
        let mut spans: Vec<_> = data[360..1560]
            .iter()
            .filter_map(|line| {
                let [s, t] = line[i];
                (s != 0 && t > s).then(|| t - s)
            })
            .collect();
        spans.sort_unstable();
        let n = spans.len();
        if n > 0 {
            println!(
                "{label} {n} moving spans, median {} ns, p95 {} ns",
                spans[n / 2],
                spans[n * 95 / 100]
            );
        }
        if matches!(i, 1 | 5 | 6 | 7) {
            ensure!(n > 1120, "invalid timestamps for {label}");
        }
    }
    Ok(())
}
