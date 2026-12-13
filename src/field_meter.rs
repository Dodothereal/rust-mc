//! Fenced frame *service* on the very same no-grant journey as the film.
//! Never prewarm, capture, or read back image pixels in this mode. Record
//! resident chunks independently of mesh count and distant scenery. The
//! 30 Hz clock drives replay only: it is not measured display performance.
use crate::client::Client;
use std::{fmt::Write as _, time::Instant};

pub(super) struct Stream {
    boot: Instant,
    last: Instant,
    stamp: u64,
    pane: crate::sim::Pane,
    log: String,
}
impl Stream {
    pub fn new(boot: Instant, c: &Client) -> Self {
        Self {
            boot,
            last: Instant::now(),
            stamp: c.g.world.stamp,
            pane: c.g.pane,
            log: String::from(
                "frame\tprevious\tpane\tboot_ms\tevent_ms\tupdate_ms\tdraw_submit_ms\tqueue_wait_ms\ttotal_ms\tx\ty\tz\tchunk_x\tchunk_z\tdetail_radius\tloaded\tdetail_meshes\tdirty\tpending\tedited\tretained_3d\n",
            ),
        }
    }
    pub fn measure(
        &mut self,
        frame: usize,
        event: Instant,
        updated: Instant,
        submitted: Instant,
        done: Instant,
        c: &Client,
    ) {
        let w = &c.g.world;
        let p = c.g.player.p;
        let [boot, events, update, draw, wait, total] = [
            done - self.boot,
            event - self.last,
            updated - event,
            submitted - updated,
            done - submitted,
            done - self.last,
        ]
        .map(|d| d.as_secs_f64() * 1000.);
        let _ = writeln!(
            self.log,
            "{frame}\t{:?}\t{:?}\t{boot:.4}\t{events:.4}\t{update:.4}\t{draw:.4}\t{wait:.4}\t{total:.4}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.pane,
            c.g.pane,
            p.x,
            p.y,
            p.z,
            w.center.x,
            w.center.y,
            w.radius,
            w.chunks.len(),
            c.r.detail_mesh_count(),
            w.dirty.len(),
            c.r.pending_meshes(),
            self.stamp != w.stamp,
            c.r.retained_world
        );
        self.last = done;
        self.stamp = w.stamp;
        self.pane = c.g.pane;
    }
    pub fn write(&self, folder: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(folder.join("frames.tsv"), &self.log)
    }
}
