//! Fresh application process, synthetic on-disk shelf. Fenced rendering,
//! not a presented framerate. No live desktop or user's charts are touched.
use super::*;
use crate::{client::Client, sim::Pane};
use std::{
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use winit::keyboard::KeyCode::*;

pub(crate) fn launch_offset() -> Option<f64> {
    std::env::var("CAIRNCURRENT_START_NS")
        .ok()
        .and_then(|v| v.parse::<u128>().ok())
        .and_then(|start| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_nanos()
                .checked_sub(start)
        })
        .map(|ns| ns as f64 / 1e6)
}

pub(crate) fn study(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let first = Instant::now();
    let launch_ms = launch_offset();
    let out = PathBuf::from(args.next().context("Expected fresh study directory")?);
    let kind = args
        .next()
        .context("Expected comparison mode")?
        .into_string()
        .map_err(|_| anyhow::anyhow!("ASCII mode required"))?;
    let folded = match &*kind {
        "base" => false,
        "carry" => true,
        _ => bail!("Expected base/carry"),
    };
    let digit = match args.next() {
        Some(v) => v.to_string_lossy().parse::<usize>()?,
        None => 1,
    };
    anyhow::ensure!((1..=4).contains(&digit), "Try a shelf from 1 to 4");
    let seed = crate::chart_house::SEEDS[digit - 1];
    anyhow::ensure!(args.next().is_none(), "Extra arguments");
    std::fs::create_dir(&out)?;
    let edition = if folded {
        crate::chart_house::generation(SEED)
    } else {
        Edition::Channel
    };
    let mut c = Client::new(
        Renderer::configured(&Instance::default(), None, 1920, 1080, edition)?.0,
        Some(out.join("shelves")),
    );
    let ms = || first.elapsed().as_secs_f64() * 1000.;
    let init = ms();
    let title = c.r.picture();
    let world = c.r.picture();
    let play = c.r.picture();
    let title_view = title.create_view(&Default::default());
    let world_view = world.create_view(&Default::default());
    let play_view = play.create_view(&Default::default());
    c.draw(&title_view);
    c.r.wait()?;
    let menu = ms();
    let before = c.g.world.chunks[&glam::IVec2::ZERO].clone();
    if digit != 1 {
        let code = [Digit1, Digit2, Digit3, Digit4][digit - 1];
        c.physical_key(code, true);
        c.physical_key(code, false);
        c.update(1. / 60.);
    }
    anyhow::ensure!(c.g.shelf == digit - 1);
    let key = ms();
    c.physical_key(Enter, true);
    c.physical_key(Enter, false);
    c.update(1. / 60.);
    anyhow::ensure!(
        c.g.pane == Pane::Play
            && !c.g.creative
            && c.g.world.edition == crate::chart_house::generation(seed)
            && c.g.world.seed == seed
    );
    let accept = ms();
    c.draw(&world_view);
    c.r.wait()?;
    let drew = ms();
    let (batches, bytes) = c.r.vistas.receipt(&c.g.world).context("No first relief")?;
    let detailed = c.r.detail_mesh_count();
    let loaded = c.g.world.chunks.len();
    let reused = std::sync::Arc::ptr_eq(&before, &c.g.world.chunks[&glam::IVec2::ZERO]);
    anyhow::ensure!(reused == (digit == 1 && folded), "Unexpected title reuse");
    let start = c.g.player.p;
    let yaw = c.g.player.yaw;
    let edge = ms();
    c.physical_key(KeyW, true);
    c.g.look(48., -9.);
    c.update(1. / 60.);
    c.physical_key(KeyW, false);
    let at = ms();
    let delta = c.g.player.p - start;
    let moved = delta.x.hypot(delta.z);
    anyhow::ensure!(
        moved > 0. && yaw != c.g.player.yaw && c.g.pane == Pane::Play,
        "Movement must be real"
    );
    c.draw(&play_view);
    c.r.wait()?;
    let operated = ms();
    let mut frames = 2;
    let budget = crate::world::ring(c.g.world.center, c.g.world.radius).len();
    while c.r.detail_mesh_count() != budget
        || !c.g.world.dirty.is_empty()
        || c.r.pending_meshes() != 0
    {
        c.update(1. / 60.);
        c.draw(&title_view);
        c.r.wait()?;
        frames += 1;
        anyhow::ensure!(frames < 1200, "Stream did not settle");
    }
    let settle = ms();
    let a = c.r.pixels(&world)?;
    let b = c.r.pixels(&play)?;
    let changed = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(x, y)| x != y)
        .count();
    anyhow::ensure!(changed > 100_000);
    let result = serde_json::json!({
        "mode":kind,"gpu":c.r.gpu_name,"presented":false,"wire":"Client::physical_key+Game::look",
        "launch_offset_ms":launch_ms,"init_ms":init,"title_ms":menu,"accepted_ms":accept-key,
        "world_ms":drew-key,"move_cpu_ms":at-edge,"move_gpu_ms":operated-edge,"controlled_ms":operated-key,
        "launch_to_control_ms":launch_ms.map(|a|a+operated),"settle_ms":settle-key,"frames":frames,"seed":c.g.world.seed,
        "radius":c.g.world.radius, "quality":c.g.prefs.quality,"batches":batches,"bytes":bytes,
        "detail":detailed,"sim":loaded,"settled":budget,"shelf":digit,"reused":reused,"moved":moved,
        "yaw_delta":c.g.player.yaw-yaw,"changed":changed
    });
    png(&out.join("first.png"), 1920, 1080, &a)?;
    png(&out.join("controlled.png"), 1920, 1080, &b)?;
    let row = serde_json::to_string(&result)?;
    std::fs::write(out.join("study.json"), &row)?;
    println!("{row}");
    Ok(())
}
