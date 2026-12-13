//! The Leaf Post. One real skipper, one physical route, one indivisible crop.
//! The companion does not belong to the roaming wildlife pool; following,
//! stowing and hand-off never reroll it near the camera or grant free stock.
use crate::{
    catalogue::Kind::{self, *},
    meridian::{cell, on_chart},
    pack::Stack,
    sim::{Cue, Game, Wildlife},
    terrain::{BASE, Chunk, Edition, Realm, TOP, key_at},
    world::World,
};
use glam::{IVec3, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[cfg(test)]
#[path = "post_tests.rs"]
mod tests;
const MID: Vec3 = vec3(0.5, 0., 0.5);
const REACH: f32 = 3.45;
const SEND: f32 = 16.;
const GATHER: u8 = 106;
pub const STOW: u8 = 62;
const SETTLE: u8 = 27;
const CARDINAL: [IVec3; 4] = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X];
type Cell = [i32; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sling {
    None,
    Woven,
    Full,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Order {
    Heel,
    Stay,
    Gather { bush: Cell, reached: u8 },
    Stow { bush: Cell, tick: u8 },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Crossing {
    to: Cell,
    tick: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Post {
    pub shore: Realm,
    pub feet: Cell,
    edge: Option<Crossing>,
    // First meet: keep the exact local sub-cell offset, then ease onto
    // the centreline. Never snap to a neighbouring tile at recruitment.
    landing: [f32; 3],
    settling: u8,
    pub order: Order,
    pub sling: Sling,
    heading: f32,
    phase: f32,
    pub stuck: bool,
    rest: u8,
    greet: u8,
}

// A paid falling body temporarily owns the air it enters. It is
// neither a floor nor a clear corridor until the voxel commits. Treat
// it as an impassable cell only for route choice and first meetings.
fn traversable_cell(world: &World, p: IVec3) -> Kind {
    if world.reserve_sand(p) {
        Tide
    } else {
        world.get(p)
    }
}
fn inside(p: IVec3) -> bool {
    (BASE + 1..=TOP).contains(&p.y) && on_chart(p.x, p.z)
}
fn clear(k: Kind) -> bool {
    k == Air || k == IrisOpen || k.sprig()
}
fn ground(k: Kind) -> bool {
    k.solid() && !k.canopy() && !matches!(k, Bed | Beacon | Iris)
}
fn foothold(get: &mut impl FnMut(IVec3) -> Kind, p: IVec3) -> bool {
    inside(p) && clear(get(p)) && ground(get(p - IVec3::Y))
}
fn corridor(get: &mut impl FnMut(IVec3) -> Kind, from: IVec3, to: IVec3) -> bool {
    let v = (to - from).abs();
    if v.x + v.z != 1 || v.y > 1 || !foothold(get, to) {
        return false;
    }
    if v.y > 0 {
        // The ascent is vertical first; the descent is horizontal first.
        // Never diagonally cut the lip or a low overhead beam.
        let lower = if to.y > from.y { from } else { to };
        if !clear(get(lower + IVec3::Y)) {
            return false;
        }
    }
    true
}
fn duration(a: IVec3, b: IVec3) -> u8 {
    if a.y == b.y { 25 } else { 48 }
}
fn beside(p: IVec3, b: IVec3) -> bool {
    let v = (p - b).abs();
    v.y == 0 && v.x + v.z == 1
}
fn smooth(v: f32) -> f32 {
    v * v * (3. - 2. * v)
}
fn label(delta: Vec3) -> f32 {
    delta.x.atan2(-delta.z)
}

// The first hop of a deterministic shortest safe walk. Cells higher or
// lower than one tile never appear in the graph. The 4k work ceiling is
// independent of render distance or map size.
fn find(world: &World, start: IVec3, goal: IVec3, harvest: bool) -> Option<IVec3> {
    let here = |p: IVec3| {
        if harvest {
            beside(p, goal)
        } else {
            let d = (p - goal).abs();
            d.x+d.z<=1 && d.y<=1
                // Don't settle directly underneath a bridge, or call a
                // solid wall a successful reunion.
                && (p.y==goal.y || clear(world.get(if p.y<goal.y{p+IVec3::Y}else{goal+IVec3::Y})))
        }
    };
    if here(start) {
        return Some(start);
    }
    if (goal - start).abs().max_element() > 40 {
        return None;
    }
    let mut visit = HashSet::with_capacity(96);
    let mut q = VecDeque::with_capacity(32);
    q.push_back((start, start, 0u8));
    visit.insert(start);
    while let Some((at, first, d)) = q.pop_front() {
        if d >= 54 || visit.len() > 4096 {
            break;
        }
        for step in CARDINAL {
            let flat = at + step;
            for dy in [0, 1, -1] {
                let next = flat.with_y(flat.y + dy);
                if harvest && next == goal {
                    continue;
                }
                if visit.contains(&next) || !corridor(&mut |p| traversable_cell(world, p), at, next)
                {
                    continue;
                }
                let first = if d == 0 { next } else { first };
                if here(next) {
                    return Some(first);
                }
                visit.insert(next);
                q.push_back((next, first, d + 1));
            }
        }
    }
    None
}

impl Post {
    fn new(world: &World, a: &Wildlife) -> Option<Self> {
        if a.style != 0 || a.resting || !a.grounded(world) {
            return None;
        }
        let feet = cell(a.pos, a.carry, Vec3::Y * 0.02);
        if world.get(feet) == IrisOpen {
            return None;
        }
        let offset = (a.pos - feet.as_vec3()) + a.carry - MID;
        let post = Self {
            shore: world.realm,
            feet: feet.to_array(),
            edge: None,
            landing: offset.to_array(),
            settling: SETTLE,
            order: Order::Heel,
            sling: Sling::None,
            heading: a.heading.rem_euclid(std::f32::consts::TAU),
            phase: a.phase.rem_euclid(200.),
            stuck: false,
            rest: 0,
            greet: 90,
        };
        (post.shape() && post.room(&mut |p| traversable_cell(world, p))).then_some(post)
    }
    fn base(&self) -> IVec3 {
        IVec3::from_array(self.feet)
    }
    fn shape(&self) -> bool {
        let p = self.base();
        let delta = Vec3::from_array(self.landing);
        if !inside(p)
            || !(0. ..=std::f32::consts::TAU).contains(&self.heading)
            || !(0. ..=200.).contains(&self.phase)
            || self.settling > SETTLE
            || self.rest > 60
            || self.greet > 90
            || !delta.is_finite()
            || delta.x.abs() > 0.50001
            || delta.z.abs() > 0.50001
            || delta.y.abs() > 0.021
            || (self.settling == 0 && delta != Vec3::ZERO)
            || (self.settling != 0 && self.edge.is_some())
        {
            return false;
        }
        if let Some(edge) = self.edge {
            let b = IVec3::from_array(edge.to);
            if !inside(b) || edge.tick >= duration(p, b) {
                return false;
            }
            let diff = (b - p).abs();
            if diff.x + diff.z != 1 || diff.y > 1 || (edge.tick > 0 && !self.aligned(b - p)) {
                return false;
            }
        }
        if let Order::Gather { bush, reached } = self.order {
            let b = IVec3::from_array(bush);
            if self.sling != Sling::Woven
                || !inside(b)
                || b.y >= TOP
                || reached >= GATHER
                || (reached != 0 && (self.edge.is_some() || self.settling != 0 || !beside(p, b)))
            {
                return false;
            }
        }
        if let Order::Stow { bush, tick } = self.order {
            let b = IVec3::from_array(bush);
            if self.sling != Sling::Full
                || !inside(b)
                || b.y >= TOP
                || !beside(p, b)
                || self.edge.is_some()
                || self.settling != 0
                || self.stuck
                || self.rest != 0
                || tick >= STOW
            {
                return false;
            }
        }
        true
    }
    // While settling, reserve the exact side cells reached by the shell.
    fn outskirts(&self) -> impl Iterator<Item = IVec3> + '_ {
        let p = self.base();
        let [x, _, z] = self.landing;
        (-1..=1)
            .flat_map(move |a| (-1..=1).map(move |b| (a, b)))
            .filter_map(move |(a, b)| {
                let overlaps = |d: i32, n: f32| d == 0 || d as f32 * n > 0.035;
                (self.settling != 0 && (a != 0 || b != 0) && overlaps(a, x) && overlaps(b, z))
                    .then_some(p + IVec3::new(a, 0, b))
            })
    }
    fn room(&self, get: &mut impl FnMut(IVec3) -> Kind) -> bool {
        let p = self.base();
        if !foothold(get, p) {
            return false;
        }
        if let Some(e) = self.edge
            && !corridor(get, p, IVec3::from_array(e.to))
        {
            return false;
        }
        if let Order::Stow { bush, .. } = self.order
            && !clear(get(IVec3::from_array(bush)))
        {
            return false;
        }
        self.outskirts()
            .all(|q| inside(q) && clear(get(q)) && get(q) != IrisOpen)
    }
    pub fn valid(&self, visits: u8, seed: u32, edition: Edition, edits: &[(Cell, Kind)]) -> bool {
        if !self.shape() || visits & (1 << self.shore as u8) == 0 {
            return false;
        }
        // Validate even when this particular shore isn't active. Materialize
        // only the deterministic columns' own chunks, never a second world.
        let mut chunks = HashMap::new();
        self.room(&mut |p| {
            if let Some((_, k)) = edits.iter().rev().find(|(q, _)| *q == p.to_array()) {
                return *k;
            }
            chunks
                .entry(key_at(p))
                .or_insert_with(|| Chunk::for_chart(key_at(p), self.shore, seed, edition))
                .at(p.x, p.y, p.z)
        })
    }
    pub(crate) fn reserves(&self, p: IVec3) -> bool {
        let a = self.base();
        let b = self.edge.map_or(a, |e| IVec3::from_array(e.to));
        p == a
            || p == b
            || p == a - IVec3::Y
            || p == b - IVec3::Y
            || (a.y != b.y
                && p == if a.y < b.y {
                    a + IVec3::Y
                } else {
                    b + IVec3::Y
                })
            || matches!(self.order, Order::Stow { bush, .. } if bush == p.to_array())
            || self.outskirts().any(|q| p == q)
    }
    /// Relative to a nearby origin *before* adding small motion. Even
    /// on the outer meridian, a single 120 Hz step remains visible.
    pub fn at(&self, origin: Vec3) -> Vec3 {
        let a = self.base();
        let middle = (a.as_vec3() - origin) + MID;
        if self.settling != 0 {
            return middle
                + Vec3::from_array(self.landing) * smooth(self.settling as f32 / SETTLE as f32);
        }
        let Some(e) = self.edge else {
            return middle;
        };
        let b = IVec3::from_array(e.to);
        let tick = e.tick as f32;
        let delta = (b - a).as_vec3();
        let (xz, y) = if delta.y > 0. {
            (((tick - 20.) / 28.).max(0.), (tick / 20.).min(1.))
        } else if delta.y < 0. {
            ((tick / 28.).min(1.), ((tick - 28.) / 20.).max(0.))
        } else {
            let t = tick / duration(a, b) as f32;
            (t, t)
        };
        middle + delta.with_y(0.) * smooth(xz) + Vec3::Y * delta.y * smooth(y)
    }
    pub fn moving(&self) -> bool {
        self.edge.is_some() || self.settling != 0
    }
    pub fn trail(&self) -> (Vec3, Vec3) {
        let Some(edge) = self.edge else {
            return (Vec3::ZERO, Vec3::ZERO);
        };
        let origin = self.base();
        (
            self.at(origin.as_vec3()) - MID,
            (IVec3::from_array(edge.to) - origin).as_vec3(),
        )
    }
    pub fn pose(&self, origin: Vec3) -> Wildlife {
        let pos = self.at(origin);
        Wildlife {
            pos,
            carry: Vec3::ZERO,
            goal: if self.moving() { pos + Vec3::X } else { pos },
            heading: self.heading,
            phase: self.phase,
            timid: 0.,
            mood: 0.,
            style: 0,
            resting: false,
        }
    }
    pub fn job_progress(&self) -> f32 {
        let n = match self.order {
            Order::Gather { reached, .. } => reached as f32,
            Order::Stow { tick, .. } => GATHER as f32 + tick as f32,
            _ => 0.,
        };
        n / (GATHER as f32 + STOW as f32)
    }
    pub fn pluck(&self) -> f32 {
        if let Order::Gather { reached, .. } = self.order {
            (reached as f32 / GATHER as f32 * std::f32::consts::PI).sin()
        } else {
            0.
        }
    }
    pub fn spring(&self) -> f32 {
        if let Some(e) = self.edge
            && e.to[1] != self.feet[1]
        {
            (e.tick as f32 * std::f32::consts::PI / 48.).sin()
        } else {
            0.
        }
    }
    pub fn bob(&self) -> f32 {
        (self.greet as f32 / 90. * std::f32::consts::PI).sin()
    }
    fn aligned(&self, delta: IVec3) -> bool {
        (label(delta.as_vec3()) - self.heading).cos() > 0.99999
    }
    fn turn(&mut self, delta: Vec3) {
        if delta.x.abs() + delta.z.abs() < 0.001 {
            return;
        }
        let pi = std::f32::consts::PI;
        let angle = (label(delta) - self.heading + pi).rem_euclid(2. * pi) - pi;
        self.heading = (self.heading + angle.clamp(-0.15, 0.15)).rem_euclid(2. * pi);
    }
    fn direct(&mut self, order: Order) {
        self.order = order;
        self.stuck = false;
        self.rest = 0;
        self.greet = 90;
    }
    fn step(&mut self, g: &mut Game) {
        if g.world.realm != self.shore || !self.room(&mut |q| g.world.get(q)) {
            return;
        }
        self.greet = self.greet.saturating_sub(1);
        self.phase = (self.phase + if self.moving() { 0.0145 } else { 0.0075 }).rem_euclid(200.);
        if self.settling != 0 {
            self.settling -= 1;
            if self.settling == 0 {
                self.landing = [0.; 3];
            }
            return;
        }
        if let Some(mut edge) = self.edge {
            let p = self.base();
            let q = IVec3::from_array(edge.to);
            // Pivot on the centre of a tile. The wide end of the tail
            // must not swing into a gate post mid-stride. A newly raised
            // gate must finish retracting before we enter its span.
            self.turn((q - p).as_vec3());
            if !self.aligned(q - p)
                || (edge.tick == 0
                    && [q, q.with_y(p.y.max(q.y))].into_iter().any(|at| {
                        g.world.get(at) == IrisOpen
                            && g.choir
                                .motion
                                .get(&at.to_array())
                                .is_some_and(|m| g.time - m.when < 0.22)
                    }))
            {
                return;
            }
            edge.tick += 1;
            self.edge = if edge.tick == duration(p, q) {
                self.feet = edge.to;
                None
            } else {
                Some(edge)
            };
            return;
        }
        if self.rest > 0 {
            self.rest -= 1;
            return;
        }
        let p = self.base();
        let goal = match self.order {
            Order::Stay => return,
            Order::Stow { bush, tick } => {
                if tick + 1 == STOW {
                    self.direct(Order::Heel);
                    g.cues.push(Cue::Collect);
                    g.tip("Three roseberries   ·   P to collect from Purl");
                } else {
                    self.order = Order::Stow {
                        bush,
                        tick: tick + 1,
                    };
                }
                return;
            }
            Order::Heel => {
                if g.log.aboard {
                    return;
                }
                cell(g.player.p, g.player.carry, Vec3::Y * 0.02)
            }
            Order::Gather { bush, reached } => {
                let b = IVec3::from_array(bush);
                if !g.world.chunks.contains_key(&key_at(b)) {
                    self.rest = 48;
                    return;
                }
                if g.world.get(b) != Bush {
                    self.direct(Order::Heel);
                    g.tip("No ripe fruit there   ·   Purl is coming back");
                    return;
                }
                if beside(p, b) {
                    self.turn((b - p).as_vec3());
                    if reached + 1 < GATHER {
                        self.order = Order::Gather {
                            bush,
                            reached: reached + 1,
                        };
                        return;
                    }
                    // Only the first picker wins this branch: use
                    // exactly the same one-shot crop exchange as F.
                    if self.sling == Sling::Woven && g.pick_crop(b) {
                        // Debit the single branch and credit the sealed
                        // load together, before the packing animation.
                        self.sling = Sling::Full;
                        self.direct(Order::Stow { bush, tick: 0 });
                        g.tip("Packing three roseberries");
                    } else {
                        self.direct(Order::Heel);
                    }
                    return;
                }
                b
            }
        };
        let next = find(
            &g.world,
            p,
            goal,
            matches!(self.order, Order::Gather { .. }),
        );
        self.stuck = next.is_none();
        if let Some(next) = next {
            if next == p {
                let to_owner = g.player.carry - self.at(g.player.p);
                self.turn(to_owner);
                self.rest = 5;
            } else {
                self.edge = Some(Crossing {
                    to: next.to_array(),
                    tick: 0,
                });
            }
        } else {
            self.rest = 48;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Meet(usize),
    NeedBerry,
    NeedRoom,
    Take,
    Tie,
    AnotherBraid,
    Wait,
    Call,
    Send(IVec3),
    Working,
    Packing,
    Cancel,
}
impl Offer {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Meet(_) => "P   Offer one roseberry",
            Self::NeedBerry => "Hold a roseberry to befriend this skipper",
            Self::NeedRoom => "Lead the skipper to level ground",
            Self::Take => "P   Take 3 roseberries",
            Self::Tie => "P   Weave two braids into a sling",
            Self::AnotherBraid => "Purl needs two braids for a sling",
            Self::Wait => "P   Stay here",
            Self::Call => "P   Follow me",
            Self::Send(_) => "P   Send Purl to harvest",
            Self::Working => "Picking berries   ·   Shift + P to cancel",
            Self::Packing => "Packing the sling",
            Self::Cancel => "P   Cancel harvest",
        }
    }
}

impl Game {
    pub fn post_reserves(&self, p: IVec3) -> bool {
        self.post
            .as_ref()
            .is_some_and(|s| s.shore == self.world.realm && s.reserves(p))
    }
    fn face_animal(&self, delta: Vec3) -> Option<f32> {
        let dir = self.player.look();
        let projection = dir.dot(delta);
        let distance = delta.length();
        if distance > REACH
            || projection <= 0.
            || (delta - dir * projection).length_squared() > 0.365_f32.powi(2)
        {
            return None;
        }
        if self
            .world
            .ray_split(
                self.player.eye(),
                self.player.carry,
                delta,
                (distance - 0.045).max(0.),
            )
            .is_some()
        {
            return None;
        }
        Some(distance)
    }
    pub fn offer(&self) -> Option<Offer> {
        if self.portal.is_some() || self.log.aboard || self.during_title || self.navigator() {
            return None;
        }
        let held = self.pack.active();
        let eye = self.player.eye();
        if let Some(s) = &self.post {
            if s.shore != self.world.realm {
                return None;
            }
            let delta = s.at(eye) - self.player.carry + Vec3::Y * 0.31;
            if let Order::Stow { bush, .. } = s.order {
                return (self.face_animal(delta).is_some()
                    || self.focus.is_some_and(|h| h.p.to_array() == bush))
                .then_some(Offer::Packing);
            }
            if self.face_animal(delta).is_some() {
                return Some(match (s.sling, s.order) {
                    (Sling::Full, _) => Offer::Take,
                    (Sling::None, _) if held.kind == Ribbon => {
                        if self.pack.count(Ribbon) >= 2 {
                            Offer::Tie
                        } else {
                            Offer::AnotherBraid
                        }
                    }
                    (_, Order::Stay) => Offer::Call,
                    (_, Order::Gather { .. }) => Offer::Cancel,
                    _ => Offer::Wait,
                });
            }
            if s.sling == Sling::Woven
                && delta.length_squared() < 24. * 24.
                && let Some(h) =
                    self.world
                        .ray_split(eye, self.player.carry, self.player.look(), SEND)
                && h.k == Bush
                && inside(h.p)
            {
                if matches!(s.order, Order::Gather{bush,..} if bush==h.p.to_array()) {
                    return Some(Offer::Working);
                }
                return Some(Offer::Send(h.p));
            }
            return None;
        }
        let (index, _, a) = self
            .fauna
            .iter()
            .enumerate()
            .filter(|(_, a)| a.style == 0 && !a.resting)
            .filter_map(|(i, a)| {
                self.face_animal((a.pos - eye) + (a.carry - self.player.carry) + Vec3::Y * 0.31)
                    .map(|d| (i, d, a))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(if held.kind != Berry {
            Offer::NeedBerry
        } else if Post::new(&self.world, a).is_none() {
            Offer::NeedRoom
        } else {
            Offer::Meet(index)
        })
    }
    pub fn post_key(&mut self) {
        if self.portal.is_some() || self.log.aboard || self.navigator() {
            return;
        }
        if self
            .post
            .is_some_and(|s| s.shore == self.world.realm && matches!(s.order, Order::Stow { .. }))
        {
            self.tip("One moment   ·   Packing the sling");
            return;
        }
        if self.keys.shift()
            && let Some(s) = &mut self.post
        {
            if s.shore != self.world.realm {
                return;
            }
            if matches!(s.order, Order::Heel) {
                s.direct(Order::Stay);
                self.tip("Purl will wait here   ·   Shift + P to call");
            } else {
                s.direct(Order::Heel);
                self.tip("Purl will follow on dry ground");
            }
            self.greeting = 1.;
            self.cues.push(Cue::Call);
            return;
        }
        let Some(offer) = self.offer() else {
            self.tip(match &self.post {
                None => "Hold a roseberry and look at a nearby skipper.",
                Some(s) if self.world.realm != s.shore => {
                    "Return to Purl’s shore. The bell carries only you."
                }
                Some(s) if s.sling == Sling::Woven => {
                    "Point at ripe roseberries within 16 m   ·   P to dispatch"
                }
                Some(s) if s.sling == Sling::Full => "Look at Purl up close   ·   P to collect",
                Some(_) => "Show Purl two braids   ·   P to weave a sling",
            });
            return;
        };
        let (notice, cue) = match offer {
            Offer::Meet(i) => {
                let Some(a) = self.fauna.get(i) else {
                    return;
                };
                let Some(post) = Post::new(&self.world, a) else {
                    return;
                };
                if self.pack.active().kind != Berry {
                    return;
                }
                self.pack.selected_mut().take(1);
                self.fauna.remove(i);
                self.post = Some(post);
                (
                    "Meet Purl   ·   Hold two braids and press P to fit a sling",
                    Cue::Call,
                )
            }
            Offer::Working
            | Offer::Packing
            | Offer::NeedRoom
            | Offer::NeedBerry
            | Offer::AnotherBraid => {
                self.tip(offer.caption());
                return;
            }
            _ => {
                let Some(post) = &mut self.post else {
                    return;
                };
                match offer {
                    Offer::Take => {
                        let mut pack = self.pack.clone();
                        if !pack.add(Stack::new(Berry, 3)).empty() {
                            self.tip("No space for three   ·   Purl will keep all three");
                            return;
                        }
                        self.pack = pack;
                        post.sling = Sling::Woven;
                        post.greet = 90;
                        ("Three roseberries unpacked   ·   Sling empty", Cue::Chime)
                    }
                    Offer::Tie => {
                        let mut pack = self.pack.clone();
                        if !pack.consume(Ribbon, 2) {
                            return;
                        }
                        self.pack = pack;
                        post.sling = Sling::Woven;
                        post.greet = 90;
                        (
                            "Sling ready   ·   Point at ripe berries and press P",
                            Cue::Craft,
                        )
                    }
                    Offer::Wait => {
                        post.direct(Order::Stay);
                        ("Purl will wait   ·   Shift + P to call", Cue::Call)
                    }
                    Offer::Send(p) => {
                        // Repeating the command cannot accelerate the harvest.
                        if matches!(post.order,Order::Gather{bush,..} if bush==p.to_array()) {
                            return;
                        }
                        post.direct(Order::Gather {
                            bush: p.to_array(),
                            reached: 0,
                        });
                        ("Purl is off to pick berries", Cue::Call)
                    }
                    Offer::Cancel | Offer::Call => {
                        post.direct(Order::Heel);
                        ("Purl will follow on dry ground", Cue::Call)
                    }
                    _ => unreachable!(),
                }
            }
        };
        self.greeting = 1.;
        self.cues.push(cue);
        self.tip(notice);
    }
    pub fn post_step(&mut self) {
        if let Some(mut post) = self.post.take() {
            post.step(self);
            self.post = Some(post);
        }
    }
}
