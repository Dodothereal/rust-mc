//! One application path for desktop controls, scripted input and capture.
//! A memory-only session cannot touch any player saves.
use crate::{
    mesh::Geometry,
    puppet,
    render::{self, Renderer},
    save,
    sim::{Action, Game, Pane},
    terrain::SEED,
    ui::Journal,
};
use anyhow::Result;
use std::path::{Path, PathBuf};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

pub struct Client {
    pub g: Game,
    pub journal: Journal,
    pub r: Renderer,
    actors: Geometry,
    hand: Geometry,
    folder: Option<PathBuf>,
    proposed: save::Offer,
    studio: crate::chart_house::Studio,
    hit_pane: Pane,
    hit_kit: Option<(crate::wardrobe::Kit, usize, [u32; 2])>,
    finished: bool,
}
impl Client {
    pub fn new(r: Renderer, folder: Option<PathBuf>) -> Self {
        let mut g = Game::land(SEED, false, r.home);
        g.title();
        if let Some(base) = folder.as_deref() {
            save::scan(base, &mut g);
        }
        Self {
            g,
            r,
            folder,
            proposed: save::Offer::default(),
            studio: Default::default(),
            actors: Geometry::default(),
            hand: Geometry::default(),
            journal: Journal::default(),
            hit_pane: Pane::Title,
            hit_kit: None,
            finished: false,
        }
    }
    pub fn offer_chart(&mut self, source: PathBuf) {
        if self.folder.is_some() {
            self.proposed.stage(&mut self.g, source);
        }
    }
    pub fn physical_key(&mut self, code: KeyCode, down: bool) {
        if down
            && let Some(base) = self.folder.as_deref()
            && self.proposed.answer(base, &mut self.g, code)
        {
            return;
        }
        self.g.press(code, down);
    }
    fn current_kit(&self) -> Option<(crate::wardrobe::Kit, usize, [u32; 2])> {
        self.g
            .in_kit()
            .then_some((self.g.kit, self.g.page, self.r.native))
    }
    fn hit_current(&self) -> bool {
        self.hit_pane == self.g.pane && self.hit_kit == self.current_kit()
    }
    pub fn pointer(&mut self, x: f32, y: f32) {
        let [px, py] = self.journal.pointer;
        if (x - px).abs() + (y - py).abs() > 1. {
            self.g.nav = None;
            self.g.wake.cursor = None;
        }
        self.journal.pointer = [x, y];
        self.g.hover = if self.hit_current() {
            self.journal.hit()
        } else {
            Action::None
        };
        self.g.sweep_brush();
    }
    pub fn button(&mut self, b: MouseButton, down: bool) {
        if down && self.journal.hit() != Action::None {
            self.proposed.clear(&mut self.g);
        }
        // Discard presses against an obsolete layout after a resize, drawer
        // change or page turn, even when both view states are called Pack.
        if down && !self.hit_current() {
            self.g.hover = Action::None;
            self.g.pickup = None;
            self.g.brush = None;
            return;
        }
        if down {
            self.g.nav = None;
        }
        match b {
            MouseButton::Middle if down => self.g.sample(),
            MouseButton::Left | MouseButton::Right => self.g.click(b == MouseButton::Left, down),
            _ => {}
        }
    }
    pub fn scroll(&mut self, units: f32) {
        self.g.scroll(units);
    }
    pub fn clear_scroll(&mut self) {
        self.g.clear_scroll();
    }
    fn active_base(&self) -> Option<PathBuf> {
        self.folder
            .as_deref()
            .map(|root| save::shelf_path(root, self.g.shelf))
    }
    fn save(&mut self) -> bool {
        self.g.pending_save = false;
        // A failed attempt reports once and rearms the interval too.
        // Never retry on every paint; explicit save and close still work.
        self.g.save_steps = 0;
        if let Some(base) = &self.active_base()
            && let Err(e) = save::write(base, &mut self.g)
        {
            self.g.last_save = self.g.played;
            self.g.tip(save::save_problem(&e));
            eprintln!("Saving voyage: {e:#}");
            return false;
        }
        true
    }
    pub fn finish(&mut self) -> bool {
        if self.g.during_title || self.finished {
            return true;
        }
        self.g.should_quit = false;
        if self.g.pane != Pane::Lost {
            self.g.open(Pane::Pause);
        }
        if self.save() {
            self.finished = true;
            return true;
        }
        if let Some(base) = &self.active_base()
            && save::rescue(base, &self.g).is_ok()
        {
            eprintln!(
                "Preserved a separate recovery copy in charts-v{}. Original untouched.",
                crate::save::SCHEMA
            );
            self.finished = true;
            return true;
        }
        // Keep the actionable primary diagnosis; recovery is optional.
        false
    }
    fn start(&mut self, creative: bool) -> Result<()> {
        let shelf = self.g.shelf;
        let base = self.active_base();
        if self.g.classic_menu
            || self.g.available[creative as usize]
            || self.g.upgrade_from[creative as usize].is_some()
        {
            let base = base
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("No disk shelf"))?;
            save::start(base, &mut self.g, creative)?;
        } else {
            use crate::chart_house::{SEEDS, Survey, default_name, generation};
            let seed = SEEDS[shelf];
            save::create(
                base.as_deref(),
                &mut self.g,
                creative,
                &default_name(seed),
                &Survey::measure(seed, generation(seed)),
            )?;
        }
        self.g.shelf = shelf;
        self.g.aim();
        Ok(())
    }
    fn home(&mut self) {
        let mut title = Game::land(SEED, false, self.r.home);
        title.world.epoch = self.g.world.epoch.wrapping_add(1);
        title.prefs = self.g.prefs.clone();
        title.world.set_radius(title.prefs.radius);
        title.shelf = self.g.shelf;
        title.available = self.g.available;
        title.title();
        if let Some(base) = &self.active_base() {
            save::scan(base, &mut title);
            title.classic_menu = self.g.world.legacy();
        }
        self.g = title;
    }
    pub fn settle_chart(&mut self) -> Result<()> {
        self.studio.settle(&mut self.g)
    }
    pub fn update(&mut self, dt: f32) {
        self.g.age_scroll(dt);
        if self.g.notice <= 0. || self.g.pane != Pane::Title {
            self.proposed = save::Offer::default();
        }
        if self.g.shelf_dirty && self.g.during_title {
            self.g.shelf_dirty = false;
            if let Some(base) = self.active_base() {
                save::scan(&base, &mut self.g);
            }
        }
        if let Some(kind) = self.g.pending_start.take()
            && let Err(e) = self.start(kind)
        {
            self.g.tip(if e.to_string().contains("Newer voyage") {
                "Newer voyage. Use its newer build. No changes made."
            } else {
                "Cannot open voyage. Original left intact."
            });
            eprintln!("Loading voyage: {e:#}");
        }
        if self.g.pane == Pane::Desk {
            let base = self.active_base();
            self.studio.advance(&mut self.g, dt, base.as_deref());
        }
        self.g.tick(dt);
        if self.g.pending_save && !self.save() {
            self.g.pending_title = false;
        }
        if self.g.pending_title {
            self.home();
        }
    }
    /// Fast input smoke path. Use the same UI layout and bounds as the game
    /// but no surface draw. This is not a substitute for rendered verification.
    pub fn advance_hits(&mut self) {
        if self.hit_pane != self.g.pane || self.g.pane != Pane::Play {
            let mut hud = self.journal.draw(&self.r.ctx, &mut self.g, self.r.native);
            self.r.sync_atlas(&mut hud.textures_delta);
            self.r.free_atlas(&mut hud.textures_delta);
        }
        self.hit_pane = self.g.pane;
        self.hit_kit = self.current_kit();
        self.g.cues.clear();
    }
    pub fn draw(&mut self, target: &wgpu::TextureView) {
        self.journal.tris = self.r.triangles;
        self.journal.calls = self.r.draw_calls;
        self.journal.pending_meshes = self.r.pending_meshes();
        let [w, h] = self.r.native;
        let view = self.g.view();
        puppet::foreground(&mut self.hand, &self.g, w as f32 / h as f32);
        puppet::world(&mut self.actors, &self.g);
        let before = self.g.pane;
        let hud = self.journal.draw(&self.r.ctx, &mut self.g, [w, h]);
        self.hit_pane = self.g.pane;
        self.hit_kit = self.current_kit();
        // A watch may advance time, and the menu camera itself moves on
        // the title. Conservatively allow only a settled in-game overlay.
        let paused = !self.g.during_title
            && self.g.pane == before
            && matches!(
                before,
                Pane::Pack
                    | Pane::Storage
                    | Pane::Pause
                    | Pane::Atlas
                    | Pane::Settings
                    | Pane::Index
                    | Pane::Chart
                    | Pane::Journal
                    | Pane::Almanac
            );
        self.r.compose(
            target,
            &mut self.g.world,
            view,
            (&self.actors, &self.hand),
            hud,
            paused,
        );
        self.g.cues.clear();
    }
    pub fn still(&mut self, path: &Path) -> Result<()> {
        let target = self.r.picture();
        self.draw(&target.create_view(&Default::default()));
        let pixels = self.r.pixels(&target)?;
        let [w, h] = self.r.native;
        render::png(path, w, h, &pixels)
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn field_journal_provides_its_own_typefaces() {
        let fonts = egui::FontDefinitions::default();
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            assert!(
                fonts.families[&family]
                    .iter()
                    .any(|k| fonts.font_data.contains_key(k))
            );
        }
    }
}

#[cfg(test)]
#[path = "interval_tests.rs"]
mod interval_tests;

#[cfg(test)]
mod modal_detent_checks {
    use super::*;
    use crate::{proof, sim::STEP};
    use winit::keyboard::KeyCode::*;

    fn tap(c: &mut Client, code: KeyCode) {
        c.physical_key(code, true);
        c.physical_key(code, false);
    }

    fn close_on_glass(c: &mut Client) {
        // Rebuild actual hit regions without advancing a simulation step.
        c.advance_hits();
        let point = c
            .journal
            .hits
            .iter()
            .find(|h| h.1 == Action::Resume)
            .expect("visible close or resume control")
            .0
            .center();
        c.pointer(point.x * c.journal.scale, point.y * c.journal.scale);
        assert_eq!(c.g.hover, Action::Resume);
        c.button(MouseButton::Left, true);
        c.button(MouseButton::Left, false);
    }

    #[test]
    #[ignore = "real GPU journal and belt; no player files, input, window or pointer grab"]
    fn subframe_round_trip_cannot_complete_a_detent_across_a_modal() -> anyhow::Result<()> {
        let mut c = proof::memory(1280, 720)?;
        tap(&mut c, Enter);
        c.update(STEP);
        assert_eq!(c.g.pane, Pane::Play);
        let frame = c.r.picture();
        let view = frame.create_view(&Default::default());
        let inventory = c.g.pack.slots.clone();
        let mut leaks = vec![];
        for (number, direction, expected, next) in [(Digit9, -1., 8, 0), (Digit1, 1., 0, 8)] {
            for (open, pane, click, tick) in [
                (KeyE, Pane::Pack, false, false),
                (KeyE, Pane::Pack, false, true),
                (KeyE, Pane::Pack, true, false),
                (Escape, Pane::Pause, true, false),
                (KeyM, Pane::Chart, true, false),
                (KeyG, Pane::Journal, true, false),
            ] {
                tap(&mut c, number);
                c.update(STEP);
                c.draw(&view);
                c.r.wait()?;
                assert_eq!(c.g.pack.selected, expected);
                c.clear_scroll();
                c.physical_key(KeyW, true);
                c.scroll(direction * 0.75);
                tap(&mut c, open);
                assert_eq!(c.g.pane, pane);
                if tick {
                    c.update(STEP);
                }
                if click {
                    close_on_glass(&mut c);
                } else {
                    tap(&mut c, KeyE);
                }
                assert_eq!(c.g.pane, Pane::Play);
                c.scroll(direction * 0.25);
                if c.g.pack.selected != expected {
                    leaks.push((number, pane, click, tick, c.g.pack.selected));
                } else {
                    // Exactly one fresh detent still moves once. A key release
                    // or simple pointer movement is not another modal boundary.
                    assert!(c.g.keys.has(KeyW));
                    c.physical_key(KeyW, false);
                    c.pointer(20., 50.);
                    c.scroll(direction * 0.75);
                    assert_eq!(c.g.pack.selected, next);
                }
                c.physical_key(KeyW, false);
                assert_eq!(c.g.pack.slots, inventory);
            }
        }
        assert!(
            leaks.is_empty(),
            "old wheel fraction leaked (key,pane,click,one tick,slot): {leaks:?}"
        );
        Ok(())
    }
}
