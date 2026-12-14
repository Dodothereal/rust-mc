//! Opt-in offline diagnostic. The application contains neither these clocks
//! nor the extra occlusion queries. Demand, CPU production, GPU allocation,
//! draw submission and at least one passing opaque sample are different events.
//! Passing depth is not a displayed pixel: actors or later layers may cover it.
use super::*;
use anyhow::ensure;
use std::fmt::Write as _;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicI32, Ordering::Relaxed},
};
use std::time::Instant;

static ENABLED: AtomicBool = AtomicBool::new(false);
static STEP: AtomicI32 = AtomicI32::new(-1);
struct Event {
    t: Instant,
    i: i32,
    k: Key,
    name: &'static str,
    us: f64,
}
static LOG: Mutex<Vec<Event>> = Mutex::new(Vec::new());
pub(crate) fn tag(k: Key, name: &'static str) {
    if ENABLED.load(Relaxed) {
        record(k, name, 0.);
    }
}
fn record(k: Key, name: &'static str, us: f64) {
    let t = Instant::now();
    let i = STEP.load(Relaxed);
    LOG.lock().unwrap().push(Event { t, i, k, name, us });
}
pub(crate) struct Span(Option<(Instant, Key, &'static str)>);
impl Span {
    pub(crate) fn new(k: Key, name: &'static str) -> Self {
        Self(ENABLED.load(Relaxed).then(|| (Instant::now(), k, name)))
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        if let Some((t, k, n)) = self.0 {
            record(k, n, t.elapsed().as_secs_f64() * 1e6);
        }
    }
}

const CAP: u32 = 2048;
pub(super) struct Reach {
    pub(super) set: QuerySet,
    keys: Vec<Key>,
    copy: Buffer,
    read: Buffer,
}
impl Reach {
    fn new(gpu: &Device) -> Self {
        let buffer = |usage| {
            gpu.create_buffer(&BufferDescriptor {
                label: Some("terrain visibility check"),
                size: u64::from(CAP) * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: gpu.create_query_set(&QuerySetDescriptor {
                label: Some("depth test of installed opaque patches"),
                ty: QueryType::Occlusion,
                count: CAP,
            }),
            keys: Vec::with_capacity(CAP as usize),
            copy: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            read: buffer(BufferUsages::COPY_DST | BufferUsages::MAP_READ),
        }
    }
    pub(super) fn begin(&mut self, pass: &mut RenderPass<'_>, center: Vec3) {
        let key = Key::new(
            (center.x / SIDE as f32).floor() as i32,
            (center.z / SIDE as f32).floor() as i32,
        );
        assert!(self.keys.len() < CAP as usize);
        tag(key, "submit");
        pass.begin_occlusion_query(self.keys.len() as u32);
        self.keys.push(key);
    }
    pub(super) fn resolve(&self, e: &mut CommandEncoder) {
        let n = self.keys.len() as u32;
        if n > 0 {
            e.resolve_query_set(&self.set, 0..n, &self.copy, 0);
            e.copy_buffer_to_buffer(&self.copy, 0, &self.read, 0, u64::from(n) * 8);
        }
    }
    fn collect(&mut self, gpu: &Device) -> Result<usize> {
        let mut visible = 0;
        if !self.keys.is_empty() {
            let (tx, rx) = std::sync::mpsc::channel();
            let buf = self.read.slice(..self.keys.len() as u64 * 8);
            buf.map_async(MapMode::Read, move |q| {
                let _ = tx.send(q);
            });
            gpu.poll(PollType::wait_indefinitely())?;
            rx.recv()??;
            {
                let found = buf.get_mapped_range()?;
                for (k, v) in self.keys.drain(..).zip(found.as_chunks::<8>().0) {
                    if u64::from_ne_bytes(*v) != 0 {
                        tag(k, "depth");
                        visible += 1;
                    }
                }
            }
            self.read.unmap();
        }
        Ok(visible)
    }
}

struct Arm;
impl Drop for Arm {
    fn drop(&mut self) {
        ENABLED.store(false, Relaxed);
    }
}
#[test]
#[ignore = "Set CAIRNCURRENT_DELIVERY_DIR to a fresh folder. CPU clocks and depth checks are not FPS."]
fn demand_to_depth_across_seams() -> Result<()> {
    let dir = std::path::PathBuf::from(
        std::env::var_os("CAIRNCURRENT_DELIVERY_DIR").context("missing output folder")?,
    );
    std::fs::create_dir(&dir)?;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    ensure!(
        rayon::current_num_threads() == 3,
        "Use an isolated test process with the application's three terrain workers"
    );
    let _armed = Arm;
    let start = Instant::now();
    ENABLED.store(true, Relaxed);
    let mut c = crate::proof::memory(1920, 1080)?;
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    c.r.reach = Some(Reach::new(&c.r.gpu));
    let mut previous = None;
    let mut needed = std::collections::BTreeSet::<(i32, i32)>::new();
    let mut tab = String::from(
        "step\tstart_us\tupdate_us\tencode_us\tdone_us\tqgen\tinflight\tready\tdirty\tbaking\tresident\tdemand\tmissing\tdepth\tcx\tcz\n",
    );
    let mut crossings = 0;
    let mut visible = 0;
    for tick in 0..1710 {
        STEP.store(tick as i32, Relaxed);
        let begin = Instant::now();
        crate::proof::traverse_step(&mut c, tick)?;
        let updated = Instant::now();
        let w = &c.g.world;
        if previous != Some(w.center) {
            if previous.is_some() {
                crossings += 1
            }
            previous = Some(w.center);
            let now = crate::world::ring(w.center, w.radius)
                .into_iter()
                .map(|k| (k.x, k.y))
                .collect::<std::collections::BTreeSet<_>>();
            for &(x, z) in now.difference(&needed) {
                let k = Key::new(x, z);
                let name = if c.r.patches.contains_key(&(x, z)) {
                    "inherited"
                } else {
                    "demand"
                };
                LOG.lock().unwrap().push(Event {
                    t: begin,
                    i: tick as i32,
                    k,
                    name,
                    us: 0.,
                });
            }
            needed = now;
        }
        c.draw(&view);
        let encoded = Instant::now();
        ensure!(
            c.r.vistas.receipt(&c.g.world).is_some(),
            "uncovered horizon at {tick}"
        );
        let hits = c.r.reach.as_mut().unwrap().collect(&c.r.gpu)?;
        visible += hits;
        c.r.wait()?;
        let done = Instant::now();
        let time = |t: Instant| t.duration_since(start).as_secs_f64() * 1e6;
        let w = &c.g.world;
        let (queued, generating) = w.delivery_backlog();
        let missing = needed
            .iter()
            .filter(|k| !c.r.patches.contains_key(k))
            .count();
        let ready = w.chunks.len();
        let dirty = w.dirty.len();
        let baking = c.r.pending_meshes();
        let resident = c.r.patches.len();
        writeln!(
            tab,
            "{tick}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{queued}\t{generating}\t{ready}\t{dirty}\t{baking}\t{resident}\t{}\t{missing}\t{hits}\t{}\t{}",
            time(begin),
            time(updated),
            time(encoded),
            time(done),
            needed.len(),
            w.center.x,
            w.center.y
        )?;
    }
    ENABLED.store(false, Relaxed);
    ensure!(
        crossings == 34
            && visible > 0
            && c.r.pending_meshes() == 0
            && c.g.world.dirty.is_empty()
            && c.g.world.delivery_backlog() == (0, 0)
    );
    let mut marks = std::mem::take(&mut *LOG.lock().unwrap());
    marks.sort_by_key(|e| e.t);
    let mut events = String::from("step\tt_us\tx\tz\tevent\tcpu_us\n");
    for e in marks {
        writeln!(
            events,
            "{}\t{:.1}\t{}\t{}\t{}\t{:.1}",
            e.i,
            e.t.duration_since(start).as_secs_f64() * 1e6,
            e.k.x,
            e.k.y,
            e.name,
            e.us
        )?;
    }
    std::fs::write(dir.join("delivery.tsv"), tab)?;
    std::fs::write(dir.join("events.tsv"), events)?;
    println!(
        "fixed 1710-frame route, {crossings} seams, {visible} patches passing depth (occlusion query; not display time)"
    );
    Ok(())
}

/// Fixed 97-patch lobby and full mesh input on each of three shores. Excludes
/// GPU allocation, fencing, camera sorting and image output. Byte digests are
/// for equality within a matched compiler/target only; never used by the game.
#[test]
#[ignore = "Set CAIRNCURRENT_KERNEL_DIR to a fresh folder; offline terrain profiler"]
fn equal_labour_on_the_three_shores() -> Result<()> {
    use std::hash::{DefaultHasher, Hasher};
    let d = std::path::PathBuf::from(
        std::env::var_os("CAIRNCURRENT_KERNEL_DIR").context("missing output folder")?,
    );
    std::fs::create_dir(&d)?;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    ensure!(
        rayon::current_num_threads() == 3,
        "Use an isolated process with the application's three terrain workers"
    );
    let keys = crate::world::ring(Key::ZERO, 5);
    ensure!(keys.len() == 97);
    let mut measurements = String::from("step\trealm\tseed\tgen_us\tmesh_us\ttriangles\tdigest\n");
    let mut outputs = std::collections::BTreeMap::new();
    for step in 0..7 {
        for (seed, realm) in [
            (64010, Realm::Sound),
            (199697, Realm::Sound),
            (64010, Realm::Hollow),
            (64010, Realm::Orchard),
        ] {
            let now = Instant::now();
            let w = World::charted(
                seed,
                realm,
                Key::ZERO,
                10,
                Default::default(),
                crate::chart_house::generation(seed),
            );
            let data = Instant::now();
            let meshes = mesh::bake_many(&w, &keys);
            let done = Instant::now();
            ensure!(meshes.len() == keys.len());
            let mut digest = DefaultHasher::new();
            let mut count = 0;
            for (m, k) in meshes.iter().zip(&keys) {
                ensure!(m.ck == *k);
                digest.write_i32(m.min);
                digest.write_i32(m.max);
                for g in [&m.ground, &m.water, &m.glass] {
                    digest.write_usize(g.vertices.len());
                    digest.write(bytemuck::cast_slice(&g.vertices));
                    digest.write_usize(g.indices.len());
                    digest.write(bytemuck::cast_slice(&g.indices));
                    count += g.indices.len() / 3;
                }
            }
            let hash = digest.finish();
            let prior = outputs.entry((seed, realm as u8)).or_insert(hash);
            ensure!(hash == *prior);
            writeln!(
                measurements,
                "{step}\t{realm:?}\t{seed}\t{}\t{}\t{count}\t{hash:016x}",
                data.duration_since(now).as_micros(),
                done.duration_since(data).as_micros()
            )?;
        }
    }
    std::fs::write(d.join("kernel.tsv"), measurements)?;
    Ok(())
}
