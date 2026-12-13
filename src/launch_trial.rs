//! A single real winit loop and a hidden app-local AppKit responder. Keys
//! travel through the same event path as play. No global taps or synthetic
//! camera movement, no user shelves, and no display presentation.
use super::*;
use std::path::PathBuf;
use winit::keyboard::KeyCode::{Enter, KeyW};

#[derive(Default)]
pub(super) struct Boot {
    directory: PathBuf,
    origin: Option<(Instant, Option<f64>)>,
    before: Option<wgpu::Texture>,
    moved: Option<wgpu::Texture>,
    title: f64,
    asked: f64,
    open: f64,
    world: f64,
    step: f64,
    answered: f64,
    finished: f64,
    physical: glam::Vec3,
    displacement: glam::Vec3,
    resident: usize,
}

impl Trial {
    pub(crate) fn opening(directory: PathBuf) -> Result<Self> {
        let start = Instant::now();
        let launch = crate::render::first_response::launch_offset();
        std::fs::create_dir(&directory).context("Expected fresh native input study folder")?;
        Ok(Self {
            boot: Some(Boot {
                directory,
                origin: Some((start, launch)),
                ..Default::default()
            }),
            ..Default::default()
        })
    }
    pub(crate) fn study_shelves(&self) -> Option<PathBuf> {
        self.boot.as_ref().map(|b| b.directory.join("shelves"))
    }
    pub(super) fn takeoff(&mut self, w: &Window, c: &mut Client, mut b: Boot) -> Result<bool> {
        let (start, launch) = b.origin.context("Missing native launch time")?;
        let ms = || start.elapsed().as_secs_f64() * 1000.;
        ensure!(
            !w.has_focus() && !w.is_visible().unwrap_or(false),
            "Native test must stay hidden"
        );
        let draw = |c: &mut Client| -> Result<wgpu::Texture> {
            let buffer = c.r.picture();
            c.draw(&buffer.create_view(&Default::default()));
            c.r.wait()?;
            Ok(buffer)
        };
        match self.phase {
            0 => {
                c.update(1. / 60.);
                ensure!(c.g.pane == Pane::Title && !c.g.available[0]);
                drop(draw(c)?);
                b.title = ms();
                b.asked = ms();
                self.tap(w, Enter)?;
            }
            1 => {
                c.update(1. / 60.);
                ensure!(self.count == 2 && !c.g.creative && c.g.pane == Pane::Play);
                b.open = ms();
                b.before = Some(draw(c)?);
                b.world = ms();
                b.resident = c.r.detail_mesh_count();
                b.physical = c.g.player.p;
                ensure!(b.resident >= 37 && c.g.pack.slots.iter().all(|s| s.empty()));
                b.step = ms();
                self.emit(w, KeyW, true)?;
            }
            2 => {
                ensure!(self.count == 3 && c.g.keys.has(KeyW));
                c.update(1. / 60.);
                b.answered = ms();
                b.displacement = c.g.player.p - b.physical;
                ensure!(
                    b.displacement.z < -0.001 && c.g.pane == Pane::Play,
                    "W did not move the boots"
                );
                b.moved = Some(draw(c)?);
                b.finished = ms();
                self.emit(w, KeyW, false)?;
            }
            3 => {
                ensure!(self.count == 4 && !c.g.keys.has(KeyW));
                let a = c.r.pixels(b.before.as_ref().context("No first frame")?)?;
                let z = c.r.pixels(b.moved.as_ref().context("No motion frame")?)?;
                let pixels = a
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(z.as_chunks::<4>().0)
                    .filter(|(x, y)| x != y)
                    .count();
                ensure!(pixels > 100, "No visible movement");
                let [width, height] = c.r.native;
                for (name, data) in [("arrival", &a), ("walking", &z)] {
                    crate::render::png(
                        &b.directory.join(format!("{name}.png")),
                        width,
                        height,
                        data,
                    )?;
                }
                let row = serde_json::json!({
                    "gpu":c.r.gpu_name, "width":width,"height":height,
                    "seed":c.g.world.seed,"resident":b.resident,"quality":c.g.prefs.quality,
                    "wire":"AppKit local responder > winit > physical keys","events":self.count,
                    "presented":false,"grabbed":false,"audio":false,
                    "launch_offset_ms":launch,"title_ms":b.title,"accept_ms":b.open-b.asked,
                    "world_ms":b.world-b.asked,"movement_ms":b.answered-b.step,"movement_gpu_ms":b.finished-b.step,
                    "controlled_ms":b.finished-b.asked,"launch_to_control_ms":launch.map(|a|a+b.finished),
                    "movement":b.displacement.to_array(),"changed":pixels
                });
                println!("{row}");
                std::fs::write(
                    b.directory.join("first-input.json"),
                    serde_json::to_vec_pretty(&row)?,
                )?;
                return Ok(true);
            }
            _ => bail!("Native launch study overrun"),
        }
        self.phase += 1;
        self.boot = Some(b);
        Ok(false)
    }
}
