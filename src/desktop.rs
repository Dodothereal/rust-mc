//! Physical devices and surface lifetime. The window smoke check does not
//! focus a visible window, lock the pointer or open the user's save folder.
use crate::{
    client::Client,
    render::Renderer,
    save,
    sim::{Action, Pane},
};
use anyhow::{Context, Result, bail};
use std::{
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wgpu::{CurrentSurfaceTexture, Instance, Surface, SurfaceConfiguration};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{DeviceEvent, DeviceId, MouseScrollDelta, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, CursorIcon, Fullscreen, Window, WindowId},
};

struct Desktop {
    window: Arc<Window>,
    instance: Instance,
    surface: Surface<'static>,
    cfg: SurfaceConfiguration,
    client: Client,
    audio: Option<crate::audio::Output>,
    last: Instant,
    focus: bool,
    occluded: bool,
    minimized: bool,
    grab: bool,
    mouse: bool,
    last_position: Option<[f32; 2]>,
    last_frame: Instant,
    save_frame: bool,
    smoke: bool,
}
impl Desktop {
    fn new(
        queue: &ActiveEventLoop,
        smoke: bool,
        present: bool,
        study: Option<std::path::PathBuf>,
    ) -> Result<Self> {
        let attr = Window::default_attributes()
            .with_title(format!("Rust MC  ·  {}", crate::playtest()))
            .with_inner_size(if smoke {
                LogicalSize::new(640., 380.)
            } else {
                LogicalSize::new(1280., 760.)
            })
            .with_min_inner_size(LogicalSize::new(600., 350.))
            .with_window_icon(
                winit::window::Icon::from_rgba(crate::icon::raster(128), 128, 128).ok(),
            )
            .with_visible(!smoke || present)
            .with_active(!smoke);
        let attr = if study.is_some() {
            attr.with_inner_size(PhysicalSize::new(1920u32, 1080u32))
        } else {
            attr
        };
        let window = Arc::new(queue.create_window(attr).context("Create native window")?);
        let size = window.inner_size();
        let instance = Instance::default();
        let surface = instance.create_surface(window.clone())?;
        let (r, cfg) = Renderer::new(
            &instance,
            Some(&surface),
            size.width.max(1),
            size.height.max(1),
        )?;
        let cfg = cfg.context("No screen")?;
        println!(
            "Rust MC {} · {} · {} × {}",
            env!("CARGO_PKG_VERSION"),
            r.gpu_name,
            cfg.width,
            cfg.height
        );
        let client = Client::new(
            r,
            if smoke {
                study
            } else {
                Some(save::default_folder()?)
            },
        );
        let audio = if smoke || std::env::var_os("CAIRNCURRENT_SILENT").is_some() {
            None
        } else {
            crate::audio::Output::open()
        };
        let focus = window.has_focus();
        let now = Instant::now();
        Ok(Self {
            window,
            instance,
            surface,
            cfg,
            client,
            audio,
            last: now,
            focus,
            occluded: false,
            minimized: false,
            grab: false,
            mouse: false,
            last_position: None,
            last_frame: now,
            save_frame: false,
            smoke,
        })
    }
    fn cursor(&mut self) {
        if self.smoke {
            return;
        }
        let play =
            self.client.g.pane == Pane::Play && self.focus && !self.occluded && !self.minimized;
        if play != self.grab {
            self.grab = play;
            self.last_position = None;
            if play {
                self.mouse = self.window.set_cursor_grab(CursorGrabMode::Locked).is_ok();
                if !self.mouse {
                    let _ = self.window.set_cursor_grab(CursorGrabMode::Confined);
                    self.client
                        .g
                        .tip("Pointer lock unavailable. Use the arrow keys to look around.");
                }
            } else {
                let _ = self.window.set_cursor_grab(CursorGrabMode::None);
                self.mouse = false;
            }
            self.window.set_cursor_visible(!play || !self.mouse);
        }
        if !self.grab {
            self.window
                .set_cursor(if self.client.g.hover == Action::None {
                    CursorIcon::Default
                } else {
                    CursorIcon::Pointer
                });
        }
    }
    fn blur(&mut self) {
        if let Some(audio) = &self.audio {
            audio.quiet();
        }
        self.client.g.pause();
        self.client.g.keys = Default::default();
        self.client.clear_scroll();
        self.client.g.brush = None;
        if self.client.g.pending_save {
            self.client.update(0.);
        }
        self.cursor();
    }
    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.minimized = size.width == 0 || size.height == 0;
        if self.minimized {
            self.blur();
            return;
        }
        let limit = self.client.r.gpu.limits().max_texture_dimension_2d;
        self.cfg.width = size.width.min(limit);
        self.cfg.height = size.height.min(limit);
        self.surface.configure(&self.client.r.gpu, &self.cfg);
        self.client
            .r
            .resize(self.cfg.width, self.cfg.height, self.client.g.prefs.quality);
    }
    fn typed_key(&mut self, c: KeyCode, down: bool, text: Option<&str>) {
        if down && self.client.g.desk_typing(text) {
            return;
        }
        if down
            && self.client.g.pane == Pane::Atlas
            && self.client.g.atlas.editing
            && let Some(s) = text
            && s.chars().any(|ch| ch.is_ascii_graphic() || ch == ' ')
        {
            self.client.g.type_query(s);
        } else {
            self.key(c, down);
        }
    }
    fn key(&mut self, c: KeyCode, down: bool) {
        if c == KeyCode::F11 && down {
            let mode = self
                .window
                .fullscreen()
                .is_none()
                .then_some(Fullscreen::Borderless(None));
            self.window.set_fullscreen(mode);
        } else if c == KeyCode::F12 && down {
            self.save_frame = true;
        } else {
            self.client.physical_key(c, down);
        }
    }
    fn save_still(&mut self) {
        let Ok(dir) = save::pictures() else {
            self.client.g.tip("Could not open the Pictures folder.");
            self.save_frame = false;
            return;
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let file = dir.join(format!("cairncurrent-{stamp}.png"));
        let output = std::fs::create_dir_all(&dir)
            .map_err(anyhow::Error::from)
            .and_then(|_| self.client.still(&file));
        match output {
            Ok(()) => {
                self.client
                    .g
                    .tip("Photograph saved to Cairncurrent / Pictures");
                println!("{}", file.display());
            }
            Err(e) => {
                self.client.g.tip("Could not save photograph.");
                eprintln!("{e:#}");
            }
        }
        self.save_frame = false;
    }
    fn frame(&mut self, step: Option<f32>) -> Result<bool> {
        if self.minimized || self.occluded {
            return Ok(false);
        }
        let now = Instant::now();
        let dt = step.unwrap_or_else(|| now.duration_since(self.last).as_secs_f32());
        self.last = now;
        if self.client.g.pane == Pane::Play {
            use KeyCode::*;
            let dir =
                |a, b| f32::from(self.client.g.keys.has(a)) - f32::from(self.client.g.keys.has(b));
            let x = dir(ArrowRight, ArrowLeft);
            let y = dir(ArrowDown, ArrowUp);
            if x != 0. || y != 0. {
                self.client
                    .g
                    .look(x * 620. * dt.min(0.1), y * 460. * dt.min(0.1));
            }
        }
        self.client.update(dt);
        self.cursor();
        if self.save_frame && !self.smoke {
            self.save_still();
        }
        let frame = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(f) | CurrentSurfaceTexture::Suboptimal(f) => f,
            CurrentSurfaceTexture::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.resize(self.window.inner_size());
                return Ok(false);
            }
            CurrentSurfaceTexture::Outdated => {
                self.resize(self.window.inner_size());
                return Ok(false);
            }
            CurrentSurfaceTexture::Occluded | CurrentSurfaceTexture::Timeout => return Ok(false),
            CurrentSurfaceTexture::Validation => bail!("Cannot present surface"),
        };
        let view = frame.texture.create_view(&Default::default());
        if let Some(audio) = &self.audio {
            if self.focus {
                audio.push(&self.client.g);
            } else {
                audio.quiet();
            }
        }
        self.client.draw(&view);
        self.window.pre_present_notify();
        self.client.r.queue.present(frame);
        let now = Instant::now();
        let ms = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        if ms > 0.001 {
            let f = &mut self.client.journal.fps;
            *f = if *f <= 1. {
                1. / ms
            } else {
                *f * 0.93 + 0.07 / ms
            };
        }
        Ok(true)
    }
    fn run_smoke(&mut self) -> Result<()> {
        use KeyCode::*;
        let mut count = 0;
        for (key, expected) in [
            (None, Pane::Title),
            (Some(Enter), Pane::Play),
            (Some(KeyW), Pane::Play),
            (Some(KeyE), Pane::Pack),
            (Some(KeyE), Pane::Play),
            (Some(KeyG), Pane::Journal),
            (Some(Escape), Pane::Play),
            (Some(Escape), Pane::Pause),
        ] {
            if let Some(k) = key {
                self.key(k, true);
            }
            let rendered = self.frame(Some(1. / 30.))?;
            if !rendered {
                let t = self.client.r.picture();
                self.client.draw(&t.create_view(&Default::default()));
            } else {
                count += 1;
            }
            if let Some(k) = key {
                self.key(k, false);
            }
            anyhow::ensure!(self.client.g.pane == expected, "Surface input check failed");
        }
        self.client.r.wait()?;
        println!(
            "Native window check: {count}/8 presented; {} offscreen fallback. No user save or pointer capture.",
            8 - count
        );
        Ok(())
    }
}
#[derive(Default)]
struct App {
    #[cfg(target_os = "macos")]
    trial: Option<crate::input_trial::Trial>,
    state: Option<Desktop>,
    smoke: bool,
    present: bool,
    failure: Option<anyhow::Error>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        #[cfg(target_os = "macos")]
        let is_trial = self.trial.is_some();
        #[cfg(not(target_os = "macos"))]
        let is_trial = false;
        #[cfg(target_os = "macos")]
        let study = self.trial.as_ref().and_then(|trial| trial.study_shelves());
        #[cfg(not(target_os = "macos"))]
        let study = None;
        match Desktop::new(el, self.smoke, self.present, study) {
            Ok(mut desktop) if self.smoke && !self.present && !is_trial => {
                self.failure = desktop.run_smoke().err();
                el.exit();
            }
            Ok(desktop) => {
                desktop.window.request_redraw();
                self.state = Some(desktop);
            }
            Err(e) => {
                self.failure = Some(e);
                el.exit();
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(d) = self.state.as_mut() else { return };
        if d.window.id() != id {
            return;
        }
        if d.smoke {
            #[cfg(target_os = "macos")]
            if let Some(trial) = self.trial.as_mut() {
                match event {
                    WindowEvent::KeyboardInput { event, .. } => {
                        if let PhysicalKey::Code(k) = event.physical_key
                            && trial.accepts(k, event.state.is_pressed())
                        {
                            d.typed_key(k, event.state.is_pressed(), event.text.as_deref());
                        }
                    }
                    WindowEvent::CursorMoved { position, .. } if trial.awaits_pointer() => {
                        d.client.pointer(position.x as f32, position.y as f32)
                    }
                    WindowEvent::MouseInput { button, state, .. }
                        if trial.accepts_button(button, state.is_pressed()) =>
                    {
                        d.client.button(button, state.is_pressed())
                    }
                    _ => {}
                }
            }
            return;
        }
        match event {
            WindowEvent::DroppedFile(source) => d.client.offer_chart(source),
            WindowEvent::CloseRequested => {
                if d.client.finish() {
                    el.exit();
                }
                return;
            }
            WindowEvent::Resized(sz) => d.resize(sz),
            WindowEvent::Focused(f) => {
                d.focus = f;
                if !f {
                    d.blur();
                } else {
                    d.last = Instant::now();
                    d.window.request_redraw();
                }
            }
            WindowEvent::Occluded(v) => {
                d.occluded = v;
                if v {
                    d.blur();
                } else {
                    d.last = Instant::now();
                    d.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if !event.repeat => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    d.typed_key(k, event.state.is_pressed(), event.text.as_deref());
                }
            }
            WindowEvent::MouseInput { button, state, .. } if d.focus => {
                d.client.button(button, state.is_pressed())
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32, position.y as f32);
                if d.grab
                    && !d.mouse
                    && let Some([px, py]) = d.last_position
                {
                    d.client.g.look(x - px, y - py);
                }
                d.last_position = Some([x, y]);
                d.client.pointer(x, y);
            }
            WindowEvent::MouseWheel { delta, phase, .. } if d.focus => {
                if phase == TouchPhase::Started {
                    d.client.clear_scroll();
                }
                if phase != TouchPhase::Cancelled {
                    d.client.scroll(match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(v) => v.y as f32 / 64.,
                    });
                }
                if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    d.client.clear_scroll();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = d.frame(None) {
                    self.failure = Some(e);
                    el.exit();
                }
            }
            _ => {}
        }
        d.cursor();
        if d.client.g.should_quit && d.client.finish() {
            el.exit();
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event
            && let Some(d) = self.state.as_mut().filter(|d| d.grab && d.mouse)
        {
            d.client.g.look(delta.0 as f32, delta.1 as f32);
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return;
        }
        let Some(d) = self.state.as_mut() else { return };
        #[cfg(target_os = "macos")]
        if let Some(trial) = self.trial.as_mut() {
            match trial.advance(&d.window, &mut d.client) {
                Ok(false) => el.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(6),
                )),
                Ok(true) => el.exit(),
                Err(e) => {
                    self.failure = Some(e);
                    el.exit();
                }
            }
            return;
        }
        if d.smoke {
            let deadline = d.last + Duration::from_millis(180);
            if Instant::now() < deadline {
                el.set_control_flow(ControlFlow::WaitUntil(deadline));
                return;
            }
            self.failure = d.run_smoke().err();
            el.exit();
            return;
        }
        if d.occluded || d.minimized {
            el.set_control_flow(ControlFlow::Wait);
            return;
        }
        if d.focus && (d.client.g.pane == Pane::Play || d.client.g.during_title) {
            el.set_control_flow(ControlFlow::Poll);
            d.window.request_redraw();
        } else {
            let next = d.last + Duration::from_secs_f64(if d.focus { 1. / 45. } else { 1. / 10. });
            if Instant::now() >= next {
                d.window.request_redraw();
            }
            el.set_control_flow(ControlFlow::WaitUntil(next));
        }
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(d) = self.state.as_mut().filter(|d| !d.smoke) {
            d.focus = false;
            d.cursor();
            d.client.finish();
        }
    }
}
#[cfg(target_os = "macos")]
pub fn check_input(study: Option<std::path::PathBuf>) -> Result<()> {
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
    let mut builder = EventLoop::builder();
    builder
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_activate_ignoring_other_apps(false)
        .with_default_menu(false);
    let queue = builder.build()?;
    let mut app = App {
        trial: Some(match study {
            Some(dir) => crate::input_trial::Trial::opening(dir)?,
            None => Default::default(),
        }),
        smoke: true,
        ..Default::default()
    };
    queue.run_app(&mut app)?;
    if let Some(e) = app.failure {
        return Err(e);
    }
    Ok(())
}
pub fn run(smoke: bool, present: bool) -> Result<()> {
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "macos")]
    if smoke {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false);
    }
    let queue = builder.build()?;
    let mut app = App {
        smoke,
        present,
        ..Default::default()
    };
    queue.run_app(&mut app)?;
    if let Some(e) = app.failure {
        return Err(e);
    }
    Ok(())
}
