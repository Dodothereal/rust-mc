//! The Lantern Sound pilot book. Three tones and a return channel.
//! A skiff always lives in the kit, even underway. There is no second,
//! separately serialized vehicle to strand, clone, or leave across shores.
use crate::{
    catalogue::Kind::{Skiff, Tide},
    render::View,
    sim::Action,
    sim::{Cue, Game},
    terrain::{Realm, WATER, smooth},
    world::World,
};
use glam::{Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
use winit::keyboard::KeyCode::*;

pub const LEVEL: f32 = WATER as f32 + 1.;
pub const BUOYS: [Vec2; 4] = [
    vec2(11.5, -35.5),
    vec2(-11.5, -63.5),
    vec2(-33.5, -41.5),
    vec2(-10.5, -24.5),
];
pub const CALLSIGNS: [&str; 4] = ["East Spit", "The Narrows", "West Shoal", "Pilot House"];
pub const PIGMENTS: [u32; 4] = [0xe87946, 0x71dacc, 0xcc93e9, 0xfdd46e];
pub const TOUCH: f32 = 4.9;

// The saved chart excludes ephemeral camera and visual effects.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Logbook {
    pub aboard: bool,
    pub heading: f32,
    pub marks: u8,
    pub raised: bool,
    pub sailed: f64,
    pub camera: bool,
    pub reefed: bool,
    pub pin: Option<[i32; 2]>,
}
impl Default for Logbook {
    fn default() -> Self {
        Self {
            aboard: false,
            heading: 0.,
            marks: 0,
            raised: false,
            sailed: 0.,
            camera: true,
            reefed: false,
            pin: None,
        }
    }
}
impl Logbook {
    pub fn valid(&self, realm: Realm, solved: bool, workshop: bool) -> bool {
        (!self.aboard || realm == Realm::Sound)
            && self.marks <= 7
            && (!self.raised || self.marks == 7)
            && (self.marks == 0 || solved || workshop)
            && self.sailed.is_finite()
            && self.sailed >= 0.
            && self.heading.is_finite()
            && self.heading.abs() < 10000.
            && self
                .pin
                .is_none_or(|[x, z]| (-54..=54).contains(&x) && (-91..=17).contains(&z))
    }
    pub fn lit(&self, i: usize) -> bool {
        if i == 3 {
            self.raised
        } else {
            self.marks & (1 << i) != 0
        }
    }
    pub fn next(&self) -> Option<usize> {
        (0..4).find(|&i| !self.lit(i))
    }
}
#[derive(Default)]
pub struct Motion {
    pub sail: f32,
    pub bank: f32,
    pub trail: [[f32; 4]; 12],
    pub tail: [Vec2; 12],
    pub drift: [Vec2; 4],
    arm: [Vec2; 4],
    pub camera: f32,
    pub slap: f32,
    pub echo: f32,
    pub source: usize,
    pub cursor: Option<[i32; 2]>,
}
pub fn planar(v: Vec3) -> Vec2 {
    vec2(v.x, v.z)
}
pub fn horizontal(angle: f32) -> Vec2 {
    vec2(angle.sin(), -angle.cos())
}
pub fn wind(t: f32) -> Vec2 {
    horizontal(
        1.34 + 0.87 * (t * 0.041).sin() + 0.47 * (t * 0.062).cos() + 0.083 * (t * 0.37).sin(),
    )
}
/// Conservative disc independent of heading: the skiff can always turn away.
/// Test the brine line, hull, rider's head and top spar. Missing chunks are
/// treated as solid, as in the normal player's collision resolver.
#[cfg(test)]
pub fn channel(world: &World, at: Vec2) -> bool {
    clear_channel(world, at, Vec2::ZERO)
}
pub fn clear_channel(world: &World, location: Vec2, residual: Vec2) -> bool {
    if world.realm != Realm::Sound {
        return false;
    }
    let origin = (location / crate::meridian::INNER).as_ivec2() * crate::meridian::INNER as i32;
    let at = (location - origin.as_vec2()) + residual;
    let min = (at - Vec2::splat(1.18)).floor().as_ivec2();
    let max = (at + Vec2::splat(1.18)).floor().as_ivec2();
    for x in min.x..=max.x {
        for z in min.y..=max.y {
            let lo = vec2(x as f32, z as f32);
            if at.distance_squared(at.clamp(lo, lo + Vec2::ONE)) > 1.18 * 1.18 {
                continue;
            }
            let (x, z) = (x + origin.x, z + origin.y);
            if world.get(glam::ivec3(x, WATER, z)) != Tide
                || (WATER + 1..=WATER + 4).any(|h| world.get(glam::ivec3(x, h, z)).solid())
            {
                return false;
            }
        }
    }
    true
}
impl Game {
    pub fn chart_key(&mut self, code: winit::keyboard::KeyCode) {
        let map_cell = |point: Vec2| point.floor().as_ivec2().to_array();
        let here = map_cell(planar(self.player.p));
        let pt = self.wake.cursor.or(self.log.pin).unwrap_or(here);
        let step = if self.keys.shift() { 8 } else { 1 };
        let [mut x, mut z] = pt;
        match code {
            ArrowUp => z -= step,
            ArrowDown => z += step,
            ArrowLeft => x -= step,
            ArrowRight => x += step,
            Home => [x, z] = here,
            Tab => {
                let i = BUOYS.iter().position(|&b| map_cell(b) == pt);
                [x, z] = map_cell(
                    BUOYS[i.map_or_else(
                        || self.log.next().unwrap_or(0),
                        |n| (n + if self.keys.shift() { 3 } else { 1 }) % 4,
                    )],
                );
            }
            Enter | NumpadEnter | Space => {
                if let Some(target) = self.wake.cursor.or(if let Action::Pin(a) = self.hover {
                    Some(a)
                } else {
                    None
                }) {
                    self.action(Action::Pin(target), false);
                    return;
                }
            }
            _ => return,
        }
        self.wake.cursor = Some([x.clamp(-54, 54), z.clamp(-91, 17)]);
    }
    pub fn point_at_sea(&self) -> Option<Vec2> {
        if self.world.realm != Realm::Sound {
            return None;
        }
        if let Some([x, z]) = self.log.pin {
            return Some(vec2(x as f32 + 0.5, z as f32 + 0.5));
        }
        if self.log.aboard {
            return self.log.next().map(|i| BUOYS[i]);
        }
        None
    }
    pub fn near_marker(&self) -> Option<usize> {
        if self.world.realm != Realm::Sound || (self.player.p.y - LEVEL).abs() > 3.5 {
            return None;
        }
        BUOYS
            .iter()
            .position(|&v| planar(self.player.p).distance_squared(v) < TOUCH * TOUCH)
    }
    pub fn launch(&mut self) {
        let p = &self.player;
        if self.world.realm != Realm::Sound {
            self.tip("Take the folding skiff to Lantern Sound.");
            return;
        }
        if !(LEVEL - 2.65..=LEVEL + 0.34).contains(&p.p.y)
            || !clear_channel(&self.world, planar(p.p), planar(p.carry))
            || p.flying
        {
            self.tip("Swim into open water. Right-click just below the surface.");
            return;
        }
        self.log.aboard = true;
        self.log.heading = p.yaw;
        self.wake.camera = 0.;
        self.wake.sail = 0.04;
        self.player.p.y = LEVEL + 0.02;
        self.player.vel = Vec3::ZERO;
        self.player.floor = false;
        self.player.swim = false;
        self.player.crouch = 0.;
        self.player.air = 12.;
        self.player.land = 0.;
        self.player.moving = 0.;
        self.player.pitch = self.player.pitch.clamp(-0.4, 0.15);
        self.progress = 0.;
        self.focus = None;
        self.keys.left = false;
        self.cues.push(Cue::Open);
        // Keep notices free of coaching. While a notice is still visible,
        // the player may hide the separate, live-controls strip with F2.
        self.tip("Under sail");
    }
    pub fn fold(&mut self) {
        if !self.log.aboard {
            return;
        }
        self.log.aboard = false;
        self.wake.camera = 0.;
        self.wake.sail = 0.;
        self.player.vel *= 0.3;
        self.keys.left = false;
        self.keys.right = false;
        self.cues.push(Cue::Water);
        self.tip("Skiff folded.");
    }
    pub fn answer_marker(&mut self) {
        let Some(i) = self.near_marker() else {
            self.tip("Within five blocks of a buoy, press F to sound its note.");
            return;
        };
        if !self.solved && !self.creative {
            self.tip("Play the pearl whistle once to learn the song.    G   Notes");
            return;
        }
        if i == 3 && self.log.marks != 7 {
            self.tip("Find all three voices before returning to Pilot House.    M   Chart");
            return;
        }
        if self.wake.echo > 1.2 {
            return;
        }
        self.wake.source = i;
        self.wake.echo = 2.;
        self.cues.push(Cue::Buoy(i as u8));
        if i == 3 {
            self.log.raised = true;
            self.whistle = 13.;
            self.tip("The beacon burns again. Your sail now catches a following wind.");
        } else {
            self.log.marks |= 1u8 << i;
            if self.log.marks == 7 {
                self.tip("All three voices. Answer the gold buoy by the pier.");
            } else {
                self.tip(format!(
                    "{}    /    {} of 3 voices",
                    CALLSIGNS[i],
                    self.log.marks.count_ones()
                ));
            }
        }
        if let Some([x, z]) = self.log.pin
            && BUOYS[i].distance(vec2(x as f32 + 0.5, z as f32 + 0.5)) < TOUCH
        {
            self.log.pin = None;
        }
        self.pending_save = true;
    }

    /// Keep a short world-space history. A turn leaves its old wake behind,
    /// and the last of the bubbles can outlive a stop or a folded boat.
    pub fn water_motion(&mut self, dt: f32) {
        let now = planar(self.player.p);
        if self.world.realm != Realm::Sound {
            self.wake.trail = [[0.; 4]; 12];
            self.wake.tail = [Vec2::ZERO; 12];
            self.wake.drift = [Vec2::ZERO; 4];
            self.wake.arm = [Vec2::ZERO; 4];
            return;
        }
        let speed = planar(self.player.vel).length();
        let underway = self.log.aboard && speed > 0.35;
        if underway && (self.time - self.wake.trail[0][2] > 0.103 || self.wake.trail[0][3] <= 0.) {
            self.wake.trail.rotate_right(1);
            self.wake.tail.rotate_right(1);
            self.wake.tail[0] = planar(self.player.carry);
            self.wake.trail[0] = [now.x, now.y, self.time, speed];
        }
        if !underway && self.time - self.wake.trail[0][2] > 1.6 {
            self.wake.trail = [[0.; 4]; 12];
            self.wake.tail = [Vec2::ZERO; 12];
        }
        // A fender chooses its side on approach and keeps it through the
        // pass, so a change of heading cannot snap it across the bows.
        for (i, &at) in BUOYS.iter().enumerate() {
            let away = at - now;
            let d = away.length();
            let fender = &mut self.wake.arm[i];
            let beside = self.log.aboard && d < 2.8;
            let target = if beside {
                if fender.length_squared() < 0.5 {
                    let side = horizontal(self.log.heading).perp();
                    *fender = if away.dot(side) < 0. { -side } else { side };
                }
                let s = smooth((2.8 - d) * 0.74);
                *fender * (1.28 - away.dot(*fender)).clamp(0., 2.15) * s
            } else {
                *fender = Vec2::ZERO;
                Vec2::ZERO
            };
            let gain = if beside { 29. } else { 3. };
            self.wake.drift[i] = self.wake.drift[i].lerp(target, 1. - (-gain * dt).exp());
        }
    }
    pub fn gallery(&self) -> [f32; 4] {
        use crate::terrain::TOWER;
        if self.log.raised
            && self.world.realm == Realm::Sound
            && self.world.get(glam::ivec3(TOWER.x, 28, TOWER.y)) == crate::catalogue::Kind::Amber
        {
            [TOWER.x as f32 + 0.5, 28.8, TOWER.y as f32 + 0.5, 1.]
        } else {
            [0.; 4]
        }
    }
    pub fn sail_step(&mut self, dt: f32) {
        if self.pack.count(Skiff) == 0 || self.world.realm != Realm::Sound {
            self.fold();
            return;
        }
        let sign = |k| self.keys.has(k) as i32 as f32;
        let brake = self.keys.shift();
        let steer = sign(KeyD) - sign(KeyA);
        let throttle = if brake { 0. } else { sign(KeyW) - sign(KeyS) };
        let p = &mut self.player;
        p.yaw = (p.yaw + steer * 1.58 * dt).rem_euclid(TAU);
        let diff = (p.yaw - self.log.heading + PI).rem_euclid(TAU) - PI;
        let rudder = if throttle.abs() > 0.01 || steer != 0. {
            (diff * 5.2).clamp(-2.78, 2.78)
        } else {
            0.
        };
        self.log.heading = (self.log.heading + rudder * dt).rem_euclid(TAU);
        let forward = horizontal(self.log.heading);
        let tail = wind(self.time).dot(forward);
        let speed = if throttle < 0. {
            3.4
        } else if self.log.reefed {
            4.0
        } else if self.log.raised {
            12.2 + tail * 1.45
        } else {
            8.8 + tail * 2.35
        };
        let aim = throttle * speed;
        let force = if brake {
            11.
        } else if throttle == 0. {
            1.62
        } else {
            2.35
        };
        let v = planar(p.vel).lerp(forward * aim, 1. - (-force * dt).exp());
        let mut next = planar(p.p);
        let mut delta = Vec2::ZERO;
        let mut bumped = false;
        for axis in [0, 1] {
            let component = axis * 2;
            let step = crate::meridian::advance(
                next[axis],
                p.carry[component],
                v[axis] * dt,
                crate::meridian::HULL,
            );
            let mut probe = next;
            probe[axis] = step.point;
            // Do not mistake a sub-ulp displacement for a collision or
            // zero speed. Steering and inertia use the accepted distance.
            let mut residual = planar(p.carry);
            residual[axis] = step.tail;
            let unchanged = step.point == next[axis] && step.tail == p.carry[component];
            if unchanged || clear_channel(&self.world, probe, residual) {
                next = probe;
                p.carry[component] = step.tail;
                delta[axis] = step.used;
            } else if v[axis].abs() > 0.6 {
                bumped = true;
            }
        }
        if bumped && self.wake.slap < 0.05 && v.length() > 2.2 {
            self.cues.push(Cue::Build);
            self.wake.slap = 0.6;
        }
        p.carry.y = 0.;
        p.p = vec3(next.x, LEVEL + 0.02, next.y);
        p.vel = vec3(delta.x, 0., delta.y) / dt;
        p.air = (p.air + dt * 4.).min(12.);
        p.sprint += (p.vel.length() * 0.065 - p.sprint) * dt * 5.;
        p.food = (p.food - dt * 0.002).max(0.);
        self.submerged = (self.submerged - dt * 7.).max(0.);
        self.log.sailed += f64::from(delta.length());
        let waking = delta.length() / dt;
        self.wake.slap = (self.wake.slap - dt).max(0.);
        if waking > 1.2 && self.wake.slap <= 0. {
            self.cues.push(Cue::Water);
            self.wake.slap = (1.03 - waking * 0.055).max(0.38);
        }
        self.wake.sail += dt
            * 4.
            * ((if self.log.reefed {
                0.2
            } else {
                0.5 + 0.5 * throttle.max(0.)
            }) - self.wake.sail);
        self.wake.bank +=
            dt * 5. * ((-rudder * 0.047 * waking * 0.13).clamp(-0.18, 0.18) - self.wake.bank);
        self.wake.camera =
            (self.wake.camera + dt * if self.log.camera { 2.25 } else { -2.95 }).clamp(0., 1.);
    }

    /// The follow camera is swept from the helmsman's head, never from a
    /// previous pose across a wall. Zoom uses the ordinary deck camera.
    pub fn sailing_view(&self, view: &mut View) {
        let p = &self.player;
        let roll = (self.time * 2.7).sin() * 0.054;
        view.eye.y += roll - 0.28;
        let f = horizontal(self.log.heading);
        let offset = (-f.perp() * 0.247 - f * 0.172) * (1. - smooth(self.wake.camera));
        view.slide(vec3(offset.x, 0., offset.y));
        let speed = p.vel.length().min(14.);
        let at = planar((p.p - view.origin) + p.carry);
        view.keel = [at.x, at.y, self.log.heading, speed];
        if self.keys.has(KeyC) {
            return;
        }
        let blend = smooth(self.wake.camera);
        if blend <= 0. {
            return;
        }
        let pitch = (p.pitch - 0.178).clamp(-1.22, -0.062);
        let aft = Vec3::new(
            -p.yaw.sin() * pitch.cos(),
            -pitch.sin(),
            p.yaw.cos() * pitch.cos(),
        );
        let mut back = 0.;
        for i in 1..=28 {
            let d = i as f32 * 0.225 * blend;
            let probe = aft * d;
            if [
                Vec3::ZERO,
                Vec3::X * 0.24,
                -Vec3::X * 0.24,
                Vec3::Y * 0.24,
                -Vec3::Y * 0.24,
                Vec3::Z * 0.24,
                -Vec3::Z * 0.24,
            ]
            .iter()
            .any(|offset| self.world.get(view.cell(probe + *offset)).solid())
            {
                break;
            }
            back = d;
        }
        view.slide(aft * back);
        view.forward = view
            .forward
            .lerp(-aft, (back / 4.).clamp(0., 1.))
            .normalize_or_zero();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pack::Stack,
        sim::{Pane, STEP},
        terrain::SEED,
    };
    fn water() -> Game {
        let mut g = Game::new(SEED, false);
        g.player.p = vec3(0.5, 4., -25.5);
        g.player.yaw = 0.;
        g.pack.add(Stack::new(Skiff, 1));
        g
    }
    #[test]
    fn chart_keys_can_route_each_note_and_cannot_leave_the_sheet() {
        let mut g = water();
        let tap = |g: &mut Game, k| {
            g.press(k, true);
            g.press(k, false);
        };
        tap(&mut g, KeyM);
        assert_eq!(g.pane, Pane::Chart);
        for b in BUOYS {
            tap(&mut g, Tab);
            tap(&mut g, Enter);
            assert_eq!(g.point_at_sea(), Some(b));
        }
        g.press(ShiftLeft, true);
        for _ in 0..20 {
            tap(&mut g, ArrowUp);
            tap(&mut g, ArrowRight);
        }
        g.press(ShiftLeft, false);
        tap(&mut g, Space);
        assert_eq!(g.log.pin, Some([54, -91]));
        tap(&mut g, KeyX);
        assert_eq!(g.log.pin, None);
        tap(&mut g, Home);
        tap(&mut g, Enter);
        assert_eq!(g.log.pin, Some([0, -26]));
        tap(&mut g, KeyM);
        assert_eq!(g.pane, Pane::Play);
    }
    #[test]
    fn wake_bends_in_world_space_and_fenders_choose_one_side_per_pass() {
        let mut g = water();
        g.launch();
        g.press(KeyW, true);
        for _ in 0..110 {
            g.tick(STEP);
        }
        let start = g.wake.trail[3];
        assert!(start[3] > 0.);
        g.press(KeyD, true);
        for _ in 0..30 {
            g.tick(STEP);
        }
        assert!(g.wake.trail.contains(&start));
        assert_ne!(g.wake.trail[0][0], start[0]);
        g.fold();
        for _ in 0..205 {
            g.tick(STEP);
        }
        assert_eq!(g.wake.trail, [[0.; 4]; 12]);
        g.log.aboard = true;
        g.log.heading = 0.0;
        g.player.p = vec3(BUOYS[0].x - 0.01, LEVEL, BUOYS[0].y);
        g.water_motion(STEP);
        let side = g.wake.arm[0];
        g.player.p.x += 0.1;
        g.log.heading = PI;
        g.water_motion(STEP);
        assert!(side.dot(g.wake.drift[0]) > 0.);
    }
    #[test]
    fn look_ahead_hits_land_without_entering_it_and_reverses() {
        let mut g = water();
        g.player.yaw = PI;
        g.click(false, true);
        g.click(false, false);
        assert!(g.log.aboard);
        g.press(KeyW, true);
        for _ in 0..780 {
            g.tick(STEP);
            assert!(channel(&g.world, planar(g.player.p)));
            assert!(!crate::sim::blocked(&g.world, g.player.p));
        }
        assert!(g.player.p.z > -22.);
        let z = g.player.p.z;
        g.press(KeyW, false);
        g.press(KeyS, true);
        for _ in 0..280 {
            g.tick(STEP);
        }
        assert!(g.player.p.z < z - 4.);
        g.press(KeyQ, true);
        assert_eq!(g.pack.count(Skiff), 1);
        assert!(g.drops.is_empty());
        g.click(false, true);
        g.click(false, false);
        assert!(!g.log.aboard);
        g.press(KeyQ, false);
        g.press(KeyQ, true);
        assert_eq!(g.pack.count(Skiff), 0);
        assert_eq!(g.drops.len(), 1);
    }
    #[test]
    fn the_channel_remains_open_and_the_three_tones_can_be_earned() {
        let mut g = water();
        g.world.fill(7);
        g.launch();
        for i in [3, 0, 1, 2, 3] {
            let at = BUOYS[i];
            g.player.p = vec3(at.x, LEVEL, at.y);
            assert!(channel(&g.world, at), "{at:?}");
            g.press(KeyF, true);
            g.press(KeyF, false);
            if i == 3 && g.log.marks == 7 {
                assert!(g.log.raised);
                break;
            }
            assert!(!g.log.raised);
            if i == 3 && g.log.marks == 0 {
                g.solved = true;
                g.press(KeyF, true);
                g.press(KeyF, false);
                assert!(!g.log.raised);
                continue;
            }
            assert_eq!(g.log.marks.count_ones(), i as u32 + 1);
            for _ in 0..125 {
                g.tick(STEP);
            }
        }
    }
    #[test]
    fn dry_land_does_not_consume_or_duplicate_the_kit() {
        let mut g = Game::new(SEED, false);
        g.pack.add(Stack::new(Skiff, 1));
        g.click(false, true);
        g.click(false, false);
        assert!(!g.log.aboard);
        assert_eq!(g.pack.count(Skiff), 1);
        assert_eq!(g.pane, Pane::Play);
    }
}
