//! The Provisioner. A shipment belongs to inventory, not to the animation.
//! Trace a directed line, stage both endpoints, then apply both or neither.
//! Nothing is serialized in transit, and only the head consumes a rising edge.
use crate::{
    catalogue::{
        Kind::{self, *},
        RECIPES,
    },
    choir::Control,
    pack::{LOCKER, Stack, put},
    sim::{Cue, Game},
    tending::{Firing, Site},
};
use glam::IVec3;
use std::collections::BTreeSet;

const ROUTE: usize = 8;
// Chute dials are serialized ordinals, not material IDs. The first nine
// entries and their meaning are frozen. New kiln selectors must append.
const SORT: [Kind; 20] = [
    Air,
    Berry,
    Poppy,
    Meal,
    Bar,
    Brick,
    Green,
    Tile,
    Bellglass,
    BlackBrick,
    Juniper,
    FiredScale,
    LagoonScale,
    SlateScale,
    BrassPlate,
    RivetedIron,
    Celadon,
    CobaltRose,
    PearlShade,
    BlueShade,
];
pub const FILTERS: u8 = SORT.len() as u8;

pub fn heading(u: Control) -> &'static str {
    ["East", "South", "West", "North"][usize::from(u.dial)]
}
pub fn direction(u: Control) -> IVec3 {
    [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z][usize::from(u.dial)]
}
pub fn goods(u: Control) -> Kind {
    SORT[usize::from(u.delay)]
}
pub fn filter(u: Control) -> &'static str {
    if u.delay == 0 { "Any" } else { goods(u).name() }
}

/// Each coordinate is a *real* adjacent block, including source and sink.
/// A successful transfer leaves only a brief non-interactive visual trace.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub cells: [IVec3; ROUTE + 2],
    pub len: usize,
}
impl Line {
    pub fn path(&self) -> &[IVec3] {
        &self.cells[..self.len]
    }
    pub fn source(&self) -> IVec3 {
        self.cells[0]
    }
    pub fn sink(&self) -> IVec3 {
        self.cells[self.len - 1]
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Trip {
    pub when: f32,
    pub line: Line,
    pub cargo: Kind,
}
impl Trip {
    pub fn fraction(&self, now: f32) -> f32 {
        ((now - self.when) / (0.26 + 0.125 * (self.line.len - 1) as f32)).clamp(0., 1.)
    }
}
enum Terminal {
    Coffer(Vec<Stack>),
    Kiln(Option<Firing>),
}
struct Dispatch {
    line: Line,
    debit: Terminal,
    credit: Terminal,
    cargo: Kind,
}
/// Validate the entire trace, not just the head and the first visible coffer.
/// An unloaded edge occupies the same safe "unavailable" state as a missing end.
impl Game {
    pub fn trace_chute(&self, head: IVec3) -> Result<Line, &'static str> {
        if self.world.get(head) != Chute {
            return Err("No chute");
        }
        let src = head - direction(self.choir.unit(self.site(head)));
        match self.world.get(src) {
            Store | Hearth => {}
            Chute => return Err("Relay: pulse the head"),
            _ => return Err("No source behind"),
        }
        let mut line = Line {
            cells: [IVec3::ZERO; ROUTE + 2],
            len: 2,
        };
        line.cells[0] = src;
        line.cells[1] = head;
        loop {
            let at = line.sink();
            let next = at + direction(self.choir.unit(self.site(at)));
            if line.path().contains(&next) {
                return Err("Turn breaks the loop");
            }
            let k = self.world.get(next);
            if k == Chute && line.len == ROUTE + 1 {
                return Err("Limit: 8 chutes");
            }
            line.cells[line.len] = next;
            line.len += 1;
            match k {
                Chute => {}
                Store | Hearth => return Ok(line),
                _ => return Err("Open outlet"),
            }
        }
    }

    /// The status display asks this very same question without mutating state.
    /// We only ever copy the 27 slots at a terminal, never the whole world.
    fn stage_chute(&self, head: IVec3) -> Result<Dispatch, &'static str> {
        let line = self.trace_chute(head)?;
        let src = self.site(line.source());
        let dst = self.site(line.sink());
        let mode = goods(self.choir.unit(self.site(head)));
        let sk = self.world.get(line.source());
        let dk = self.world.get(line.sink());
        if dk == Hearth {
            if sk != Store {
                return Err("Use a coffer as input");
            }
            let Some((id, r)) = RECIPES
                .iter()
                .enumerate()
                .find(|(_, r)| r.near == Hearth && r.product == mode)
            else {
                return Err("Select a kiln recipe");
            };
            if self.fires.contains_key(&dst) {
                return Err("Kiln occupied");
            }
            let mut cells = self.lockers.get(&src).ok_or("Input empty")?.clone();
            for &(part, mut n) in r.parts {
                for stack in cells.iter_mut().filter(|s| s.kind == part) {
                    n -= stack.take(n).n;
                    if n == 0 {
                        break;
                    }
                }
                if n != 0 {
                    return Err("Need full recipe");
                }
            }
            let batch = Firing::start(id, Stack::new(r.product, r.count), true);
            return Ok(Dispatch {
                line,
                debit: Terminal::Coffer(cells),
                credit: Terminal::Kiln(Some(batch)),
                cargo: r.parts[0].0,
            });
        }
        let (debit, cargo) = if sk == Store {
            let mut cells = self.lockers.get(&src).ok_or("Input empty")?.clone();
            let item = cells
                .iter_mut()
                .find(|s| !s.empty() && (mode == Air || s.kind == mode))
                .ok_or("No matching cargo")?
                .take(1);
            (Terminal::Coffer(cells), item)
        } else {
            let batch = self.fires.get(&src).ok_or("Kiln empty")?;
            if !batch.automated {
                return Err("Hand-fired batch");
            }
            if batch.left > 0. {
                return Err("Still firing");
            }
            if mode != Air && mode != batch.stock.kind {
                return Err("Wrong filter");
            }
            (Terminal::Kiln(None), batch.stock)
        };
        let mut out = self
            .lockers
            .get(&dst)
            .cloned()
            .unwrap_or_else(|| vec![Stack::default(); LOCKER]);
        if !put(&mut out, cargo).empty() {
            return Err("Output full");
        }
        Ok(Dispatch {
            line,
            debit,
            credit: Terminal::Coffer(out),
            cargo: cargo.kind,
        })
    }
    /// A relay may be fed around a bend. Walk upstream only for the
    /// inspection overlay; firing still requires a genuine source behind
    /// the powered head. Bound by eight hops even in densely woven loops.
    pub fn route_at(&self, at: IVec3) -> Option<Line> {
        if self.world.get(at) != Chute {
            return None;
        }
        if let Ok(line) = self.trace_chute(at) {
            return Some(line);
        }
        let mut seen = BTreeSet::from([at.to_array()]);
        let mut queue = std::collections::VecDeque::from([(at, 1usize)]);
        while let Some((pos, depth)) = queue.pop_front() {
            if depth >= ROUTE {
                continue;
            }
            for d in [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z] {
                let p = pos - d;
                if self.world.get(p) != Chute
                    || direction(self.choir.unit(self.site(p))) != d
                    || !seen.insert(p.to_array())
                {
                    continue;
                }
                if let Ok(line) = self.trace_chute(p) {
                    return Some(line);
                }
                queue.push_back((p, depth + 1));
            }
        }
        None
    }
    pub fn chute_state(&self, at: IVec3) -> &'static str {
        match self.stage_chute(at) {
            Ok(p) if self.world.get(p.line.sink()) == Hearth => "Ready to fire",
            Ok(_) => "Ready",
            Err(_) if self.route_at(at).is_some_and(|r| r.cells[1] != at) => "Relay",
            Err(msg) => msg,
        }
    }
    pub fn chute_label(&self, at: IVec3) -> String {
        let u = self.choir.unit(self.site(at));
        let state = self.chute_state(at);
        if state == "Relay" {
            return format!("{} · Relay · F turn · Pulse upstream", heading(u));
        }
        format!(
            "{} · {} · {state} · F turn · Shift F sort",
            heading(u),
            filter(u)
        )
    }
    fn put_terminal(&mut self, site: Site, value: Terminal) {
        match value {
            Terminal::Coffer(stock) => {
                self.lockers.insert(site, stock);
            }
            Terminal::Kiln(Some(job)) => {
                self.fires.insert(site, job);
            }
            Terminal::Kiln(None) => {
                self.fires.remove(&site);
            }
        }
    }
    pub fn dispatch(&mut self, mut rising: Vec<IVec3>) {
        self.choir.parcels.retain(|p| p.fraction(self.time) < 1.);
        if rising.is_empty() {
            return;
        }
        // Stable cell order with a rotating first turn. Unlike beat % len,
        // this also alternates two senders driven at an even clock period.
        let first = self.choir.turn as usize % rising.len();
        rising.rotate_left(first);
        self.choir.turn = self.choir.turn.wrapping_add(1);
        // Stage against a *single* inventory snapshot. A delivery cannot
        // supply a later head until a subsequent beat. Credit each feasible
        // but contested shipment a turn: an unrelated off-beat pulse would
        // otherwise keep resetting the same pair of outlets to first place.
        let mut pending: Vec<_> = rising
            .into_iter()
            .filter_map(|head| {
                let site = self.site(head);
                let shipment = self.stage_chute(head).ok()?;
                Some((self.choir.unit(site).wait, site, shipment))
            })
            .collect();
        pending.sort_by_key(|(age, _, _)| std::cmp::Reverse(*age));
        let mut used = BTreeSet::new();
        for (age, site, shipment) in pending {
            let line = shipment.line;
            let head = line.cells[1];
            // Each terminal *and* each stretch of track can operate once
            // per beat. Do not relay newly delivered goods again in this beat.
            if line.path().iter().any(|p| used.contains(&p.to_array())) {
                self.choir.units.entry(site).or_default().wait = (age + 1).min(127);
                continue;
            }
            self.choir.units.entry(site).or_default().wait = 0;
            used.extend(line.path().iter().map(|p| p.to_array()));
            self.put_terminal(self.site(line.source()), shipment.debit);
            self.put_terminal(self.site(line.sink()), shipment.credit);
            self.choir.shipped = self.choir.shipped.saturating_add(1);
            if head.as_vec3().distance_squared(self.player.p) < 32. * 32. {
                if self.choir.parcels.len() >= 128 {
                    self.choir.parcels.pop_front();
                }
                self.choir.parcels.push_back(Trip {
                    line,
                    when: self.time,
                    cargo: shipment.cargo,
                });
                if head.as_vec3().distance_squared(self.player.p) < 100. {
                    self.cues.push(Cue::Switch);
                }
            }
        }
    }
    pub fn ready_basket(&self, p: IVec3) -> bool {
        self.fires
            .get(&self.site(p))
            .is_some_and(|job| job.automated && job.left <= 0.)
    }
    /// F rescues the actual balance left behind, including a partial stack.
    /// A later outbound pulse sees the reduced balance, never a new recipe.
    pub fn empty_basket(&mut self, p: IVec3) {
        let s = self.site(p);
        if !self.ready_basket(p) {
            return;
        }
        let Some(job) = self.fires.get_mut(&s) else {
            return;
        };
        let stock = job.stock;
        job.stock = self.pack.add(stock);
        let n = stock.n - job.stock.n;
        if job.stock.empty() {
            self.fires.remove(&s);
        }
        if n > 0 {
            self.tip(format!("Collected {n} × {}", stock.kind.name()));
            self.cues.push(Cue::Collect);
        } else {
            self.tip("Free a slot or attach a chute.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        sim::Pane,
        terrain::{SEED, key_at},
    };
    use glam::{ivec3, vec3};
    use winit::keyboard::KeyCode::{KeyF, ShiftLeft};
    const AT: IVec3 = ivec3(14, 32, 1);
    const X: IVec3 = IVec3::X;
    const Z: IVec3 = IVec3::Z;
    fn line(kinds: &[Kind]) -> Game {
        let mut g = Game::new(SEED, false);
        for (i, &k) in kinds.iter().enumerate() {
            assert!(g.world.edit(AT + X * i as i32, k));
        }
        g
    }
    fn bin(g: &mut Game, p: IVec3) -> &mut [Stack] {
        let site = g.site(p);
        g.lockers
            .entry(site)
            .or_insert_with(|| vec![Stack::default(); LOCKER])
            .as_mut_slice()
    }
    fn tune(g: &mut Game, p: IVec3, mode: Kind) {
        g.press(ShiftLeft, true);
        for _ in 0..FILTERS {
            if goods(g.choir.unit(g.site(p))) == mode {
                break;
            }
            g.configure(p, Chute);
        }
        g.press(ShiftLeft, false);
        assert_eq!(goods(g.choir.unit(g.site(p))), mode);
    }
    #[test]
    fn one_pulse_is_a_single_transfer_it_preserves_tool_wear_across_a_seam() {
        let mut g = line(&[Store, Chute, Store]);
        let head = AT + X;
        let tap = head + Z;
        assert!(g.world.edit(tap, Tap));
        let worn = Stack {
            kind: Pick,
            n: 1,
            wear: 169,
        };
        bin(&mut g, AT)[0] = worn;
        bin(&mut g, AT)[1] = Stack::new(Berry, 3);
        g.configure(tap, Tap);
        for _ in 0..12 {
            g.choir_step(0.125);
        }
        assert_eq!(g.choir.shipped, 1);
        assert_eq!(bin(&mut g, AT)[0], Stack::default());
        assert_eq!(bin(&mut g, AT + X * 2)[0], worn);
        assert_eq!(g.choir.parcels.len(), 1);
        assert_eq!(g.choir.parcels[0].line.path(), &[AT, head, AT + X * 2]);
        g.configure(tap, Tap);
        g.choir_step(0.125);
        tune(&mut g, head, Poppy);
        g.configure(tap, Tap);
        g.choir_step(0.125);
        assert_eq!(g.choir.shipped, 1);
        tune(&mut g, head, Berry);
        // Reconfiguring under steady power must never create a new edge.
        g.choir_step(1.);
        assert_eq!(g.choir.shipped, 1);
        g.configure(tap, Tap);
        g.choir_step(0.125);
        g.configure(tap, Tap);
        g.open(Pane::Storage);
        for _ in 0..100 {
            g.tick(0.125);
        }
        assert_eq!(g.choir.shipped, 1);
        g.open(Pane::Play);
        g.tick(0.125);
        assert_eq!(g.choir.shipped, 2);
        assert_eq!(bin(&mut g, AT)[1], Stack::new(Berry, 2));
        assert_eq!(bin(&mut g, AT + X * 2)[1], Stack::new(Berry, 1));
    }
    #[test]
    fn elbows_eight_hops_hard_stop_loops_unloaded_and_missing_rails() {
        let mut g = line(&[Store, Chute, Chute, Chute, Chute]);
        let turn = AT + 4 * X;
        for i in 1..=5 {
            assert!(g.world.edit(turn + i * Z, Chute));
        }
        let dst = turn + 6 * Z;
        assert!(g.world.edit(dst, Store));
        g.configure(turn, Chute);
        for i in 1..=5 {
            g.configure(turn + i * Z, Chute);
        }
        bin(&mut g, AT)[3] = Stack::new(Bar, 3);
        let original = g.lockers.clone();
        let head = AT + X;
        assert_eq!(g.trace_chute(head).unwrap_err(), "Limit: 8 chutes");
        g.dispatch(vec![head]);
        assert_eq!(g.lockers, original);
        let exit = dst - Z;
        g.choir.detach(g.site(exit));
        g.world.edit(exit, Store);
        assert_eq!(g.trace_chute(head).unwrap().len, 10);
        assert_eq!(g.route_at(turn).unwrap().source(), AT);
        assert_eq!(g.chute_state(turn), "Relay");
        assert_eq!(g.chute_state(exit - Z), "Relay");
        let part = turn + Z * 2;
        for _ in 0..2 {
            g.configure(part, Chute);
        }
        assert_eq!(g.trace_chute(head).unwrap_err(), "Turn breaks the loop");
        g.dispatch(vec![head]);
        assert_eq!(g.lockers, original);
        for _ in 0..2 {
            g.configure(part, Chute);
        }
        let key = key_at(exit);
        let chunk = g.world.chunks.remove(&key).unwrap();
        g.dispatch(vec![head]);
        assert_eq!(g.lockers, original);
        g.world.chunks.insert(key, chunk);
        g.dispatch(vec![head]);
        assert_eq!(g.choir.shipped, 1);
        assert_eq!(bin(&mut g, exit)[0], Stack::new(Bar, 1));
        assert_eq!(bin(&mut g, AT)[3], Stack::new(Bar, 2));
        let before = g.lockers.clone();
        g.world.edit(part, Air);
        g.choir.detach(g.site(part));
        g.dispatch(vec![head]);
        assert_eq!(g.lockers, before);
        assert!(g.choir.parcels.is_empty());
    }
    #[test]
    fn no_relay_in_the_same_beat_no_starvation_or_double_spending() {
        let mut g = line(&[Store, Chute, Store, Chute, Store]);
        let to_first = AT + X;
        let to_second = AT + 3 * X;
        let first = AT + 2 * X;
        let second = AT + 4 * X;
        bin(&mut g, AT)[0] = Stack::new(Berry, 1);
        g.dispatch(vec![to_first, to_second]);
        assert_eq!(bin(&mut g, first)[0], Stack::new(Berry, 1));
        assert!(bin(&mut g, second)[0].empty());
        g.dispatch(vec![to_first, to_second]);
        assert!(bin(&mut g, first)[0].empty());
        assert_eq!(bin(&mut g, second)[0], Stack::new(Berry, 1));
        let branch = first + Z;
        let join = branch + Z;
        assert!(g.world.edit(branch, Chute));
        assert!(g.world.edit(join, Store));
        g.configure(branch, Chute);
        bin(&mut g, first)[0] = Stack::new(Berry, 64);
        for _ in 0..128 {
            g.dispatch(vec![to_second, branch]);
        }
        assert!(bin(&mut g, first)[0].empty());
        assert_eq!(bin(&mut g, second)[0].n, 33);
        assert_eq!(bin(&mut g, join)[0].n, 32);
        assert_eq!(g.choir.shipped, 66);
    }
    #[test]
    fn unrelated_off_beat_pulse_never_starves_a_loaded_branch_even_after_reload() {
        let mut g = line(&[Store, Chute, Store, Chute, Store]);
        let head = AT + X;
        let branch = AT + Z;
        let distractor = AT + 3 * X;
        assert!(g.world.edit(branch, Chute));
        assert!(g.world.edit(AT + 2 * Z, Store));
        g.configure(branch, Chute);
        bin(&mut g, AT)[0] = Stack::new(Berry, 64);
        for _ in 0..64 {
            g.dispatch(vec![head, branch]);
            g.choir = g.choir.archive().restore();
            g.dispatch(vec![distractor]);
        }
        assert!(bin(&mut g, AT)[0].empty());
        assert_eq!(bin(&mut g, AT + 4 * X)[0], Stack::new(Berry, 32));
        assert_eq!(bin(&mut g, AT + 2 * Z)[0], Stack::new(Berry, 32));
        assert_eq!(g.choir.shipped, 96);
    }
    #[test]
    fn mixed_cargo_survives_thousands_of_permuted_junctions_with_wear_intact() {
        use std::collections::BTreeMap;
        let mut g = line(&[Store, Chute, Store]);
        let heads = [AT + X, AT + 2 * X + Z, AT + X + 2 * Z, AT + Z];
        let ports = [AT, AT + 2 * X, AT + 2 * X + 2 * Z, AT + 2 * Z];
        for i in 0..4 {
            g.world.edit(ports[i], Store);
            g.world.edit(heads[i], Chute);
            for _ in 0..i {
                g.configure(heads[i], Chute);
            }
            let s = bin(&mut g, ports[i]);
            s[0] = Stack {
                kind: Pick,
                n: 1,
                wear: (37 * i + 9) as u16,
            };
            s[1] = Stack::new(Bar, 32 + i as u16);
            s[2] = Stack::new(Berry, 21 + 2 * i as u16);
            s[3] = Stack::new(Poppy, 8 + i as u16);
        }
        let count = |game: &Game| {
            let mut tally = BTreeMap::<(u8, u16), u32>::new();
            for s in game.lockers.values().flatten() {
                assert!(s.valid());
                if !s.empty() {
                    *tally.entry((s.kind as u8, s.wear)).or_default() += u32::from(s.n);
                }
            }
            tally
        };
        let original = count(&g);
        let mut seed = 0x7d154705_u32;
        for i in 0..4096 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let at = heads[(seed >> 30) as usize];
            if seed & 0x100 != 0 {
                g.configure(at, Chute);
                g.configure(at, Chute);
            }
            let site = g.site(at);
            g.choir.units.entry(site).or_default().delay =
                [0, 0, 1, 2, 4, 0, 0, 1][(seed >> 16 & 7) as usize];
            let mut hot: Vec<_> = heads
                .iter()
                .enumerate()
                .filter_map(|(j, &p)| (seed & (1 << j) != 0).then_some(p))
                .collect();
            if seed & 0x40 != 0 {
                hot.reverse();
            }
            let before = g.choir.shipped;
            g.dispatch(hot);
            assert!(g.choir.shipped - before <= 2);
            if i % 127 == 0 {
                g.choir = g.choir.archive().restore();
            }
            assert_eq!(count(&g), original);
        }
        assert!(
            g.choir.shipped > 3000,
            "test must exercise enough transfers"
        );
    }
    #[test]
    fn every_kiln_recipe_is_atomic_and_held_until_an_outbound_edge() {
        for r in RECIPES.iter().filter(|r| r.near == Hearth) {
            let mut g = line(&[Store, Chute, Hearth, Chute, Store]);
            let inlet = AT + X;
            let kiln = AT + X * 2;
            let site = g.site(kiln);
            let outlet = AT + X * 3;
            let dst = AT + X * 4;
            for (i, &(k, n)) in r.parts.iter().enumerate() {
                bin(&mut g, AT)[i * 2] = Stack::new(k, n.saturating_sub(1));
                if i + 1 != r.parts.len() {
                    bin(&mut g, AT)[i * 2 + 1] = Stack::new(k, 1);
                }
            }
            let before = g.lockers.clone();
            tune(&mut g, inlet, r.product);
            g.dispatch(vec![inlet]);
            assert_eq!(g.lockers, before);
            assert!(g.fires.is_empty());
            bin(&mut g, AT)[LOCKER - 1] = Stack::new(r.parts.last().unwrap().0, 1);
            let full = g.lockers.clone();
            tune(&mut g, inlet, Air);
            g.dispatch(vec![inlet]);
            assert_eq!(g.lockers, full);
            tune(&mut g, inlet, r.product);
            g.dispatch(vec![inlet, outlet]);
            assert!(bin(&mut g, AT).iter().all(|s| s.empty()));
            let expected = Stack::new(r.product, r.count);
            assert_eq!(g.fires[&site].stock, expected);
            g.dispatch(vec![outlet]);
            assert_eq!(g.choir.shipped, 1);
            g.player.p = kiln.as_vec3() + vec3(0.5, 1.001, 0.5);
            g.fire_step(20.);
            assert!(g.ready_basket(kiln));
            assert_eq!(g.pack.count(r.product), 0);
            bin(&mut g, dst).fill(Stack::new(Cedar, 64));
            bin(&mut g, dst)[0] = Stack::new(r.product, 63);
            let blocked = g.lockers.clone();
            g.dispatch(vec![outlet]);
            assert_eq!(g.lockers, blocked);
            assert_eq!(g.fires[&site].stock, expected);
            bin(&mut g, dst)[1] = Stack::default();
            tune(&mut g, outlet, Poppy);
            g.dispatch(vec![outlet]);
            assert_eq!(g.fires[&site].stock, expected);
            tune(&mut g, outlet, r.product);
            g.dispatch(vec![outlet]);
            assert!(g.fires.is_empty());
            assert_eq!(g.choir.shipped, 2);
            assert_eq!(bin(&mut g, dst)[0], Stack::new(r.product, 64));
            assert_eq!(bin(&mut g, dst)[1], Stack::new(r.product, r.count - 1));
        }
    }
    #[test]
    fn explicit_f_recovers_only_the_available_space_and_does_not_repeat_a_batch() {
        let mut g = line(&[Store, Chute, Hearth, Chute, Store]);
        let inlet = AT + X;
        let kiln = AT + X * 2;
        let site = g.site(kiln);
        let outlet = AT + X * 3;
        let dst = AT + X * 4;
        bin(&mut g, AT)[3] = Stack::new(Vein, 2);
        tune(&mut g, inlet, Bar);
        g.dispatch(vec![inlet]);
        g.dispatch(vec![inlet]);
        assert_eq!(bin(&mut g, AT)[3], Stack::new(Vein, 1));
        g.fire_step(10.);
        g.pack.slots.fill(Stack::new(Cedar, 64));
        g.pack.slots[0] = Stack::new(Bar, 63);
        g.player.p = kiln.as_vec3() + vec3(0.5, 1.001, 0.5);
        g.player.pitch = -1.54;
        let interact = |g: &mut Game| {
            g.press(KeyF, true);
            g.press(KeyF, false);
        };
        interact(&mut g);
        assert_eq!(g.focus.unwrap().p, kiln);
        assert_eq!(g.pack.count(Bar), 64);
        assert_eq!(g.fires[&site].stock, Stack::new(Bar, 2));
        interact(&mut g);
        assert_eq!(g.fires[&site].stock, Stack::new(Bar, 2));
        g.dispatch(vec![outlet]);
        assert!(g.fires.is_empty());
        assert_eq!(bin(&mut g, dst)[0], Stack::new(Bar, 2));
        let mut job = Firing::start(15, Stack::new(Bar, 3), false);
        job.left = 0.;
        g.fires.insert(site, job);
        g.dispatch(vec![outlet]);
        assert_eq!(g.fires[&site].stock, Stack::new(Bar, 3));
        assert_eq!(bin(&mut g, dst)[0], Stack::new(Bar, 2));
    }
}
