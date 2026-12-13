//! The Joiner's Reel. There is only one construction proposal. The camera,
//! HUD and receipt all use these same cells. A held press is NOT a paid job:
//! inventory and terrain change once, together, on matching release.
use crate::{
    catalogue::Kind::{self, *},
    meridian::on_chart,
    pack::{Pack, Stack},
    sim::{Cue, Game, Pane},
    terrain::{BASE, Realm, TOP},
};
use glam::{IVec3, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use winit::keyboard::KeyCode::{self, *};
#[cfg(test)]
#[path = "reel_tests.rs"]
mod tests;

pub const MATERIALS: [Kind; 3] = [Boards, Ivory, Masonry];
const DIRECTIONS: [IVec3; 5] = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::Y];
const RISE: u8 = 4;
const MAX_SPANS: usize = 256;
const REACH: f32 = 6.75;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub shore: Realm,
    pub start: [i32; 3],
    pub heading: u8,
    pub len: u8,
    pub material: Kind,
}
impl Span {
    pub fn direction(self) -> IVec3 {
        DIRECTIONS[self.heading as usize]
    }
    pub fn compass(self) -> &'static str {
        ["North", "East", "South", "West", "Rise"][self.heading as usize]
    }
    pub fn cells(self) -> impl Iterator<Item = IVec3> {
        (0..self.len).map(move |i| IVec3::from_array(self.start) + self.direction() * i32::from(i))
    }
    fn contains(self, p: IVec3) -> bool {
        self.cells().any(|q| q == p)
    }
    fn endpoints(self) -> bool {
        if self.heading > RISE
            || !(2..=6).contains(&self.len)
            || !MATERIALS.contains(&self.material)
        {
            return false;
        }
        // Validate the untrusted start before any signed coordinate arithmetic.
        let [x, y, z] = self.start;
        on_chart(x, z)
            && (BASE + 1..TOP).contains(&y)
            && self
                .cells()
                .all(|p| on_chart(p.x, p.z) && (BASE + 1..TOP).contains(&p.y))
    }
}
/// Reject intersecting, forged or stale dismantle records, including two
/// edits for one member even when their materials happen to agree.
pub fn ledger_ok(runs: &[Span], visited: u8, edits: &[Vec<([i32; 3], Kind)>; 3]) -> bool {
    if runs.is_empty() {
        return true;
    }
    if runs.len() > MAX_SPANS {
        return false;
    }
    let mut claims = HashMap::with_capacity(runs.len() * 6);
    for &s in runs {
        if visited & (1 << s.shore as u8) == 0 || !s.endpoints() {
            return false;
        }
        for p in s.cells() {
            if claims
                .insert((s.shore as usize, p.to_array()), (s.material, false))
                .is_some()
            {
                return false;
            }
        }
    }
    for (realm, log) in edits.iter().enumerate() {
        for &(p, k) in log {
            if let Some((material, seen)) = claims.get_mut(&(realm, p)) {
                if *material != k || *seen {
                    return false;
                }
                *seen = true;
            }
        }
    }
    claims.values().all(|(_, seen)| *seen)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Preview {
    pub span: Span,
    pub recover: bool,
    pub blocked: u8,
    pub warning: Option<&'static str>,
    face: IVec3,
    anchor: IVec3,
    anchor_kind: Kind,
    slot: usize,
}
impl Preview {
    fn reject(&mut self, n: usize, why: &'static str) {
        self.warning.get_or_insert(why);
        self.blocked |= 1 << n;
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Mouse,
    Key(KeyCode),
}
#[derive(Clone, Copy, Debug)]
struct Held {
    source: Source,
    plan: Preview,
}
#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub span: Span,
    pub recover: bool,
    pub age: f32,
}
#[derive(Debug)]
pub struct LineTool {
    pub stock: usize,
    pub heading: u8,
    pub len: u8,
    pub last: Option<Stamp>,
    held: Option<Held>,
}
impl Default for LineTool {
    fn default() -> Self {
        Self {
            stock: 0,
            heading: 0,
            len: 3,
            last: None,
            held: None,
        }
    }
}
impl LineTool {
    pub fn cancel(&mut self) {
        self.held = None;
    }
    pub fn held(&self) -> bool {
        self.held.is_some()
    }
    pub fn stock(&self) -> Kind {
        MATERIALS[self.stock]
    }
    pub fn compass(&self) -> &'static str {
        ["North", "East", "South", "West", "Rise"][self.heading as usize]
    }
}
/// Distances are relative *before* adding movement residuals. The same
/// check works across a chunk join and two million metres offshore.
fn relative(p: IVec3, at: Vec3, tail: Vec3) -> Vec3 {
    (at - p.as_vec3()) + tail
}
fn intrudes(d: Vec3, r: f32, h: f32, below: bool) -> bool {
    (d.x - 0.5).abs() < 0.5 + r
        && (d.z - 0.5).abs() < 0.5 + r
        && d.y + h > 0.
        && d.y < 1. + if below { 0.085 } else { 0. }
}
impl Game {
    pub fn has_reel(&self) -> bool {
        self.pane == Pane::Play
            && !self.during_title
            && !self.log.aboard
            && self.portal.is_none()
            && self.pack.active().kind == Reel
    }
    pub fn sever_span(&mut self, p: IVec3) {
        self.joinery
            .retain(|s| s.shore != self.world.realm || !s.contains(p));
    }
    // Show an actual receipt, not the next (usually obstructed) proposal,
    // for the duration of the radial seating animation. A fresh input
    // restores preview immediately, even when building very quickly.
    pub fn joined(&self) -> Option<Stamp> {
        self.spindle.last.filter(|s| {
            s.span.shore == self.world.realm
                && !self.spindle.held()
                && (self.keys.shift() == s.recover || s.age < 0.24)
                && s.age < 0.58
        })
    }
    pub fn size_reel(&mut self, step: i32) {
        self.spindle.last = None;
        self.spindle.cancel();
        self.spindle.len = (i32::from(self.spindle.len) + step.signum()).clamp(2, 6) as u8;
        self.cues.push(Cue::Switch);
    }
    pub fn reel_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyF => {
                self.spindle.last = None;
                self.spindle.cancel();
                let d = &mut self.spindle.heading;
                *d = if self.keys.shift() {
                    RISE
                } else if *d == RISE {
                    0
                } else {
                    (*d + if self.keys.ctrl() { 3 } else { 1 }) % 4
                };
                self.cues.push(Cue::Switch);
            }
            BracketRight | PageUp => self.size_reel(1),
            BracketLeft | PageDown => self.size_reel(-1),
            KeyX => {
                self.spindle.last = None;
                self.spindle.cancel();
                self.spindle.stock = (self.spindle.stock + 1) % MATERIALS.len();
                self.cues.push(Cue::Switch);
            }
            Enter | NumpadEnter | Backspace => {
                self.wind(Source::Key(code), code == Backspace || self.keys.shift())
            }
            _ => return false,
        }
        true
    }
    pub fn release_reel_key(&mut self, code: KeyCode) {
        if matches!(code, Enter | NumpadEnter | Backspace) {
            self.unwind(Source::Key(code));
        }
    }
    pub fn reel_button(&mut self, down: bool) {
        if down {
            self.wind(Source::Mouse, self.keys.shift())
        } else {
            self.unwind(Source::Mouse);
        }
    }
    pub fn recovering(&self) -> bool {
        self.spindle
            .held
            .map_or_else(|| self.keys.shift(), |h| h.plan.recover)
    }
    pub fn line_view(&self) -> Option<Preview> {
        self.preview(self.recovering())
    }
    fn preview(&self, recover: bool) -> Option<Preview> {
        if !self.has_reel() {
            return None;
        }
        let hit = self.focus?;
        let span = if recover {
            *self
                .joinery
                .iter()
                .find(|s| s.shore == self.world.realm && s.contains(hit.p))?
        } else {
            Span {
                shore: self.world.realm,
                start: (hit.p + hit.normal).to_array(),
                heading: self.spindle.heading,
                len: self.spindle.len,
                material: self.spindle.stock(),
            }
        };
        let mut v = Preview {
            span,
            recover,
            blocked: 0,
            warning: None,
            face: hit.normal,
            anchor: hit.p,
            anchor_kind: hit.k,
            slot: self.pack.selected,
        };
        if !recover
            && (!hit.k.solid()
                || hit.k.canopy()
                || hit.k.device()
                || matches!(hit.k, Bed | Beacon | Hearth | Store | Loom | Bunk)
                || hit.normal == IVec3::ZERO)
        {
            v.warning = Some("Anchor to a solid, plain face");
        } else if !recover && self.joinery.len() >= MAX_SPANS {
            v.warning = Some("256 ties · cut or reclaim one");
        }
        let cells: Vec<_> = span.cells().collect();
        let transparent = if recover { &cells[..] } else { &[] };
        for (i, &p) in cells.iter().enumerate() {
            if let Err(why) = self.room_for_line(p, span.material, recover, transparent) {
                v.reject(i, why);
            }
        }
        if v.warning.is_none() && !self.creative {
            if recover {
                if self.cost(span, true).is_none() {
                    v.warning = Some("Make room in your kit");
                }
            } else if self.pack.count(span.material) < u16::from(span.len) {
                v.warning = Some("Not enough in your kit");
            }
        }
        Some(v)
    }
    fn room_for_line(
        &self,
        p: IVec3,
        material: Kind,
        recover: bool,
        own: &[IVec3],
    ) -> Result<(), &'static str> {
        let old = self.world.get(p);
        if recover {
            if old != material {
                return Err("Broken join");
            }
            let above = p + IVec3::Y;
            if !own.contains(&above) && self.world.get(above) != Air {
                return Err("Clear the top first");
            }
        } else if old != Air {
            return Err(if old == Tide {
                "Build above the water"
            } else {
                "Not enough clear space"
            });
        }
        if !self.world.can_edit(p, if recover { Air } else { material }) {
            return Err("Outside buildable water");
        }
        if self.player.touches(p)
            || recover
                && intrudes(
                    relative(p, self.player.p, self.player.carry),
                    0.295,
                    1.77,
                    true,
                )
        {
            return Err("Step clear of the line");
        }
        if self.post_reserves(p) {
            return Err("Wait for Purl to pass");
        }
        if self
            .fauna
            .iter()
            .any(|a| !a.resting && intrudes(relative(p, a.pos, a.carry), 0.39, 0.9, recover))
        {
            return Err("Let the wildlife past");
        }
        if self.drops.iter().any(|d| {
            intrudes(
                relative(p, d.pos, d.carry) - Vec3::Y * 0.19,
                0.22,
                0.38,
                recover,
            )
        }) {
            return Err("Pick up loose goods");
        }
        let eye = self.player.eye();
        let delta = Vec3::splat(0.5) - relative(p, eye, self.player.carry);
        let len = delta.length();
        if len > REACH {
            return Err("Move closer to the end");
        }
        if self
            .world
            .ray_past(eye, self.player.carry, delta, len, own)
            .is_some()
        {
            return Err("Keep every joint in sight");
        }
        Ok(())
    }
    fn cost(&self, span: Span, recover: bool) -> Option<Pack> {
        let mut next = self.pack.clone();
        let n = u16::from(span.len);
        if self.creative
            || if recover {
                next.add(Stack::new(span.material, n)).empty()
            } else {
                next.consume(span.material, n)
            }
        {
            Some(next)
        } else {
            None
        }
    }
    fn wind(&mut self, source: Source, recover: bool) {
        if self.spindle.held.is_some() || self.keys.left {
            return;
        }
        self.aim();
        self.spindle.last = None;
        let Some(plan) = self.preview(recover) else {
            self.tip(if recover {
                "Point at one of your intact lines."
            } else {
                "Point at a solid edge to set the first joint."
            });
            return;
        };
        if let Some(why) = plan.warning {
            // The card is live and reflects stock changes on the next
            // scroll. Do not leave an old red reason over a valid plan.
            if !self.show_target() || recover != self.recovering() {
                self.tip(why);
                self.notice = 0.64;
            }
            return;
        }
        self.keys.right = false;
        self.spindle.held = Some(Held { source, plan });
        self.cues.push(Cue::Switch);
    }
    fn unwind(&mut self, source: Source) {
        let Some(hold) = self.spindle.held.filter(|h| h.source == source) else {
            return;
        };
        self.spindle.cancel();
        self.aim();
        let v = hold.plan;
        if self.preview(v.recover) != Some(v) {
            self.tip("Line changed · nothing spent");
            return;
        }
        let s = v.span;
        let Some(kit) = self.cost(s, v.recover) else {
            return;
        };
        let cells: Vec<_> = s.cells().collect();
        let (before, after) = if v.recover {
            (s.material, Air)
        } else {
            (Air, s.material)
        };
        if !self.world.lay_line(&cells, before, after) {
            return;
        }
        self.pack = kit;
        if v.recover {
            self.joinery.retain(|q| *q != s);
        } else {
            self.joinery.push(s);
        }
        self.spindle.last = Some(Stamp {
            span: s,
            recover: v.recover,
            age: 0.,
        });
        self.cues
            .push(if v.recover { Cue::Break } else { Cue::Build });
        self.swing = 0.78;
        self.lift = 0.38;
        self.tip(format!(
            "{} {}   ·   {} {}",
            if v.recover { "Reclaimed" } else { "Joined" },
            s.len,
            s.material.name(),
            if self.creative {
                "· workshop"
            } else if v.recover {
                "returned"
            } else {
                "laid"
            }
        ));
        self.aim();
    }
    pub fn reel_step(&mut self, dt: f32) {
        if let Some(h) = self.spindle.held
            && self.preview(h.plan.recover) != Some(h.plan)
        {
            self.spindle.cancel();
            self.tip("Line changed · nothing spent");
        }
        if let Some(mut stamp) = self.spindle.last.take()
            && stamp.span.shore == self.world.realm
        {
            let end = stamp.span.len as f32 * 0.063 + 0.32;
            let previous = stamp.age;
            stamp.age += dt;
            for (i, p) in stamp.span.cells().enumerate() {
                let index = if stamp.recover {
                    stamp.span.len as usize - 1 - i
                } else {
                    i
                };
                let strike = 0.016 + index as f32 * 0.063;
                if previous < strike && stamp.age >= strike {
                    self.burst(
                        p.as_vec3() + Vec3::splat(0.5) + Vec3::Y * 0.505,
                        stamp.span.material.color(),
                        4,
                    );
                    if i % 2 == 1 {
                        self.cues.push(Cue::Chisel);
                    }
                }
            }
            if stamp.age < end {
                self.spindle.last = Some(stamp);
            }
        }
    }
}
