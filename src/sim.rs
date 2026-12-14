//! Fixed-step simulation. Coordinates are in blocks; the player's position is
//! the center of the boot sole, not a free-flying camera.
use crate::{
    catalogue::{
        ALL, Class,
        Kind::{self, *},
        RECIPES,
    },
    meridian::{BOOTS, PARCEL, advance, cell, shifted, within},
    pack::{BELT, LOCKER, Pack, Stack, put},
    render::View,
    terrain::*,
    world::{Hit, World},
};
use glam::{IVec2, IVec3, Vec2, Vec3};
use std::collections::{BTreeMap, HashSet};
use winit::keyboard::KeyCode::{self, *};

#[path = "first_light.rs"]
pub mod first_light;
#[path = "stowage.rs"]
mod stowage;

pub const HOME: Vec3 = Vec3::new(0.5, 16.001, 5.5);
pub const STEP: f32 = 1. / 120.;
// Keep the initial routes byte-for-byte identical. Beyond 1024 s an f32
// age visibly changes cadence, and at 262144 s a single tick vanishes.
fn advance_age(age: &mut f32, carry: &mut f64, dt: f32) {
    if age.abs() < 1024. {
        *age += dt;
        *carry = 0.;
    } else {
        let exact = f64::from(*age) + *carry + f64::from(dt);
        *age = exact as f32;
        *carry = exact - f64::from(*age);
    }
}
const HALF: f32 = 0.294;
const HEIGHT: f32 = 1.77;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Title,
    Desk,
    Watch,
    Play,
    Almanac,
    Chart,
    Journal,
    Atlas,
    Pack,
    Storage,
    Pause,
    Settings,
    Index,
    Lost,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Start(bool),
    Desk(crate::chart_house::Cmd),
    Watch(first_light::Cmd),
    EarlyCharts,
    Shelf(usize),
    Resume,
    Return,
    Quit,
    Recover,
    Settings,
    Chart,
    ChartSurface,
    Plans,
    Sheet,
    Inspect([i32; 3]),
    Component(i32),
    Pin([i32; 2]),
    ClearPin,
    Passage,
    EraseFix,
    OpenAlmanac,
    Journal,
    Inventory,
    Index,
    Sort,
    Craft(usize),
    TakeProduct,
    ClearTable,
    Book,
    PlanBench,
    Reserve,
    CastOff,
    CycleOutput,
    Atlas(crate::recipes::Command),
    Turn(i32),
    Slot(usize),
    Get(Kind),
    Quality(u8),
    Radius(i32),
    Fov(i32),
    Sensitivity(i32),
    Volume(i32),
    Weather,
    Hints,
    Recall,
}
#[derive(Debug, Clone)]
pub struct Player {
    pub p: Vec3,
    pub carry: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub floor: bool,
    pub swim: bool,
    pub flying: bool,
    pub crouch: f32,
    pub health: f32,
    pub food: f32,
    pub air: f32,
    pub stride: f32,
    pub moving: f32,
    pub land: f32,
    pub sprint: f32,
    pub cling: f32,
    coyote: f32,
    jump_buffer: f32,
    immune: f32,
    regain: f32,
}
impl Default for Player {
    fn default() -> Self {
        Self {
            p: HOME,
            carry: Vec3::ZERO,
            vel: Vec3::ZERO,
            yaw: -0.108,
            pitch: -0.062,
            floor: true,
            swim: false,
            flying: false,
            crouch: 0.,
            health: 20.,
            food: 20.,
            air: 12.,
            stride: 0.0,
            moving: 0.0,
            land: 0.0,
            sprint: 0.,
            cling: 0.,
            coyote: 0.0,
            jump_buffer: 0.,
            immune: 0.,
            regain: 0.,
        }
    }
}
impl Player {
    pub fn eye(&self) -> Vec3 {
        self.p
            + Vec3::Y
                * (1.60 - self.crouch * 0.31 + self.moving * (self.stride * 2.).sin() * 0.023
                    - self.land * 0.12)
    }
    pub fn look(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let (v, h) = self.pitch.sin_cos();
        Vec3::new(s * h, v, -c * h)
    }
    pub fn face(&mut self, point: Vec3) {
        let dir = (point - self.eye() - self.carry).normalize_or_zero();
        self.yaw = dir.x.atan2(-dir.z);
        self.pitch = dir.y.asin().clamp(-1.553, 1.553);
    }
    pub fn touches(&self, p: IVec3) -> bool {
        BodyCells::at(self.p, self.carry).contains(p)
    }
    pub fn blocked(&self, world: &World) -> bool {
        blocked_at(world, self.p, self.carry)
    }

    /// Before edition 7 the outward extent of a distant body could shrink by
    /// up to half a float step. Correct *only* overlap newly introduced by the
    /// precision update; never use this to escape a real wall on a saved map.
    pub fn settle_legacy_edges(&mut self, world: &World) {
        if self.p.abs().max_element() < crate::meridian::INNER || !self.blocked(world) {
            return;
        }
        let old = BodyCells::rounded(self.p);
        if old.iter().any(|at| world.get(at).solid()) {
            return;
        }
        let mut correction = Vec3::ZERO;
        for i in [0, 2] {
            let frac = self.p[i] - self.p[i].floor();
            // The outward face only. Preserve the opposite endpoint and all
            // untouched components, including the previous deck height.
            if old.low[i] == self.p[i].floor() as i32 && frac < HALF {
                correction[i] = HALF + 0.0002 - frac;
            } else if old.high[i] == self.p[i].floor() as i32 && frac >= 1. - HALF {
                correction[i] = 1. - HALF - 0.0002 - frac;
            }
        }
        let (p, carry) = shifted(self.p, Vec3::ZERO, correction, BOOTS);
        if !blocked_at(world, p, carry) {
            self.p = p;
            self.carry = carry;
        }
    }
}
/// Trackpads deliver fractional pixel deltas, often in unequal bursts.
/// Preserve unspent travel in the same gesture, without letting momentum
/// leak from a recipe list into the belt (or the next visit to that list).
#[derive(Default)]
struct Detents {
    remainder: f32,
    pane: Option<Pane>,
    idle: f32,
}
impl Detents {
    fn advance(&mut self, pane: Pane, dt: f32) {
        self.idle += dt.max(0.);
        if Some(pane) != self.pane || self.idle >= 0.26 {
            *self = Self::default();
        }
    }
    fn push(&mut self, pane: Pane, units: f32) -> i32 {
        if !units.is_finite() || units == 0. {
            return 0;
        }
        self.advance(pane, 0.);
        if units.signum() != self.remainder.signum() {
            self.remainder = 0.;
        }
        self.idle = 0.;
        self.pane = Some(pane);
        let direction = units.signum();
        // Keep the four-pocket guard against pathological mouse drivers.
        // Leave genuine sub-step motion uncommitted; 1/1000 absorbs only
        // float error in split events, not a series of smaller gestures.
        let sum = (self.remainder.abs() + units.abs()).min(4.);
        let steps = (sum + 0.001).floor();
        self.remainder = (sum - steps).max(0.) * direction;
        (steps * direction) as i32
    }
}
#[derive(Default)]
pub struct Controls {
    scroll: Detents,
    pub down: HashSet<KeyCode>,
    pub left: bool,
    pub right: bool,
}
impl Controls {
    pub fn has(&self, k: KeyCode) -> bool {
        self.down.contains(&k)
    }
    pub fn shift(&self) -> bool {
        self.has(ShiftLeft) || self.has(ShiftRight)
    }
    pub fn ctrl(&self) -> bool {
        self.has(ControlLeft) || self.has(ControlRight)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub pos: Vec3,
    pub carry: Vec3,
    pub vel: Vec3,
    pub stack: Stack,
    pub age: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Mote {
    pub pos: Vec3,
    pub carry: Vec3,
    pub vel: Vec3,
    pub colour: u32,
    pub age: f32,
    pub life: f32,
    pub size: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Wildlife {
    pub pos: Vec3,
    pub carry: Vec3,
    pub goal: Vec3,
    pub heading: f32,
    pub phase: f32,
    pub timid: f32,
    pub mood: f32,
    pub style: u8,
    /// Ground animals can wait offstage at sea. They never inherit a
    /// player's height, even when no habitable shore is currently loaded.
    pub resting: bool,
}
impl Wildlife {
    fn dry_feet(world: &World, p: Vec3) -> Option<f32> {
        let x = p.x.floor() as i32;
        let z = p.z.floor() as i32;
        let y = world.floor(x, z, p.y)?;
        let floor = IVec3::new(x, y, z);
        // No decks, trees, marker caps or roof tiles, even if they happen
        // to be the highest dry block in an otherwise submerged column.
        if !matches!(
            world.get(floor),
            Sward
                | Turf
                | Loam
                | Ochre
                | Sand
                | Shingle
                | Limestone
                | Slate
                | Basalt
                | Vein
                | Velvet
                | Fossil
                | Cloud
                | Frost
                | Path
        ) || y < WATER
            || world.get(floor + IVec3::Y) == Tide
            || world.get(floor + 2 * IVec3::Y) == Tide
        {
            return None;
        }
        Some((y + 1) as f32)
    }
    pub fn grounded(&self, world: &World) -> bool {
        Self::dry_feet(world, self.pos).is_some_and(|y| (y - self.pos.y).abs() <= 1.21)
    }
    fn refuge(world: &World, center: Vec3, phase: f32) -> Option<Vec3> {
        // A bounded golden-angle search away from the hull. Sample actual
        // streamed columns (including edits), never a synthetic sea height.
        for n in 0..24 {
            let angle = phase * 3.43 + n as f32 * 2.3999631;
            let radius = 23. + (n % 4) as f32 * 3.5;
            let mut spot = center + Vec3::new(angle.cos() * radius, 0., angle.sin() * radius);
            spot.x = spot.x.floor() + 0.5;
            spot.z = spot.z.floor() + 0.5;
            if let Some(y) = Self::dry_feet(world, spot) {
                spot.y = y;
                return Some(spot);
            }
        }
        None
    }
    fn ashore(&mut self, world: &World, center: Vec3) -> bool {
        if self.resting && self.mood > 0. {
            return false;
        }
        let dry = self.grounded(world);
        if !self.resting && dry && self.pos.distance_squared(center) <= 40. * 40. {
            return true;
        }
        if !dry || self.mood <= 0. {
            if let Some(spot) = Self::refuge(world, center, self.phase) {
                self.pos = spot;
                self.carry = Vec3::ZERO;
                self.goal = spot;
                self.resting = false;
                self.timid = 0.;
                self.mood = 0.;
                return true;
            }
            // Keep a valid old pasture. If it was mined, flooded or
            // unloaded, disappear and retry on the next habitat pulse.
            self.resting = !dry;
            self.goal = self.pos;
            self.mood = 0.8;
        }
        false
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Chisel,
    Break,
    Build,
    Collect,
    Water,
    Steps,
    Craft,
    Chime,
    Buoy(u8),
    Pipe(u8),
    Switch,
    Eat,
    Hurt,
    Call,
    Open,
}
#[derive(Clone)]
pub struct Settings {
    pub quality: u8,
    pub radius: i32,
    pub sensitivity: i32,
    pub fov: i32,
    pub weather: bool,
    pub hints: bool,
    pub volume: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: 2,
            radius: 10,
            sensitivity: 100,
            fov: 66,
            weather: true,
            hints: false,
            volume: 65,
        }
    }
}
pub type Lockers = BTreeMap<[i32; 4], Vec<Stack>>;
pub struct Game {
    pub world: World,
    pub player: Player,
    pub pack: Pack,
    pub kit: crate::wardrobe::Kit,
    pub kit_age: f32,
    pub(crate) pickup: Option<crate::brush::Pickup>,
    pub pane: Pane,
    pub prefs: Settings,
    pub keys: Controls,
    pub clock: f32,
    pub time: f32,
    pub focus: Option<Hit>,
    pub progress: f32,
    pub swing: f32,
    pub motion: crate::hold::Motion,
    pub support: crate::hold::Motion,
    pub greeting: f32,
    pub lift: f32,
    pub impact: Option<(Vec3, Vec3, f32)>,
    pub hurt: f32,
    pub submerged: f32,
    pub storm: f32,
    pub passage: f32,
    pub visits: u8,
    pub creative: bool,
    pub fires: crate::tending::Fires,
    pub garden: crate::tending::Garden,
    pub choir: crate::choir::Band,
    pub atlas: crate::recipes::Atlas,
    pub growth_clock: f32,
    pub lockers: Lockers,
    pub locker: Option<[i32; 4]>,
    pub page: usize,
    pub hover: Action,
    pub nav: Option<Action>,
    pub brush: Option<crate::brush::Brush>,
    pub toast: String,
    pub notice: f32,
    pub arrivals: f32,
    pub intro: f32,
    pub place_timer: f32,
    pub fauna: Vec<Wildlife>,
    pub wilds: crate::wilds::Wilds,
    pub post: Option<crate::leaf::Post>,
    pub spindle: crate::reel::LineTool,
    pub joinery: Vec<crate::reel::Span>,
    pub berth: Option<first_light::Berth>,
    pub watch: first_light::Watch,
    pub drops: Vec<Drop>,
    pub away: [Vec<Drop>; 3],
    pub dust: Vec<Mote>,
    pub cues: Vec<Cue>,
    pub map_off: bool,
    pub stats: bool,
    pub should_quit: bool,
    pub pending_start: Option<bool>,
    pub desk: Option<crate::chart_house::Draft>,
    pub pending_save: bool,
    pub pending_title: bool,
    pub during_title: bool,
    // Recorded chart age is descriptive only. Above 2^18 seconds an f32
    // can no longer resolve a 120 Hz tick. Never schedule writes from it.
    pub last_save: f32,
    pub(crate) save_steps: u16,
    // Preserve the fraction below one representable age quantum. These
    // tails are transient; the v16 format still stores one f32 age.
    age_carry: [f64; 2],
    pub whistle: f32,
    pub solved: bool,
    pub log: crate::pilotage::Logbook,
    pub bearings: crate::soundings::Bearings,
    pub wake: crate::pilotage::Motion,
    pub(crate) dig_at: Option<IVec3>,
    acc: f32,
    noise: u32,
    recall: f32,
    pub(crate) portal: Option<Realm>,
    // A UI route, never read from a save. A restored file cannot pick a different shelf.
    pub shelf: usize,
    pub shelf_dirty: bool,
    pub available: [bool; 2],
    pub upgrade_from: [Option<u32>; 2],
    pub classic_slots: [Option<bool>; 2],
    pub classic_menu: bool,
    pub save_stamp: Option<(usize, u64)>,
    pub name: String,
    pub records: [Option<crate::save::Record>; 2],
    pub played: f32,
}
impl Game {
    pub fn new(seed: u32, creative: bool) -> Self {
        Self::land(seed, creative, Edition::Channel)
    }
    pub fn land(seed: u32, creative: bool, edition: Edition) -> Self {
        let prefs = Settings::default();
        let world = if edition == Edition::Channel {
            World::new(
                seed,
                Realm::Sound,
                IVec2::ZERO,
                prefs.radius,
                Default::default(),
            )
        } else {
            World::charted(
                seed,
                Realm::Sound,
                IVec2::ZERO,
                prefs.radius,
                Default::default(),
                edition,
            )
        };
        Self::embark(world, creative)
    }
    pub(crate) fn embark(world: World, creative: bool) -> Self {
        let seed = world.seed;
        let prefs = Settings::default();
        let mut game = Self {
            world,
            player: Default::default(),
            pack: Default::default(),
            pane: Pane::Play,
            prefs,
            keys: Default::default(),
            clock: 0.313,
            time: 0.,
            focus: None,
            progress: 0.,
            swing: 0.,
            motion: Default::default(),
            support: Default::default(),
            greeting: 0.,
            lift: 0.,
            impact: None,
            hurt: 0.,
            submerged: 0.,
            storm: 0.,
            passage: 0.,
            visits: 1,
            creative,
            fires: BTreeMap::new(),
            garden: BTreeMap::new(),
            choir: Default::default(),
            atlas: Default::default(),
            growth_clock: 0.,
            lockers: BTreeMap::new(),
            locker: None,
            page: 0,
            hover: Action::None,
            nav: None,
            brush: None,
            kit: Default::default(),
            kit_age: 0.,
            pickup: None,
            toast: String::new(),
            notice: 0.,
            arrivals: 3.,
            intro: 24.,
            place_timer: 0.,
            fauna: vec![],
            wilds: Default::default(),
            post: None,
            spindle: Default::default(),
            joinery: vec![],
            berth: None,
            watch: Default::default(),
            drops: vec![],
            away: Default::default(),
            dust: vec![],
            cues: vec![],
            map_off: false,
            stats: false,
            should_quit: false,
            pending_start: None,
            desk: None,
            pending_save: false,
            pending_title: false,
            during_title: false,
            last_save: 0.,
            save_steps: 0,
            age_carry: [0.; 2],
            whistle: 0.,
            solved: false,
            log: Default::default(),
            bearings: Default::default(),
            wake: Default::default(),
            dig_at: None,
            acc: 0.,
            noise: seed,
            recall: 0.,
            portal: None,
            shelf: 0,
            shelf_dirty: false,
            available: [false; 2],
            upgrade_from: [None; 2],
            classic_slots: [None; 2],
            classic_menu: false,
            save_stamp: None,
            name: crate::chart_house::default_name(seed),
            records: [None, None],
            played: 0.,
        };
        if creative {
            game.pack.slots[7] = Stack::new(Reed, 1);
        } else {
            game.pack = Pack::blank();
        }
        game.populate();
        game
    }
    #[cfg(test)]
    pub(crate) fn prepared(seed: u32) -> Self {
        let mut g = Game::new(seed, false);
        g.pack = Pack::default();
        g
    }
    pub fn title(&mut self) {
        self.during_title = true;
        self.open(Pane::Title);
    }
    pub fn tip(&mut self, t: impl Into<String>) {
        self.toast = t.into();
        self.notice = 2.7;
    }
    fn random(&mut self) -> f32 {
        self.noise = hash(self.noise.wrapping_add(17));
        (self.noise >> 8) as f32 / 16777216.
    }
    pub fn view(&self) -> View {
        let p = &self.player;
        let mut view = View {
            eye: p.eye(),
            origin: crate::meridian::origin(p.p),
            carry: p.carry,
            keel: [0.; 4],
            trail: self.wake.trail,
            lamp: self.gallery(),
            carried: [0.; 4],
            companion: [0.; 4],
            forward: p.look(),
            fov: self.prefs.fov as f32 + p.sprint * 5. - 3. * p.crouch,
            clock: self.clock,
            time: self.time,
            water: self.submerged,
            storm: self.storm,
            hurt: self.hurt,
            passage: self.passage,
            quality: self.prefs.quality,
        };
        if self.during_title {
            view.origin = Vec3::ZERO;
            view.carry = Vec3::ZERO;
            let t = self.time * 0.038;
            view.eye = Vec3::new(
                7.7 + t.sin() * 4.,
                27.5 + (0.7 * t).sin() * 1.7,
                -7.8 + t.cos() * 2.,
            );
            view.forward = (Vec3::new(-31., 21.3, -37.) - view.eye).normalize();
            view.fov = 57.;
            view.clock = 0.30;
            view.water = 0.;
        } else if self.keys.has(KeyC) && self.pane == Pane::Play {
            view.fov = 28.;
        }
        if !self.during_title {
            let main = self.motion.radiance(self.pack.active().kind);
            let spare = self
                .support
                .radiance(self.pack.gear[crate::wardrobe::LEFT].kind);
            let mix = (main + spare).min(Vec3::splat(1.20));
            view.carried = mix.extend(mix.max_element()).to_array();
        }
        if !self.during_title
            && let Some(s) = self.post
            && s.shore == self.world.realm
            && self
                .world
                .chunks
                .contains_key(&crate::terrain::key_at(IVec3::from_array(s.feet)))
        {
            view.companion = s.at(view.origin).extend(1.).to_array();
        }
        for (i, sample) in view.trail.iter_mut().enumerate() {
            sample[0] = (sample[0] - view.origin.x) + self.wake.tail[i].x;
            sample[1] = (sample[1] - view.origin.z) + self.wake.tail[i].y;
        }
        view.lamp[0] -= view.origin.x;
        view.lamp[1] -= view.origin.y;
        view.lamp[2] -= view.origin.z;
        if self.log.aboard {
            self.sailing_view(&mut view);
        }
        self.watch_view(&mut view);
        view
    }
    pub fn look(&mut self, dx: f32, dy: f32) {
        if self.pane != Pane::Play {
            return;
        }
        let scale = self.prefs.sensitivity as f32
            * if self.keys.has(KeyC) {
                0.000011
            } else {
                0.000023
            };
        self.motion.turn(dx * scale, dy * scale);
        self.player.yaw = (self.player.yaw + dx * scale).rem_euclid(std::f32::consts::TAU);
        self.player.pitch = (self.player.pitch - dy * scale).clamp(-1.553, 1.553);
        self.aim();
    }
    /// A handheld scope is for observation. The target still exists and
    /// returns on a mouse press, so zoomed building remains usable.
    pub fn show_target(&self) -> bool {
        (!self.keys.has(KeyC) || self.keys.left || self.keys.right || self.spindle.held())
            && !self.wild_masks_block()
    }
    pub fn aim(&mut self) {
        if self.log.aboard {
            self.focus = None;
            return;
        }
        self.focus = self
            .world
            .ray_split(
                self.player.eye(),
                self.player.carry,
                self.player.look(),
                if self.creative { 9. } else { 5.6 },
            )
            .filter(|h| crate::meridian::on_chart(h.p.x, h.p.z));
    }
    pub fn select(&mut self, id: usize) {
        if id != self.pack.selected {
            self.belt_exchange(id)
        }
    }
    fn belt_exchange(&mut self, id: usize) {
        self.spindle.cancel();
        self.lift = self.motion.exchange(self.pack.active().kind);
        self.swing = 0.;
        self.dig_at = None;
        self.pack.selected = id % BELT;
        self.cues.push(Cue::Switch);
        self.progress = 0.;
    }
    pub fn scroll(&mut self, units: f32) {
        let d = self.keys.scroll.push(self.pane, units);
        if d != 0 {
            self.wheel(-d);
        }
    }
    pub fn clear_scroll(&mut self) {
        self.keys.scroll = Detents::default();
    }
    pub fn age_scroll(&mut self, dt: f32) {
        self.keys.scroll.advance(self.pane, dt);
    }
    pub fn wheel(&mut self, delta: i32) {
        if self.has_reel() {
            self.size_reel(-delta.signum());
        } else if self.pane == Pane::Play {
            self.select((self.pack.selected as i32 + delta).rem_euclid(BELT as i32) as usize)
        } else if self.pane == Pane::Desk {
            self.desk_command(crate::chart_house::Cmd::Zoom(-delta));
        } else if self.pane == Pane::Atlas {
            self.book_command(crate::recipes::Command::Turn(delta))
        } else if matches!(self.pane, Pane::Pack | Pane::Index) {
            self.action(Action::Turn(delta), false)
        }
    }
    pub(crate) fn stow_worktable(&mut self) {
        self.pack.design = None;
        for stack in std::mem::take(&mut self.pack.grid) {
            if !stack.empty() {
                let spare = self.pack.add(stack);
                if !spare.empty() {
                    self.toss(spare, false)
                }
            }
        }
    }
    pub fn open(&mut self, pane: Pane) {
        self.spindle.cancel();
        self.motion.reset();
        self.support.reset();
        self.swing = 0.;
        self.lift = 0.;
        self.brush = None;
        if matches!(self.pane, Pane::Pack | Pane::Storage | Pane::Index) {
            self.stow_worktable();
            let rest = self.pack.settle();
            if !rest.empty() {
                self.toss(rest, false);
            }
        }
        if pane != Pane::Storage {
            self.locker = None;
        }
        // Only continuous physical keys survive modal transitions. A kit
        // Space must never buffer a jump; a held mouse must never resume
        // mining. A focus loss unconditionally clears even movement.
        if !matches!(self.pane, Pane::Title | Pane::Lost)
            && !matches!(pane, Pane::Title | Pane::Lost)
        {
            self.keys.down.retain(|k| {
                matches!(
                    k,
                    KeyW | KeyA | KeyS | KeyD | ShiftLeft | ShiftRight | ControlLeft | ControlRight
                )
            });
            self.keys.left = false;
            self.keys.right = false;
            // A whole open→close sequence can arrive before the next tick.
            // Never count pre-modal wheel travel against the next action.
            self.clear_scroll();
        } else {
            self.keys = Controls::default();
        }
        self.player.jump_buffer = 0.;
        self.progress = 0.;
        self.dig_at = None;
        let keep_surface = self.pane == Pane::Pack && pane == Pane::Atlas
            || self.pane == Pane::Atlas && pane == Pane::Pack;
        if !keep_surface {
            self.kit = crate::wardrobe::Kit::default();
            self.kit.reserve = matches!(pane, Pane::Pack | Pane::Storage | Pane::Index)
                && self.pack.spare_used() != 0;
        }
        self.kit_age = 0.;
        self.pickup = None;
        if matches!(pane, Pane::Pack | Pane::Storage | Pane::Index) {
            self.notice = 0.;
        }
        self.pane = pane;
        self.watch = first_light::Watch::default();
        self.wake.cursor = None;
        self.page = 0;
        self.hover = Action::None;
        self.nav = None;
    }
    pub fn pause(&mut self) {
        if matches!(self.pane, Pane::Play | Pane::Watch) {
            self.open(Pane::Pause);
            self.pending_save = true;
        }
    }
    pub fn press(&mut self, code: KeyCode, down: bool) {
        if down {
            self.pickup = None;
        }
        if !down {
            self.release_reel_key(code);
            self.keys.down.remove(&code);
            return;
        }
        if self.pane == Pane::Desk
            && !matches!(
                code,
                ShiftLeft | ShiftRight | ControlLeft | ControlRight | SuperLeft | SuperRight
            )
        {
            self.desk_key(code);
            return;
        }
        // Consumed text must never leave the player walking after a search.
        if self.pane == Pane::Atlas
            && !matches!(code, ShiftLeft | ShiftRight | ControlLeft | ControlRight)
        {
            self.book_key(code);
            return;
        }
        if !self.keys.down.insert(code) {
            return;
        }
        self.brush = None;
        if self.pane == Pane::Watch {
            self.watch_key(code);
            return;
        }
        let number = match code {
            Digit1 => Some(0),
            Digit2 => Some(1),
            Digit3 => Some(2),
            Digit4 => Some(3),
            Digit5 => Some(4),
            Digit6 => Some(5),
            Digit7 => Some(6),
            Digit8 => Some(7),
            Digit9 => Some(8),
            _ => None,
        };
        if let Some(i) = number {
            if self.pane == Pane::Title {
                self.action(Action::Shelf(i), false);
            } else if self.pane == Pane::Play {
                self.select(i);
            } else if let Action::Slot(j) = self.nav.unwrap_or(self.hover) {
                self.swap_belt(i, j);
            }
            return;
        }
        if self.has_reel() && self.reel_key(code) {
            return;
        }
        match (self.pane, code) {
            (Pane::Title, Enter | Space) => self.action(Action::Start(false), false),
            (Pane::Title, ArrowLeft) => self.action(Action::Shelf((self.shelf + 3) % 4), false),
            (Pane::Title, ArrowRight) => self.action(Action::Shelf((self.shelf + 1) % 4), false),
            (Pane::Title, KeyL) => self.action(Action::EarlyCharts, false),
            (Pane::Title, KeyB) => self.action(Action::Start(true), false),
            (Pane::Title, KeyC | KeyV) => {
                self.desk_command(crate::chart_house::Cmd::Begin(code == KeyV))
            }
            (Pane::Title, Escape) => self.should_quit = true,
            (Pane::Title, KeyO) => self.open(Pane::Settings),
            (Pane::Lost, Space | Enter) => self.recover(),
            (Pane::Lost, _) => {}
            (Pane::Settings, Escape) => {
                if self.during_title {
                    self.open(Pane::Title)
                } else {
                    self.open(Pane::Pause)
                }
            }
            (Pane::Play, Escape) => self.pause(),
            (Pane::Play | Pane::Pack, KeyL) => self.book_command(crate::recipes::Command::Open),
            // The folded skiff is the save's proof of an owned vessel. Don't
            // allow an equipped craft or unfinished parcel to lose it at sea.
            (Pane::Play, KeyE | Tab | KeyB) if self.log.aboard => {
                self.tip("Fold the skiff before rearranging cargo.")
            }
            (Pane::Play, KeyE) => self.open(Pane::Pack),
            (Pane::Play, Tab) => {
                self.open(Pane::Pack);
                self.kit_key(Tab);
            }
            (Pane::Play, KeyJ) => self.open_score(),
            (Pane::Journal, KeyJ) if self.page > 0 => self.open(Pane::Play),
            (Pane::Journal, KeyJ) => self.open_score(),
            (Pane::Journal, KeyG) if self.page > 0 => self.open(Pane::Journal),
            (Pane::Journal, Tab) if self.page > 0 => self.action(Action::Sheet, false),
            (Pane::Journal, ArrowLeft | ArrowUp) if self.page > 0 => self.score_key(-1),
            (Pane::Journal, ArrowRight | ArrowDown) if self.page > 0 => self.score_key(1),
            (Pane::Play, KeyG) | (Pane::Chart, KeyG) => self.open(Pane::Journal),
            (Pane::Play | Pane::Journal, KeyM) => self.action(Action::Chart, false),
            (Pane::Chart, KeyX | Delete | Backspace) => self.action(Action::ClearPin, false),
            (
                Pane::Chart,
                ArrowUp | ArrowLeft | ArrowRight | ArrowDown | Enter | NumpadEnter | Space | Home
                | Tab,
            ) => self.chart_key(code),
            (Pane::Play, KeyB) if self.creative => self.open(Pane::Index),
            (Pane::Play, KeyV) if self.log.aboard => {
                self.log.camera = !self.log.camera;
                self.cues.push(Cue::Switch);
            }
            (Pane::Play, Space) if self.log.aboard => {
                self.log.reefed = !self.log.reefed;
                self.cues.push(Cue::Open);
                self.tip(if self.log.reefed {
                    "Sail reefed  ·  Close manoeuvres"
                } else {
                    "Full sail"
                });
            }
            (Pane::Play, KeyV) if self.creative => {
                self.player.flying = !self.player.flying;
                self.player.vel = Vec3::ZERO;
                self.tip(if self.player.flying {
                    "Flight  •  Space / Shift"
                } else {
                    "Walking"
                });
            }
            (Pane::Play, KeyU) => self.sample(),
            (Pane::Play, KeyP) => self.post_key(),
            (Pane::Play, KeyH | F1) => self.map_off = !self.map_off,
            (Pane::Play | Pane::Settings, F2) => self.action(Action::Hints, false),
            (Pane::Play, F3) => self.stats = !self.stats,
            (Pane::Play, Space) => self.player.jump_buffer = 0.14,
            (Pane::Play | Pane::Journal, KeyN) => self.action(Action::OpenAlmanac, false),
            (Pane::Almanac, KeyN) => self.open(Pane::Play),
            (Pane::Almanac, Enter | NumpadEnter) => self.action(Action::Passage, false),
            (Pane::Almanac, KeyX | Delete | Backspace) => self.action(Action::EraseFix, false),
            (Pane::Play, KeyF) if self.navigator() => self.take_sighting(),
            (Pane::Play, KeyF) => self.use_item(true),
            (Pane::Play, KeyX) if !self.has_reel() => self.hand_change(),
            (Pane::Play, KeyQ) if self.log.aboard && self.pack.active().kind == Skiff => {
                self.tip("Fold the skiff first.    Right-click")
            }
            (Pane::Play, KeyQ) if self.portal.is_none() => {
                self.spindle.cancel();
                let n = if self.keys.ctrl() { 64 } else { 1 };
                let stack = self.pack.selected_mut().take(n);
                self.toss(stack, true);
            }
            (Pane::Play, KeyR) => {
                if self.creative {
                    self.begin_cross();
                } else {
                    self.tip("Ring a bell with F near the gold mark.");
                }
            }
            (Pane::Play, KeyT) if self.creative => self.clock = (self.clock + 0.125).fract(),
            (Pane::Play, F5) => self.pending_save = true,
            (Pane::Play, _) => {}
            (Pane::Pack | Pane::Index | Pane::Storage, KeyQ) => {
                self.cast_off(!self.keys.ctrl(), true)
            }
            (Pane::Pack | Pane::Index | Pane::Storage, KeyF | KeyX) => self.hand_change(),
            (Pane::Pack | Pane::Index | Pane::Storage, KeyR) => self.switch_drawer(false),
            (Pane::Pack, KeyT) => self.switch_drawer(true),
            (Pane::Pack | Pane::Index | Pane::Storage, KeyZ) => self.gather_kit(),
            (Pane::Pack, KeyB) if self.creative => self.open(Pane::Index),
            (
                Pane::Pack | Pane::Index | Pane::Storage,
                Tab | Home | End | ArrowLeft | ArrowRight | ArrowUp | ArrowDown | PageUp | PageDown
                | BracketLeft | BracketRight | Enter | NumpadEnter | Space,
            ) => self.kit_key(code),
            (_, Escape | Tab | KeyE | KeyG | KeyM | KeyB) if !self.during_title => {
                self.open(Pane::Play)
            }
            _ => {}
        }
    }
    pub fn click(&mut self, primary: bool, down: bool) {
        if self.pane != Pane::Play {
            self.brush = None;
            if down {
                if self.pane == Pane::Chart {
                    // A click can follow a keyboard nudge with no mouse movement.
                    // Give control back to the physical pointer in that case too.
                    self.wake.cursor = None;
                }
                if let Action::Slot(i) = self.hover
                    && matches!(self.pane, Pane::Pack | Pane::Storage | Pane::Index)
                {
                    self.begin_brush(i, !primary);
                } else {
                    self.pickup = None;
                    self.action(self.hover, !primary);
                }
            }
            return;
        }
        if !primary && down && !self.keys.shift() && !self.spindle.held() && self.repel_wild() {
            self.motion.begin(crate::hold::Gesture::Reach, Air);
            self.lift = 0.;
            self.keys.right = false;
            return;
        }
        if !primary && (self.has_reel() || self.spindle.held()) {
            self.keys.right = false;
            self.reel_button(down);
            return;
        }
        if primary {
            if down {
                self.spindle.cancel();
                self.motion.strike(self.pack.active().kind);
                self.lift = 0.;
                if self.focus.is_none() {
                    self.swing = 1.;
                }
            }
            self.keys.left = down;
            if !down {
                self.progress = 0.0;
                self.dig_at = None;
            }
        } else {
            self.keys.right = false;
            if down && self.portal.is_none() {
                self.aim();
                // Only a gesture that starts as placement can auto-repeat.
                // Menus, harvest, food, bells, latches and dials are one-shot.
                self.keys.right = !self.log.aboard
                    && self.pack.active().kind.placeable()
                    && !self.context_target();
                self.use_item(false);
                self.place_timer = 0.26;
            }
        }
    }
    pub fn station(&self, k: Kind) -> bool {
        k == Air || self.creative || self.world.near(self.player.p, k, 4)
    }
    pub fn action(&mut self, a: Action, right: bool) {
        self.brush = Option::None;
        use Action::*;
        if self.pane == Pane::Lost && !matches!(a, Return | Recover | None) {
            return;
        }
        match a {
            None => {}
            Desk(cmd) => {
                if !right {
                    self.desk_command(cmd)
                }
            }
            Start(k) => {
                if self.pane != Pane::Title || !self.during_title {
                    return;
                }
                if !self.classic_menu || self.classic_slots[k as usize].is_some() {
                    self.pending_start = Some(k);
                } else {
                    self.tip("No early save in that slot.");
                }
            }
            Shelf(n) => {
                if self.pane == Pane::Title
                    && self.during_title
                    && self.pending_start.is_none()
                    && n < 4
                    && n != self.shelf
                {
                    self.shelf = n;
                    self.classic_menu = false;
                    self.available = [false; 2];
                    self.records = [Option::None, Option::None];
                    self.upgrade_from = [Option::None; 2];
                    self.classic_slots = [Option::None; 2];
                    self.shelf_dirty = true;
                    self.notice = 0.;
                    self.cues.push(Cue::Switch);
                }
            }
            EarlyCharts => {
                if self.pane == Pane::Title && self.classic_slots.iter().any(Option::is_some) {
                    self.classic_menu = !self.classic_menu;
                    self.cues.push(Cue::Switch);
                }
            }
            Resume => self.open(Pane::Play),
            Return => {
                if self.during_title {
                    self.open(Pane::Title)
                } else {
                    self.pending_save = true;
                    self.pending_title = true;
                }
            }
            Recover if self.pane == Pane::Lost && !right => self.recover(),
            Watch(cmd) if !right => self.watch_command(cmd),
            Watch(_) | Recover => {}
            Quit => self.should_quit = true,
            Settings => self.open(Pane::Settings),
            OpenAlmanac => {
                if !right && self.portal.is_none() {
                    self.open(Pane::Almanac);
                }
            }
            Passage if !right => self.take_passage(),
            EraseFix if self.pane == Pane::Almanac && !right && self.bearings.mark.is_some() => {
                self.bearings.mark = Option::None;
                self.cues.push(Cue::Switch);
                self.pending_save = true;
            }
            Passage | EraseFix => {}
            Chart => {
                if self.bearings.abroad {
                    self.open(Pane::Almanac);
                } else if self.world.realm == Realm::Sound {
                    self.open(Pane::Chart);
                } else {
                    self.tip("The pilot’s chart covers Lantern Sound.   G   Field notes");
                }
            }
            ChartSurface => {}
            Plans => self.open_score(),
            Sheet if self.pane == Pane::Journal && self.page > 0 => {
                if self.page == 1 {
                    self.page = 2;
                } else if self.choir.selected.is_some() {
                    self.page = 1;
                } else {
                    self.tip("Build a circuit within 32 m to inspect it.");
                }
            }
            Inspect(p)
                if self.pane == Pane::Journal
                    && self.page == 1
                    && self.circuits_nearby().contains(&p) =>
            {
                self.choir.selected = Some(p);
                self.cues.push(Cue::Switch);
            }
            Component(step) if self.pane == Pane::Journal && self.page > 0 => self.score_key(step),
            Inspect(_) | Component(_) | Sheet => {}
            Pin([x, z])
                if self.pane == Pane::Chart
                    && (-54..=54).contains(&x)
                    && (-91..=17).contains(&z) =>
            {
                self.log.pin = if right { Option::None } else { Some([x, z]) };
                self.cues.push(Cue::Switch);
                self.pending_save = true;
            }
            ClearPin if self.pane == Pane::Chart => {
                self.log.pin = Option::None;
                self.cues.push(Cue::Switch);
                self.pending_save = true;
            }
            Pin(_) | ClearPin => {}
            Journal => self.open(Pane::Journal),
            Inventory => self.open(Pane::Pack),
            Index => {
                if self.creative {
                    self.open(Pane::Index)
                }
            }
            Sort => {
                self.pack.tidy();
                self.cues.push(Cue::Switch);
            }
            Turn(x) => self.turn_kit_page(x, false),
            Book => self.switch_drawer(true),
            PlanBench => {
                if self.dressing() {
                    self.arrange_pattern(crate::wardrobe::WORKBENCH)
                }
            }
            Reserve => self.switch_drawer(false),
            CastOff => self.cast_off(right, false),
            Slot(i) => self.slot(i, right),
            Get(k) => {
                if self.creative && k.article() == k {
                    *self.pack.selected_mut() = Stack::new(k, k.stack());
                    self.open(Pane::Play);
                    self.lift = 1.;
                }
            }
            Atlas(command) => self.book_command(command),
            TakeProduct if self.pane == Pane::Pack => self.take_product(),
            CycleOutput if self.pane == Pane::Pack => self.cycle_product(),
            ClearTable if self.pane == Pane::Pack => self.clear_worktable(),
            Craft(i) if self.pane == Pane::Pack && right => self.arrange_pattern(i),
            ClearTable | TakeProduct | CycleOutput => {}
            Craft(i) => {
                if let Some(recipe) = RECIPES.get(i) {
                    if recipe.near == Hearth && !self.creative {
                        self.start_firing(i, recipe);
                        return;
                    }
                    let near = self.station(recipe.near);
                    let made = self.pack.make(recipe, near, self.keys.shift());
                    if made > 0 {
                        self.tip(format!("Made  {made} × {}", recipe.product.name()));
                        self.cues.push(Cue::Craft);
                    } else if !near {
                        self.tip(format!("Work near a {}", recipe.near.name()));
                    } else {
                        self.tip("Check your materials and free space.");
                    }
                }
            }
            Quality(q) => self.prefs.quality = q.min(3),
            Radius(x) => {
                self.world.set_radius((self.prefs.radius + x).clamp(6, 18));
                self.prefs.radius = self.world.radius;
            }
            Fov(x) => self.prefs.fov = (self.prefs.fov + x).clamp(48, 94),
            Sensitivity(x) => self.prefs.sensitivity = (self.prefs.sensitivity + x).clamp(25, 240),
            Volume(d) => self.prefs.volume = (self.prefs.volume as i32 + d).clamp(0, 100) as u8,
            Hints => {
                self.prefs.hints = !self.prefs.hints;
                if self.prefs.hints {
                    self.intro = 9.;
                }
            }
            Weather => {
                self.prefs.weather = !self.prefs.weather;
                self.refresh_weather();
            }
            Recall => {
                if !matches!(self.pane, Pane::Play | Pane::Pause) {
                    return;
                }
                if self.recall > 0. {
                    self.open(Pane::Play);
                    if self.respawn() {
                        self.tip("Returned to the landing.");
                    }
                    self.recall = 0.;
                } else {
                    self.recall = 3.;
                    self.tip("Press again to return to the landing.");
                }
            }
        }
    }
    pub fn palette() -> Vec<Kind> {
        ALL.iter()
            .copied()
            .filter(|k| {
                k.article() == *k
                    && (k.placeable()
                        || matches!(k.class(), Class::Instrument | Class::Food | Class::Supply))
            })
            .collect()
    }
    pub fn slot(&mut self, i: usize, right: bool) {
        let size = self.pack.slots.len();
        if let Some(at) = crate::wardrobe::index(i) {
            self.outfit(at, right);
            return;
        }
        if self.pane == Pane::Pack
            && let Some(n) = crate::pack::on_table(i)
        {
            if !self.kit.accessible(n) {
                return;
            }
            if self.keys.shift() {
                self.pack.grid[n] = self.pack.add(self.pack.grid[n])
            } else {
                Pack::click(&mut self.pack.grid[n], &mut self.pack.hand, right);
            }
        } else if self.keys.shift() {
            if let Some(lock) = self.locker.and_then(|k| self.lockers.get_mut(&k)) {
                if i < size {
                    self.pack.slots[i] = put(lock, self.pack.slots[i]);
                } else if let Some(slot) = lock.get_mut(i - size) {
                    *slot = self.pack.add(*slot);
                }
            } else if i < size && !(self.dressing() && self.slip_on(i, false)) {
                self.pack.shift(i);
            }
        } else if i < size {
            Pack::click(&mut self.pack.slots[i], &mut self.pack.hand, right);
        } else if let Some(slot) = self
            .locker
            .and_then(|k| self.lockers.get_mut(&k))
            .and_then(|s| s.get_mut(i - size))
        {
            Pack::click(slot, &mut self.pack.hand, right);
        }
        self.cues.push(Cue::Switch);
    }
    pub(crate) fn damage(&mut self, n: f32) {
        if self.creative || self.player.immune > 0. || n <= 0. {
            return;
        }
        self.hurt = 0.8;
        self.cues.push(Cue::Hurt);
        let reduction = f32::from(self.pack.protection()) * 0.04;
        for worn in &mut self.pack.gear[..crate::wardrobe::LEFT] {
            worn.damage();
        }
        self.player.health = (self.player.health - n * (1. - reduction)).max(0.);
        self.player.immune = 0.72;
        if self.player.health <= 0. {
            self.open(Pane::Lost);
        }
    }
    pub(crate) fn respawn(&mut self) -> bool {
        self.fold();
        self.bearings.abroad = false;
        let Some(at) = self.quay() else {
            // Refuse to materialise inside a wall or an unbroken flood on a
            // severely altered chart. Do not silently excavate or grant gear.
            self.player.health = 0.;
            self.open(Pane::Lost);
            self.tip("No safe landing on this chart. No blocks changed.");
            return false;
        };
        self.player.p = at;
        self.player.carry = Vec3::ZERO;
        self.player.vel = Vec3::ZERO;
        self.player.flying = false;
        self.player.immune = 2.;
        self.player.air = 12.;
        self.player.yaw = -0.108;
        self.player.pitch = -0.062;
        self.progress = 0.;
        self.focus = None;
        self.populate();
        true
    }
    fn recover(&mut self) {
        let marked = self.berth.is_some();
        self.fold();
        self.player = Default::default();
        let home = self.wake_at_berth();
        if !home && !self.respawn() {
            return;
        }
        self.open(Pane::Play);
        self.notice = 0.;
        self.recall = 0.;
        self.submerged = 0.;
        self.hurt = 0.;
        self.aim();
        self.pending_save = true;
        self.arrivals = if home { 0. } else { 3. };
        if home {
            self.cues.push(Cue::Chime);
            self.tip("Safe at your berth   ·   Field kit retained");
        } else if marked {
            self.tip("Berth unavailable   ·   Returned to the landing");
        }
    }
    pub(crate) fn toss(&mut self, stack: Stack, delay: bool) {
        if stack.empty() {
            return;
        }
        let dir = self.player.look();
        self.drops.push(Drop {
            pos: within(self.player.eye() + dir * 0.42, PARCEL),
            carry: Vec3::ZERO,
            vel: dir * 4.4 + Vec3::Y * 1.6,
            stack,
            age: if delay { -1.15 } else { -0.3 },
        });
    }
    pub fn near_bell(&self) -> bool {
        self.player
            .p
            .distance(self.world.gate().as_vec3() + Vec3::splat(0.5))
            < 4.8
    }
    /// A first successful crossing tunes the player, not the inventory slot.
    /// The shore mask is saved in both the current and original file format.
    pub fn can_ring(&self) -> bool {
        self.creative || (self.visits & 6) != 0 || self.pack.count(Reed) > 0
    }
    fn begin_cross(&mut self) {
        if self.portal.is_some() {
            return;
        }
        if self.log.aboard {
            self.tip("Fold your skiff before ringing a tidebell.");
            return;
        }
        if !self.creative && !self.near_bell() {
            self.tip("Approach the gold mark on your dial.");
            return;
        }
        if !self.can_ring() {
            self.tip("Make a tuning fork in the field kit  ·  E");
            return;
        }
        self.spindle.cancel();
        self.portal = Some(self.world.realm.next());
        self.passage = 0.001;
        self.cues.push(Cue::Chime);
        self.keys = Controls::default();
        self.progress = 0.;
    }
    fn cross(&mut self, r: Realm) {
        let first = !self.creative && self.visits == 1;
        self.away[self.world.realm as usize] = std::mem::take(&mut self.drops);
        self.drops = std::mem::take(&mut self.away[r as usize]);
        self.world.cross(r, IVec2::ZERO);
        self.refresh_weather();
        self.visits |= 1 << (r as u8);
        if !self.respawn() {
            return;
        }
        self.dust.clear();
        self.arrivals = 3.4;
        self.hurt = 0.;
        self.submerged = 0.;
        self.pending_save = true;
        if first {
            self.tip("Attuned  ·  The bell will remember you, even without the fork.");
        }
    }
    fn key(&self, p: IVec3) -> [i32; 4] {
        [self.world.realm as i32, p.x, p.y, p.z]
    }
    pub(crate) fn context_target(&self) -> bool {
        !self.keys.shift()
            && self.focus.is_some_and(|h| {
                matches!(
                    h.k,
                    Bunk | Bush
                        | Store
                        | Bench
                        | Beacon
                        | Hearth
                        | Loom
                        | Iris
                        | IrisOpen
                        | Chute
                        | Tap
                        | Rotor
                        | Pipe
                )
            })
    }
    fn use_item(&mut self, interact: bool) {
        if self.portal.is_some() || self.pane != Pane::Play {
            return;
        }
        if self.log.aboard {
            if interact {
                self.answer_marker();
            } else {
                self.fold();
            }
            return;
        }
        if interact && self.near_marker().is_some() && self.keys.shift() {
            self.answer_marker();
            return;
        }
        self.aim();
        let item = self.pack.active();
        if (interact || self.context_target())
            && let Some(hit) = self.focus
            && hit.k.device()
        {
            self.configure(hit.p, hit.k);
            return;
        }
        if !self.keys.shift() {
            if let Some(hit) = self.focus {
                match hit.k {
                    Bunk => {
                        self.visit_berth(hit.p);
                        return;
                    }
                    Bush => {
                        self.reap(hit.p);
                        return;
                    }
                    Store => {
                        let key = self.key(hit.p);
                        self.lockers
                            .entry(key)
                            .or_insert_with(|| vec![Stack::default(); LOCKER]);
                        self.locker = Some(key);
                        self.open(Pane::Storage);
                        self.cues.push(Cue::Open);
                        return;
                    }
                    Beacon => {
                        self.begin_cross();
                        return;
                    }
                    Hearth if self.ready_basket(hit.p) => {
                        self.empty_basket(hit.p);
                        return;
                    }
                    Bench | Loom | Hearth => {
                        self.open(Pane::Pack);
                        self.kit.surface = hit.k;
                        self.page = match hit.k {
                            Hearth => 2,
                            Loom => 3,
                            _ => 0,
                        };
                        self.cues.push(Cue::Open);
                        return;
                    }
                    _ => {}
                }
            }
            if interact && self.near_bell() {
                self.begin_cross();
                return;
            }
        }
        match item.kind {
            Skiff => self.launch(),
            Berry if self.keys.shift() => self.sow(),
            Berry | Meal => {
                if self.player.food >= 19.95 && !self.creative {
                    self.tip("Already full.");
                    return;
                }
                self.player.food =
                    (self.player.food + if item.kind == Berry { 3. } else { 9. }).min(20.);
                if !self.creative {
                    self.pack.selected_mut().take(1);
                }
                self.cues.push(Cue::Eat);
                self.motion.begin(crate::hold::Gesture::Eat, item.kind);
                self.lift = 0.;
                self.swing = 0.;
            }
            Reed => self.begin_cross(),
            Flute => {
                self.whistle = 13.;
                self.cues.push(Cue::Call);
                self.swing = 1.;
                if !self.solved {
                    self.solved = true;
                    self.tip("Three shores, one song. The birds have heard you.");
                } else {
                    self.tip("The flock is listening.");
                }
            }
            k if crate::wardrobe::garment(k).is_some() => {
                self.lift = self.motion.exchange(item.kind);
                self.slip_on(self.pack.selected, true);
            }
            _ if interact => self.tip("Look at a bench, coffer, kiln, spindle, or tidebell."),
            _ if item.kind.placeable() => {
                if let Some(hit) = self.focus {
                    let p = if hit.k.sprig() {
                        hit.p
                    } else {
                        hit.p + hit.normal
                    };
                    let old = self.world.get(p);
                    if old.solid() || old.device() || item.kind.solid() && self.player.touches(p) {
                        return;
                    }
                    if (item.kind.solid() || item.kind == IrisOpen) && self.post_reserves(p) {
                        self.tip("Let Purl past before building here.");
                        return;
                    }
                    let support = self.world.get(p - IVec3::Y);
                    if item.kind.sprig() && (!support.solid() || support == Iris) {
                        return;
                    }
                    if self.world.edit(p, item.kind) {
                        let site = self.site(p);
                        if old.sprig() {
                            self.dislodge(p, old)
                        }
                        if matches!(item.kind, Seedling | BerryBloom) {
                            self.garden.insert(
                                site,
                                if item.kind == Seedling {
                                    0
                                } else {
                                    crate::tending::FLOWER
                                },
                            );
                        }
                        if !self.creative {
                            self.pack.selected_mut().take(1);
                        }
                        self.motion.begin(crate::hold::Gesture::Present, item.kind);
                        self.lift = 0.;
                        self.swing = 0.;
                        self.cues.push(Cue::Build);
                        self.burst(p.as_vec3() + Vec3::splat(0.5), item.kind.color(), 4);
                    }
                }
            }
            _ => {}
        }
    }
    fn mine(&mut self, dt: f32) {
        if !self.keys.left {
            self.progress = 0.0;
            self.dig_at = None;
            return;
        }
        let Some(hit) = self.focus else {
            self.progress = 0.;
            self.dig_at = None;
            return;
        };
        if self.dig_at != Some(hit.p) {
            self.progress = 0.;
            self.dig_at = Some(hit.p);
        }
        if crate::soundings::fixed(self.world.edition, self.world.realm, hit.p) {
            self.progress = 0.;
            if self.notice < 0.7 {
                self.tip("Survey benchmark    /    N   Almanac");
            }
            return;
        }
        if hit.k.solid() && self.post_reserves(hit.p) {
            self.progress = 0.;
            if self.notice < 0.7 {
                self.tip("Purl needs that footing.   Shift + P to call.");
            }
            return;
        }
        if hit.k.hardness() <= 0. {
            return;
        }
        let tool = self.pack.active().kind;
        if hit.k.needs_pick() && !self.creative && tool != Pick {
            self.progress = 0.;
            if self.notice < 0.7 {
                self.tip("Pick needed: two timber and three limestone.");
            }
            return;
        }
        let speed = hit.k.dig_speed(tool);
        let duration = if self.creative {
            1. / 9.
        } else {
            hit.k.hardness() / speed
        };
        let previous = self.progress * duration;
        let elapsed = (previous + dt).min(duration);
        self.progress = (elapsed / duration).min(1.);
        let (phase, contact) = swing_phase(duration, previous, elapsed);
        self.motion.strike(tool);
        self.lift = 0.;
        self.swing = 1. - phase;
        if contact {
            let at = self.player.eye() + self.player.look() * hit.dist;
            self.impact = Some((at, hit.normal.as_vec3(), 0.));
            if self.progress < 1. {
                self.burst(at, hit.k.color(), 3);
                self.cues.push(Cue::Chisel);
            }
        }
        if self.progress < 1. {
            return;
        }
        if hit.k == Hearth && self.fires.contains_key(&self.site(hit.p)) {
            self.tip("Collect this batch before moving the kiln.");
            self.keys.left = false;
            self.progress = 0.;
            return;
        }
        if hit.k == Store
            && self
                .lockers
                .get(&self.key(hit.p))
                .is_some_and(|s| s.iter().any(|v| !v.empty()))
        {
            self.tip("Empty the coffer before moving it.");
            self.keys.left = false;
            self.progress = 0.;
            return;
        }
        if self.world.edit(hit.p, Air) {
            self.sever_span(hit.p);
            if hit.k == Bunk
                && self
                    .berth
                    .is_some_and(|b| b.shore == self.world.realm && b.chest == hit.p.to_array())
            {
                self.berth = None;
                self.tip("Berth packed up   ·   Return at the landing");
            }
            let site = self.site(hit.p);
            self.garden.remove(&site);
            if hit.k.device() {
                self.choir.detach(site);
            }
            if hit.k == Store {
                self.lockers.remove(&site);
            }
            let above = hit.p + IVec3::Y;
            let plant = self.world.get(above);
            if plant.sprig() && self.world.edit(above, Air) {
                self.dislodge(above, plant);
            }
            let p = hit.p.as_vec3() + Vec3::splat(0.5);
            self.burst(p, hit.k.color(), 15);
            self.cues.push(Cue::Break);
            if !self.creative {
                let (k, n) = hit.k.loot();
                self.drops.push(Drop {
                    stack: Stack::new(k, n),
                    age: 0.,
                    pos: p,
                    carry: Vec3::ZERO,
                    vel: Vec3::Y * 1.9 - self.player.look() * 0.8,
                });
                if speed > 1. && self.pack.selected_mut().damage() {
                    self.tip("The tool wore out.");
                }
                self.player.food = (self.player.food - 0.027).max(0.);
            }
            self.progress = 0.0;
            self.dig_at = None;
            self.swing = 0.68;
        }
    }
    /// A plant replaced by construction or deprived of soil gives its
    /// harvest once. Keep it as a loose pickup if the pack has no room.
    pub(crate) fn dislodge(&mut self, p: IVec3, plant: Kind) {
        self.garden.remove(&self.site(p));
        if !self.creative {
            let (k, n) = plant.loot();
            self.drops.push(Drop {
                stack: Stack::new(k, n),
                age: 0.,
                pos: p.as_vec3() + Vec3::new(0.5, 1.05, 0.5),
                carry: Vec3::ZERO,
                vel: Vec3::Y * 1.6,
            });
        }
    }
    pub(crate) fn burst(&mut self, at: Vec3, c: u32, count: usize) {
        for _ in 0..count {
            let vel = Vec3::new(
                self.random() - 0.5,
                self.random() * 0.95,
                self.random() - 0.5,
            ) * 3.;
            let life = 0.28 + self.random() * 0.39;
            let size = 0.019 + self.random() * 0.057;
            let (pos, carry) = shifted(at, Vec3::ZERO, vel * 0.095, PARCEL);
            self.dust.push(Mote {
                pos,
                carry,
                vel,
                colour: c,
                life,
                age: 0.,
                size,
            });
        }
    }
    fn debris(&mut self, dt: f32) {
        let goal = self.player.p + Vec3::Y * 0.87;
        let mut took = None;
        for drop in &mut self.drops {
            drop.age += dt;
            // Do not simulate a parcel falling through an unloaded sector on
            // the other side of a passage. Keep the original expiry clock.
            if !self
                .world
                .chunks
                .contains_key(&key_at(drop.pos.floor().as_ivec3()))
            {
                continue;
            }
            let d = (goal - drop.pos) + (self.player.carry - drop.carry);
            if d.length_squared() < 9.4 && drop.age > 0.07 {
                drop.vel = d.normalize_or_zero() * 9.;
                if d.length_squared() < 0.46 {
                    let k = drop.stack.kind;
                    let old = drop.stack.n;
                    drop.stack = self.pack.add(drop.stack);
                    if old != drop.stack.n {
                        took = Some((k, old - drop.stack.n));
                    }
                }
            } else {
                drop.vel.y -= dt * 12.;
                let floor = drop.pos + Vec3::Y * (drop.vel.y * dt - 0.16);
                if drop.vel.y < 0. && self.world.get(floor.floor().as_ivec3()).solid() {
                    drop.vel *= 0.35;
                    drop.vel.y = 0.;
                }
                if self.world.get(drop.pos.floor().as_ivec3()) == Tide {
                    drop.vel.y = 0.84;
                }
            }
            for i in 0..3 {
                let step = advance(drop.pos[i], drop.carry[i], drop.vel[i] * dt, PARCEL);
                drop.pos[i] = step.point;
                drop.carry[i] = step.tail;
                if step.edge {
                    drop.vel[i] = 0.;
                }
            }
        }
        self.drops
            .retain(|d| !d.stack.empty() && d.pos.y > BASE as f32 - 2. && d.age < 360.);
        if let Some((k, n)) = took {
            self.tip(format!("+ {n}   {}", k.name()));
            self.cues.push(Cue::Collect);
        }
        for m in &mut self.dust {
            m.age += dt;
            (m.pos, m.carry) = shifted(m.pos, m.carry, m.vel * dt, PARCEL);
            m.vel.y -= dt * 7.8;
        }
        self.dust.retain(|m| m.age < m.life);
    }
    pub fn populate(&mut self) {
        self.wilds.arrival();
        self.fauna.clear();
        let base = self.player.p;
        for i in 0..19 {
            let theta = self.random() * std::f32::consts::TAU;
            let rad = if i < 2 {
                2.8 + i as f32 * 2.9
            } else {
                6. + self.random() * 26.
            };
            let mut pos = base + Vec3::new(rad * theta.cos(), 0., rad * theta.sin());
            if i == 0 {
                pos = base + Vec3::new(-1.7, 0., -4.9);
            }
            let style = if i < 7 {
                0
            } else if i < 13 {
                1
            } else {
                2
            };
            let ground = self
                .world
                .floor(pos.x.floor() as i32, pos.z.floor() as i32, base.y);
            let y = ground.unwrap_or(base.y as i32 - 1);
            if style == 0 && Wildlife::dry_feet(&self.world, pos).is_none() {
                continue;
            }
            pos.y = y.max(WATER) as f32
                + 1.
                + match style {
                    1 => 6. + self.random() * 6.,
                    2 => 0.7 + self.random() * 0.5,
                    _ => 0.,
                };
            let phase = self.random() * 9.;
            if style == 0
                && let Some(s) = &self.post
                && s.shore == self.world.realm
                && (i == 6 || s.at(pos).length_squared() < 0.85)
            {
                continue;
            }
            self.fauna.push(Wildlife {
                pos,
                carry: Vec3::ZERO,
                goal: pos,
                heading: theta,
                phase,
                timid: 0.,
                mood: 0.,
                style,
                resting: false,
            });
        }
    }
    fn swim_wild(&mut self, dt: f32) {
        let center = self.player.p;
        let t = self.time;
        let berries = self.pack.active().kind == Berry;
        for a in &mut self.fauna {
            a.phase += dt * (1. + a.timid);
            a.timid = (a.timid - dt * 1.25).max(0.);
            a.mood -= dt;
            if a.style == 0 && !a.ashore(&self.world, center) {
                continue;
            }
            let d = (a.pos - center) + (a.carry - self.player.carry);
            if a.style == 1 {
                let rad = if self.whistle > 0. {
                    2.6
                } else {
                    13. + (a.phase - t).sin() * 7.
                };
                let q = a.phase * 0.41 + (a.phase - t) * 4.;
                let altitude = if self.whistle > 0. {
                    2.6 + (q * 1.6).cos() * 0.44
                } else if self.world.realm == Realm::Hollow {
                    4.23 + q.sin() * 1.7
                } else {
                    9.5 + q.sin() * 3.
                };
                let goal = center + Vec3::new(q.cos() * rad, altitude, q.sin() * rad - 2.);
                let vel = ((goal - a.pos) + (self.player.carry - a.carry)).clamp_length_max(8.5);
                a.heading = vel.x.atan2(-vel.z);
                let (next, carry) = shifted(a.pos, a.carry, vel * dt, PARCEL);
                let open = |p: Vec3| !self.world.get(p.floor().as_ivec3()).solid();
                if open(next) {
                    a.pos = next;
                    a.carry = carry;
                } else {
                    // Search both ways around an arch rather than always
                    // climbing through the ceiling of a cave.
                    for shift in [Vec3::Y, -Vec3::Y, Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                        let test = shifted(a.pos, a.carry, shift * dt * 5.5, PARCEL);
                        if open(next + shift * 0.9) && open(test.0) {
                            (a.pos, a.carry) = test;
                            break;
                        }
                    }
                }
            } else {
                if berries && a.style == 0 && d.length_squared() < 7. * 7. && d.y.abs() < 2.4 {
                    let direction = Vec3::new(d.x, 0., d.z).normalize_or_zero();
                    a.goal = center + direction * 1.23;
                    a.mood = 0.65;
                    a.timid = 0.;
                    if d.length_squared() < 2.45 {
                        a.heading = (-d.x).atan2(d.z);
                    }
                } else if d.length_squared() < 1.8 && a.style == 0 {
                    a.timid = 1.;
                    a.goal = a.pos + d.normalize_or_zero() * 3.;
                    a.mood = 0.9;
                } else if a.mood <= 0. || d.length_squared() > 40. * 40. {
                    let q = a.phase * 3.43;
                    if a.style == 2 && d.length_squared() > 40. * 40. {
                        // Only the airborne moths follow the player out to sea.
                        (a.pos, a.carry) = shifted(
                            center,
                            self.player.carry,
                            Vec3::new(q.cos() * 12., 1.4, q.sin() * 12.),
                            PARCEL,
                        );
                    }
                    a.goal = a.pos + Vec3::new(q.sin() * 2.9, 0., q.cos() * 2.9);
                    a.mood = 3.8 + q.sin();
                }
                let mut v = (a.goal - a.pos) - a.carry;
                v.y = 0.;
                if v.length_squared() > 0.08 {
                    let look = v.x.atan2(-v.z);
                    a.heading += ((look - a.heading + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI)
                        * dt
                        * 8.;
                    let step = v.normalize()
                        * (if a.style == 0 {
                            0.77 + 2.6 * a.timid
                        } else {
                            1.1
                        })
                        * dt;
                    let (next, carry) = shifted(a.pos, a.carry, step, PARCEL);
                    let target = if a.style == 0 {
                        let Some(floor) = Wildlife::dry_feet(&self.world, next) else {
                            a.goal = a.pos;
                            continue;
                        };
                        if (floor - a.pos.y).abs() > 1.21 {
                            a.goal = a.pos;
                            continue;
                        }
                        floor
                    } else {
                        let h = self
                            .world
                            .floor(next.x.floor() as i32, next.z.floor() as i32, a.pos.y)
                            .unwrap_or(WATER)
                            .max(WATER);
                        h as f32 + 2.23 + (a.phase * 1.3).sin() * 0.39
                    };
                    a.pos = next;
                    a.carry = carry;
                    a.pos.y += (target - a.pos.y).clamp(-dt * 5.2, dt * 5.2);
                } else if a.style == 0
                    && let Some(y) = Wildlife::dry_feet(&self.world, a.pos)
                {
                    a.pos.y += (y - a.pos.y).clamp(-dt * 5.2, dt * 5.2);
                }
            }
        }
    }
    fn move_player(&mut self, dt: f32) {
        let key = |key| self.keys.has(key) as i32 as f32;
        let p = &mut self.player;
        let mut impact: f32 = 0.;
        let mut splash = false;
        let fwd = key(KeyW) - key(KeyS);
        let side = key(KeyD) - key(KeyA);
        let precise = self.keys.shift() && !p.flying;
        let stride = self.keys.ctrl() && fwd > 0.01 && p.food > 1.;
        let (s, c) = p.yaw.sin_cos();
        let direction =
            (Vec3::new(s, 0., -c) * fwd + Vec3::new(c, 0., s) * side).normalize_or_zero();
        let in_water = self.world.wet_sample(p.p, p.carry, Vec3::Y * 0.65);
        if p.swim != in_water {
            splash = true;
        }
        p.swim = in_water;
        let head = self.world.wet_sample(p.eye(), p.carry, Vec3::ZERO);
        self.submerged += (head as i32 as f32 - self.submerged) * dt * 14.;
        if !self.creative {
            if head {
                p.air = (p.air - dt).max(0.);
            } else {
                p.air = (p.air + dt * 4.).min(12.)
            }
            if p.air <= 0. {
                impact = 2.;
            }
        }
        let running = stride && !precise && !in_water;
        p.sprint += (running as i32 as f32 - p.sprint) * dt * 6.8;
        p.crouch += (precise as i32 as f32 - p.crouch) * dt * 13.;
        let speed = if p.flying {
            if running { 22. } else { 9. }
        } else if in_water {
            3.1
        } else if precise {
            1.63
        } else if running {
            6.16
        } else {
            4.38
        };
        let acceleration = if p.floor || p.flying {
            19.
        } else if in_water {
            9.
        } else {
            5.8
        };
        let blend = 1. - (-dt * acceleration).exp();
        p.vel.x += (direction.x * speed - p.vel.x) * blend;
        p.vel.z += (direction.z * speed - p.vel.z) * blend;
        let auto = key(Space) > 0.0;
        p.coyote = if p.floor {
            0.094
        } else {
            (p.coyote - dt).max(0.)
        };
        p.jump_buffer = (p.jump_buffer - dt).max(0.);
        // The spring pads hold rock, soil and shore sand, not the smooth
        // sail net, dressed boards, or the polished orchard foundations.
        let try_grip =
            !p.flying && auto && !precise && fwd > 0. && self.pack.active().kind == Grips;
        let grip = try_grip
            && [0.065, 0.64, 1.31].into_iter().any(|offset| {
                let at = cell(p.p, p.carry, direction * (HALF + 0.14) + Vec3::Y * offset);
                matches!(
                    self.world.get(at),
                    Limestone
                        | Shingle
                        | Loam
                        | Slate
                        | Basalt
                        | Ochre
                        | Sand
                        | Turf
                        | Sward
                        | Path
                        | Velvet
                        | Frost
                )
            });
        p.cling += ((grip as i32 as f32) - p.cling) * dt * 18.;
        if p.flying {
            p.vel.y += ((key(Space) - self.keys.shift() as i32 as f32) * speed - p.vel.y) * blend;
        } else if grip {
            // Use the ordinary per-axis collision sweep, never a position
            // snap. Releasing either control releases the grip immediately.
            p.vel.y = 4.18;
            p.floor = false;
            p.coyote = 0.;
            p.jump_buffer = 0.;
        } else if in_water {
            let swim = if auto {
                4.2
            } else if precise {
                -4.
            } else {
                -1.1
            };
            p.vel.y += (swim - p.vel.y) * dt * 8.;
            // A body afloat at y = surface - 0.65 cannot ordinarily clear
            // even a flush bank. Give a small push at an exposed low lip.
            if auto && !head && fwd > 0. && p.vel.y >= 0. {
                let (lip, lip_tail) = shifted(p.p, p.carry, direction * (HALF + 0.11), BOOTS);
                let top = (p.p + Vec3::Y * 0.65).y.floor() + 1.;
                let rise = top - p.p.y;
                if rise <= 0.78
                    && blocked_at(&self.world, lip, lip_tail)
                    && !blocked_at(&self.world, lip + Vec3::Y * (rise + 0.01), lip_tail)
                {
                    p.vel.y = p.vel.y.max(6.7);
                }
            }
        } else {
            if (auto || p.jump_buffer > 0.) && p.coyote > 0. {
                p.vel.y = 8.14;
                p.floor = false;
                p.coyote = 0.;
                p.jump_buffer = 0.;
                if !self.creative {
                    p.food = (p.food - 0.022).max(0.)
                }
            }
            p.vel.y = (p.vel.y - 24.8 * dt).max(-35.);
        }
        let was_grounded = p.floor;
        p.floor = false;
        for axis in [0, 2, 1] {
            let movement = p.vel[axis] * dt;
            if movement.abs() < 0.0000001 {
                continue;
            }
            let start = p.p[axis];
            let rest = p.carry[axis];
            let trial = |f: f32| advance(start, rest, movement * f, BOOTS);
            let mut step = trial(1.);
            let mut probe = p.p;
            probe[axis] = step.point;
            let mut probe_tail = p.carry;
            probe_tail[axis] = step.tail;
            if precise
                && was_grounded
                && axis != 1
                && !in_water
                && p.vel.y <= 0.
                && !blocked_at(&self.world, probe - Vec3::Y * 0.06, probe_tail)
            {
                p.vel[axis] = 0.;
                continue;
            }
            if blocked_at(&self.world, probe, probe_tail) {
                if axis == 1 && movement < 0. {
                    p.floor = true;
                    if !was_grounded && !p.swim && !p.flying {
                        p.land = (-p.vel.y / 15.).min(1.);
                        // A stretched sail will catch a missed jump, not a
                        // terminal dive off a tower. Stone is still unforgiving.
                        let net = self.world.get(cell(p.p, p.carry, -Vec3::Y * 0.25)) == Sail;
                        if p.vel.y < -13.6 && !(net && p.vel.y >= -20.) {
                            impact = impact.max((p.vel.y.abs() - 12.) * 0.72);
                        }
                    }
                }
                // Clamp to the last legal point, even when crossing from
                // negative to positive grid coordinates.
                let mut low = 0.;
                let mut high = 1.;
                for _ in 0..10 {
                    let mid = (low + high) * 0.5;
                    let candidate = trial(mid);
                    probe[axis] = candidate.point;
                    probe_tail[axis] = candidate.tail;
                    if blocked_at(&self.world, probe, probe_tail) {
                        high = mid
                    } else {
                        low = mid
                    }
                }
                step = trial(low);
                p.vel[axis] = 0.;
            }
            if step.edge {
                p.vel[axis] = 0.;
            }
            p.p[axis] = step.point;
            p.carry[axis] = step.tail;
        }
        p.land = (p.land - dt * 4.8).max(0.);
        p.immune = (p.immune - dt).max(0.);
        let travel = Vec2::new(p.vel.x, p.vel.z).length();
        let step = if grip {
            p.vel.y.max(0.)
        } else if p.floor || in_water {
            travel
        } else {
            0.
        };
        p.moving += ((step / 4.).min(1.) - p.moving) * dt * 9.;
        let last = p.stride;
        p.stride = (p.stride + step * dt * 1.98).rem_euclid(std::f32::consts::TAU);
        if last.sin().signum() != p.stride.sin().signum() && step > 0.5 {
            self.cues.push(if grip {
                Cue::Chisel
            } else if p.swim {
                Cue::Water
            } else {
                Cue::Steps
            });
        }
        if !self.creative {
            p.food = (p.food - dt * (0.0028 + step * if running { 0.005 } else { 0.0011 })).max(0.);
            p.regain += dt;
            if p.regain >= 4. {
                if p.food > 14. && p.health < 20. {
                    p.health = (p.health + 1.).min(20.);
                    p.food -= 0.44;
                }
                if p.food < 0.04 && p.health > 1. {
                    impact = impact.max(1.);
                }
                p.regain = 0.;
            }
        }
        if p.p.y < BASE as f32 - 5. {
            if self.creative {
                self.respawn();
            } else {
                self.open(Pane::Lost);
            }
            return;
        }
        if splash {
            self.cues.push(Cue::Water);
            self.burst(self.player.p + Vec3::Y * 0.7, 0x9fe5e3, 17);
        }
        self.damage(impact);
    }
    fn fixed(&mut self, dt: f32) {
        advance_age(&mut self.time, &mut self.age_carry[0], dt);
        if self.during_title {
            self.swim_wild(dt);
            return;
        }
        advance_age(&mut self.played, &mut self.age_carry[1], dt);
        // Count only active steps. Title, pause, inventory and the night
        // watch must not advance this; a portal can defer a due write.
        self.save_steps = self.save_steps.saturating_add(1);
        self.clock = (self.clock + dt / 920.).fract();
        self.refresh_weather();
        self.hurt = (self.hurt - dt * 1.62).max(0.);
        self.intro = (self.intro - dt).max(0.);
        self.arrivals = (self.arrivals - dt).max(0.);
        self.whistle = (self.whistle - dt).max(0.);
        self.impact = self
            .impact
            .and_then(|(p, n, t)| (t + dt < 0.125).then_some((p, n, t + dt)));
        self.swing = (self.swing - dt * 3.48).max(0.);
        self.motion.step(dt, self.keys.left, self.swing);
        self.support.step(dt, false, 0.);
        self.greeting = if self.keys.left || self.keys.right || self.lift > 0. {
            0.
        } else {
            (self.greeting - dt * 1.53).max(0.)
        };
        self.lift = (self.lift - dt * crate::hold::EQUIP_RATE).max(0.);
        self.place_timer -= dt;
        if self.log.aboard || self.portal.is_some() {
            self.spindle.cancel();
        }
        if let Some(realm) = self.portal {
            self.passage = (self.passage + dt * 1.9).min(1.);
            if self.passage >= 1. {
                self.cross(realm);
                self.portal = None;
            }
            return;
        }
        self.passage = (self.passage - dt * 1.4).max(0.);
        self.wake.echo = (self.wake.echo - dt).max(0.);
        if self.log.aboard {
            self.sail_step(dt)
        } else {
            self.move_player(dt);
        }
        self.water_motion(dt);
        if self.pane != Pane::Play {
            return;
        }
        self.aim();
        self.reel_step(dt);
        if !self.log.aboard {
            self.mine(dt);
        }
        if !self.log.aboard
            && self.keys.right
            && self.place_timer <= 0.
            && self.pack.active().kind.placeable()
        {
            // A held build button sweeping over an interactive block must
            // neither operate it accidentally nor place through its face.
            if self.context_target() {
                self.keys.right = false;
            } else {
                self.use_item(false);
                self.place_timer = 0.18;
            }
        }
        self.fire_step(dt);
        self.garden_step(dt);
        self.choir_step(dt);
        self.sediment_step();
        self.debris(dt);
        self.swim_wild(dt);
        self.post_step();
        self.wild_step();
        if self.save_steps >= 35 * 120 {
            self.pending_save = true;
        }
    }
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0., 0.125);
        self.notice = (self.notice - dt).max(0.);
        self.recall = (self.recall - dt).max(0.);
        if self.in_kit() {
            self.kit_age += dt;
        }
        self.world.stream(self.player.p);
        if self.pane == Pane::Watch {
            self.tick_watch(dt);
            return;
        }
        if self.pane != Pane::Play && !self.during_title {
            return;
        }
        self.acc += dt;
        while self.acc >= STEP {
            self.acc -= STEP;
            if self.pane == Pane::Play || self.during_title {
                self.fixed(STEP);
            }
        }
    }
}

/// Contact times are derived from material hardness and tool speed rather
/// than a second independent clock. A short hold keeps the impact visible
/// at 30 Hz; even a fragile sprig or a final hit produces just one cue.
fn swing_phase(duration: f32, previous: f32, elapsed: f32) -> (f32, bool) {
    const IMPACT: f32 = 0.32;
    if elapsed >= duration {
        return (IMPACT, true);
    }
    if duration < 0.205 {
        return (elapsed / duration * IMPACT, false);
    }
    let start = 0.0875;
    if elapsed < start {
        return (elapsed / start * IMPACT, false);
    }
    let interval = (duration - start) / ((duration - start) / 0.31).round().max(1.);
    let beat = ((elapsed - start) / interval).floor();
    let at = start + beat * interval;
    let u = (elapsed - at) / interval;
    ((IMPACT + u).fract(), previous < at)
}

/// The movement solver tests the floor of *rounded body edges*, inclusive.
/// Reversing the subtraction is not equivalent in f32: at z = 26.706 the
/// leading edge rounds to 27 even though 27 - z is slightly above HALF.
/// Use these same integer bounds for moving, building, lifts and recovery.
#[derive(Clone, Copy)]
struct BodyCells {
    low: IVec3,
    high: IVec3,
}
impl BodyCells {
    fn at(p: Vec3, carry: Vec3) -> Self {
        Self {
            low: cell(p, carry, Vec3::new(-HALF, 0.0001, -HALF)),
            high: cell(p, carry, Vec3::new(HALF, HEIGHT - 0.0001, HALF)),
        }
    }
    fn rounded(p: Vec3) -> Self {
        Self {
            low: (p + Vec3::new(-HALF, 0.0001, -HALF)).floor().as_ivec3(),
            high: (p + Vec3::new(HALF, HEIGHT - 0.0001, HALF))
                .floor()
                .as_ivec3(),
        }
    }
    fn contains(self, cell: IVec3) -> bool {
        cell.cmpge(self.low).all() && cell.cmple(self.high).all()
    }
    fn iter(self) -> impl Iterator<Item = IVec3> {
        let Self { low, high } = self;
        (low.x..=high.x).flat_map(move |x| {
            (low.z..=high.z).flat_map(move |z| (low.y..=high.y).map(move |y| IVec3::new(x, y, z)))
        })
    }
}
pub fn blocked(world: &World, p: Vec3) -> bool {
    blocked_at(world, p, Vec3::ZERO)
}
fn blocked_at(world: &World, p: Vec3, carry: Vec3) -> bool {
    BodyCells::at(p, carry)
        .iter()
        .any(|cell| world.get(cell).solid())
}

/// A fifth-edition chart may have been saved after a lift shut *through*
/// the traveller. Repair only a closed lift, in memory. A solid wall, a
/// failed health check or an invalid chart must never become a free escape.
pub fn free_closed_lift(world: &mut World, player: &Player) {
    let body = BodyCells::at(player.p, player.carry);
    let mut leaves = Vec::new();
    for at in body.iter() {
        match world.get(at) {
            Iris => leaves.push(at),
            other if other.solid() => return,
            _ => {}
        }
    }
    for at in leaves {
        if world.get(at) != Iris {
            continue;
        }
        let mut bottom = at;
        while matches!(world.get(bottom - IVec3::Y), Iris | IrisOpen) {
            bottom -= IVec3::Y;
        }
        let mut part = bottom;
        while matches!(world.get(part), Iris | IrisOpen) {
            if world.get(part) == Iris {
                world.edit(part, IrisOpen);
            }
            part += IVec3::Y;
        }
    }
}

#[cfg(test)]
mod detent_checks {
    use super::*;
    #[test]
    fn detents_conserve_trackpad_travel_and_discard_a_stale_gesture() {
        let mut d = Detents::default();
        for chunks in [1, 2, 4, 5, 7, 9, 15, 32, 63] {
            d = Detents::default();
            let y = 2. / chunks as f32;
            assert_eq!((0..chunks).map(|_| d.push(Pane::Play, y)).sum::<i32>(), 2);
            assert_eq!((0..chunks).map(|_| d.push(Pane::Play, -y)).sum::<i32>(), -2);
        }
        for y in [f32::INFINITY, f32::NAN, f32::NEG_INFINITY, 0., 0.9] {
            assert_eq!(d.push(Pane::Play, y), 0)
        }
        assert_eq!(d.push(Pane::Play, -0.5), 0);
        assert_eq!(d.push(Pane::Play, -0.75), -1);
        assert_eq!(d.push(Pane::Play, -0.75), -1);
        assert_eq!(d.push(Pane::Pack, 0.92), 0);
        assert_eq!(d.push(Pane::Play, 0.5), 0);
        d.advance(Pane::Play, 0.3);
        assert_eq!(d.push(Pane::Play, 0.7), 0);
        d.advance(Pane::Pack, 0.);
        assert_eq!(d.push(Pane::Play, 0.7), 0);
        assert_eq!(d.push(Pane::Play, -10.), -4);
        assert_eq!(d.push(Pane::Play, -0.9), 0);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn wheel_fraction_ends_at_pane_transition_not_next_frame() {
        let mut g = Game::new(SEED, false);
        let inventory = g.pack.slots.clone();
        for pane in [
            Pane::Pack,
            Pane::Storage,
            Pane::Pause,
            Pane::Chart,
            Pane::Journal,
            Pane::Desk,
            Pane::Atlas,
            Pane::Index,
            Pane::Settings,
            Pane::Almanac,
            Pane::Watch,
            Pane::Lost,
            Pane::Title,
        ] {
            for (pocket, direction, next) in [(8, -1., 0), (0, 1., 8)] {
                g.select(pocket);
                g.scroll(direction * 0.75);
                g.open(pane);
                g.open(Pane::Play);
                g.scroll(direction * 0.25);
                assert_eq!(g.pack.selected, pocket, "{pane:?} initial residual");
                g.scroll(direction * 0.75);
                assert_eq!(g.pack.selected, next, "{pane:?} fresh detent");
                assert_eq!(g.pack.slots, inventory);
            }
        }
    }
    use super::*;
    fn run(g: &mut Game, n: u32, hz: u32) {
        for _ in 0..n {
            g.tick(1. / hz as f32);
        }
    }
    #[test]
    fn both_faces_of_all_axes_match_the_solver_at_adjacent_floats() {
        let mut g = Game::new(SEED, false);
        g.world.fill(5);
        let mut cases = 0;
        for (x, z) in [
            (5, 27),
            (-5, 27),
            (-27, -5),
            (27, -5),
            (0, 0),
            (16, -16),
            (-16, 16),
        ] {
            let cell = IVec3::new(x, 43, z);
            for axis in 0..3 {
                let base = cell.as_vec3()[axis];
                let contacts = if axis == 1 {
                    [base - (HEIGHT - 0.0001), base + 1. - 0.0001]
                } else {
                    [base - HALF, base + 1. + HALF]
                };
                for edge in contacts {
                    for sample in [
                        edge.next_down().next_down(),
                        edge.next_down(),
                        edge,
                        edge.next_up(),
                        edge.next_up().next_up(),
                    ] {
                        let mut p = cell.as_vec3() + Vec3::new(0.5, 0.1, 0.5);
                        p[axis] = sample;
                        g.player.p = p;
                        g.world.edit(cell, Iris);
                        let would_block = blocked(&g.world, p);
                        assert_eq!(
                            g.player.touches(cell),
                            would_block,
                            "touch vs motion at {p:?} / {cell:?}"
                        );
                        g.world.edit(cell, IrisOpen);
                        assert!(!blocked(&g.world, p));
                        g.choir_step(0.125);
                        assert_eq!(
                            g.world.get(cell) == IrisOpen,
                            would_block,
                            "closure at {p:?} / {cell:?}"
                        );
                        assert!(!blocked(&g.world, p), "crush at {p:?} / {cell:?}");
                        cases += 1;
                    }
                }
            }
            g.world.edit(cell, Air);
        }
        assert_eq!(cases, 210);
    }
    #[test]
    fn a_mixed_wall_and_lift_never_becomes_an_escape_hatch() {
        let mut g = Game::new(SEED, false);
        let cell = IVec3::new(5, 43, 27);
        let p = Vec3::new(5.714438, 42.9999, 26.706);
        g.world.edit(cell, Iris);
        g.world.edit(cell + IVec3::Y, Boards);
        free_closed_lift(
            &mut g.world,
            &Player {
                p,
                ..Player::default()
            },
        );
        assert!(blocked(&g.world, p));
        assert_eq!(g.world.get(cell), Iris);
        assert_eq!(g.world.get(cell + IVec3::Y), Boards);
    }
    #[test]
    fn expedition_can_return_ashore_on_earned_grips_but_cannot_walk_up_the_rock() {
        for (gear, hz) in [(Air, 30), (Grips, 24), (Grips, 60), (Grips, 120)] {
            let mut g = Game::new(SEED, false);
            g.world.fill(5);
            g.player.p = Vec3::new(0.5, 4., -17.35);
            g.player.yaw = std::f32::consts::PI;
            if gear == Grips {
                g.pack.add(Stack::new(Grips, 1));
            }
            g.press(KeyW, true);
            g.press(Space, true);
            let mut climbed = false;
            for _ in 0..hz * 7 {
                g.tick(1. / hz as f32);
                assert!(!blocked(&g.world, g.player.p));
                if g.player.p.y >= 15.98 && g.player.p.z > -10. {
                    climbed = true;
                    break;
                }
            }
            assert_eq!(
                climbed,
                gear == Grips,
                "At {} Hz, {gear:?}: {:?}",
                hz,
                g.player.p
            );
        }
    }

    fn cliff(material: Kind, overhang: bool) -> Game {
        let mut g = Game::new(SEED, false);
        g.world.fill(4);
        for x in -2..=2 {
            for z in -2..=6 {
                // A fixed shallow pool, not unsupported sand floating over
                // the island. Keep the y=31 beach and y=32 lip under test.
                g.world.edit(IVec3::new(x, 30, z), Limestone);
                g.world.edit(IVec3::new(x, 31, z), Sand);
                if z < 2 {
                    for y in 32..=40 {
                        g.world.edit(IVec3::new(x, y, z), material);
                    }
                } else {
                    g.world.edit(IVec3::new(x, 32, z), Tide);
                }
            }
            if overhang {
                g.world.edit(IVec3::new(x, 38, 2), Limestone);
            }
        }
        g.player.p = Vec3::new(0.5, 32.20, 3.8);
        g.player.floor = false;
        g.player.yaw = 0.;
        g.press(KeyW, true);
        g.press(Space, true);
        g
    }

    #[test]
    fn bare_swimmer_vaults_a_flush_lip_with_no_gear() {
        for hz in [24, 30, 60, 120] {
            let mut g = cliff(Air, false);
            for x in -2..=2 {
                for z in -2..=1 {
                    g.world.edit(IVec3::new(x, 32, z), Sand);
                }
            }
            run(&mut g, hz + hz / 4, hz);
            assert!(
                g.player.p.z < 1.6 && g.player.p.y >= 32.99,
                "At {hz}Hz: {:?}",
                g.player.p
            );
        }
    }

    #[test]
    fn grips_reject_timber_and_obey_overhangs_and_release() {
        let mut rig = cliff(Boards, false);
        rig.pack.add(Stack::new(Grips, 1));
        run(&mut rig, 100, 30);
        assert!(rig.player.p.y < 34. && rig.player.p.z >= 2.29 && rig.player.cling < 0.01);
        let mut rig = cliff(Limestone, true);
        rig.pack.add(Stack::new(Grips, 1));
        run(&mut rig, 100, 30);
        let at = rig.player.p;
        assert!(
            at.y > 36.2 && at.y + HEIGHT <= 38.001 && rig.player.cling > 0.95,
            "{at:?}"
        );
        assert!(!blocked(&rig.world, at));
        rig.press(Space, false);
        run(&mut rig, 30, 30);
        assert!(rig.player.p.y < 33.2 && rig.player.cling < 0.01);
    }

    #[test]
    fn reefed_approach_never_places_ground_wildlife_on_brine_or_the_hull() {
        let mut g = Game::new(SEED, false);
        g.world.fill(7);
        g.log.aboard = true;
        let mut animal = g.fauna.iter().find(|a| a.style == 0).copied().unwrap();
        animal.pos = Vec3::new(0.5, 16., 8.5);
        animal.goal = animal.pos;
        animal.mood = 0.;
        g.fauna = vec![animal; 7];
        for (i, a) in g.fauna.iter_mut().enumerate() {
            a.phase = i as f32 * 0.9;
        }
        // Move the centre to The Narrows, West Shoal and back via the
        // frame-8034 reefed approach; simulate each leg at the real step.
        let mut moved = 0;
        for (x, z) in [
            (11.5, -35.5),
            (-11.5, -63.5),
            (-33.5, -41.5),
            (-5.28, -27.69),
        ] {
            let start = g.player.p;
            let end = Vec3::new(x, 5.02, z);
            for tick in 1..=600 {
                g.player.p = start.lerp(end, tick as f32 / 600.);
                let prior = g.fauna.iter().map(|a| a.pos).collect::<Vec<_>>();
                g.swim_wild(STEP);
                for (a, old) in g.fauna.iter().zip(prior) {
                    if a.resting {
                        continue;
                    }
                    assert!(a.grounded(&g.world), "Lost its footing: {:?}", a.pos);
                    if old.distance(a.pos) > 3. {
                        moved += 1;
                        assert!(a.pos.distance(g.player.p) > 21.);
                    }
                }
            }
        }
        assert!(moved > 0);
        // With no loaded refuge, hide rather than invent dry land. A
        // suitable coast must bring the same population back, not clones.
        let land = std::mem::take(&mut g.world.chunks);
        g.swim_wild(STEP);
        assert!(g.fauna.iter().all(|a| a.resting));
        g.world.chunks = land;
        g.player.p = HOME;
        for _ in 0..240 {
            g.swim_wild(STEP);
        }
        assert_eq!(g.fauna.len(), 7);
        assert!(g.fauna.iter().all(|a| !a.resting && a.grounded(&g.world)));
    }
    #[test]
    fn dry_refuge_rejects_brine_even_above_the_waterline() {
        let mut g = Game::new(SEED, false);
        let q = HOME.floor().as_ivec3();
        g.world.edit(q - IVec3::Y, Loam);
        g.world.edit(q, Air);
        assert_eq!(Wildlife::dry_feet(&g.world, HOME), Some(16.));
        assert!(g.world.edit(q, Tide));
        assert_eq!(Wildlife::dry_feet(&g.world, HOME), None);
    }
    #[test]
    fn removed_soil_never_leaves_a_floating_or_disappearing_harvest() {
        for (crop, n) in [(Seedling, 1), (BerryBloom, 1), (Bush, 3)] {
            let mut g = Game::new(SEED, false);
            let dirt = IVec3::new(0, 16, 3);
            let plant = dirt + IVec3::Y;
            g.world.edit(dirt, Loam);
            g.world.edit(plant, crop);
            g.garden.insert(g.site(plant), 0);
            g.focus = Some(Hit {
                p: dirt,
                k: Loam,
                dist: 2.,
                normal: IVec3::Z,
            });
            g.keys.left = true;
            g.mine(1.0);
            g.garden_step(0.26);
            assert!(g.garden.is_empty());
            assert_eq!(g.world.get(plant), Air);
            let berries: u16 = g
                .drops
                .iter()
                .filter(|d| d.stack.kind == Berry)
                .map(|d| d.stack.n)
                .sum();
            assert_eq!(berries, n);
        }
    }
    #[test]
    fn stable_movement_across_present_intervals() {
        let mut end = vec![];
        for hz in [30u32, 60, 120] {
            let mut game = Game::new(SEED, false);
            game.press(KeyW, true);
            run(&mut game, hz, hz);
            assert!(game.player.p.z < 1.6);
            assert!(!blocked(&game.world, game.player.p));
            end.push(game.player.p);
        }
        assert!(end[0].distance(end[2]) < 0.05);
    }
    #[test]
    fn mine_collect_replace_and_avoid_suffocation() {
        let mut g = Game::prepared(SEED);
        g.player.face(Vec3::new(0.5, 15.9, 3.5));
        g.aim();
        let target = g.focus.unwrap();
        g.select(2);
        g.click(true, true);
        run(&mut g, 7, 60);
        g.click(true, false);
        assert!(g.world.get(target.p) == Air);
        run(&mut g, 36, 60);
        assert!(g.pack.count(target.k) > 0);
        g.select(3);
        g.click(false, true);
        g.click(false, false);
        assert_eq!(g.world.get(target.p), Boards);
        g.player.pitch = -1.55;
        g.use_item(false);
        assert!(!blocked(&g.world, g.player.p));
    }
    #[test]
    fn void_fall_and_rescue() {
        let mut g = Game::new(SEED, false);
        g.cross(Realm::Orchard);
        g.player.p = Vec3::new(0.5, BASE as f32 - 2.1, 0.5);
        run(&mut g, 60, 60);
        assert_eq!(g.pane, Pane::Lost);
        g.press(Space, true);
        run(&mut g, 60, 60);
        assert_eq!(g.pane, Pane::Play);
        assert!(g.player.p.y > 0.);
        assert!(!blocked(&g.world, g.player.p));
    }
    #[test]
    fn shift_braking_obeys_ledge() {
        let mut g = Game::new(SEED, false);
        g.player.yaw = 0.;
        let p = g.player.p.floor().as_ivec3();
        for n in 1..=4 {
            for h in 1..=4 {
                g.world.edit(p - IVec3::Z * n - IVec3::Y * h, Air);
            }
        }
        g.press(ShiftLeft, true);
        g.press(KeyW, true);
        run(&mut g, 120, 60);
        assert!(g.player.floor);
        assert!(g.player.p.z > 4.7);
        assert!((g.player.p.y - 16.).abs() < 0.01);
        g.press(ShiftLeft, false);
        run(&mut g, 35, 60);
        assert!(g.player.p.y < 15.);
    }
    #[test]
    fn pack_close_with_full_inventory_is_lossless() {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.pack.slots.fill(Stack::new(Boards, 64));
        g.pack.hand = Stack::new(Pearl, 10);
        g.open(Pane::Pause);
        assert!(g.pack.hand.empty());
        assert_eq!(g.drops.len(), 1);
        assert_eq!(g.drops[0].stack, Stack::new(Pearl, 10));
    }
    #[test]
    fn tools_and_gate_requirements() {
        let mut g = Game::new(SEED, false);
        g.player.p = Vec3::new(4.5, 16., -3.5);
        g.begin_cross();
        assert!(g.portal.is_none());
        g.pack.add(Stack::new(Boards, 2));
        g.pack.add(Stack::new(Amber, 1));
        g.pack.add(Stack::new(Fibre, 2));
        g.action(Action::Craft(3), false);
        g.action(Action::Craft(11), false);
        assert_eq!(g.pack.count(Reed), 1);
        for realm in [Realm::Hollow, Realm::Orchard, Realm::Sound] {
            g.player.p = g.world.gate().as_vec3() + Vec3::new(0.5, 0., 3.5);
            g.press(KeyF, true);
            run(&mut g, 90, 60);
            assert_eq!(g.world.realm, realm);
        }
        assert_eq!(g.visits, 7);
    }
}
