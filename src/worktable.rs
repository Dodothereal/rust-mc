//! The nine wells are real inventory, not recipe ghosts. Transfer operators
//! operate on a candidate kit and only commit complete, funded batches.
//! A blank recipe drawing is a guide. Looking at it cannot mint an item.
use crate::{
    catalogue::{
        Kind::{self, *},
        Pattern, RECIPES,
    },
    pack::{CELLS, Pack, Stack},
    sim::{Cue, Game},
    tending::Firing,
};

type Drawing = [Kind; CELLS];
const EMPTY_PATTERN: &str = "No matching pattern.";

/// Canonical arrangement. Tools and joinery accept translations and horizontal
/// reflection. Loose recipes accept any ordering, one unit per occupied well.
fn shape(p: &Pattern) -> Option<Drawing> {
    Some(match p.product {
        Bench => [Boards, Boards, Air, Boards, Boards, Air, Air, Air, Air],
        Pick => [
            Limestone, Limestone, Limestone, Air, Boards, Air, Air, Boards, Air,
        ],
        Ax => [
            Limestone, Limestone, Air, Air, Boards, Air, Air, Boards, Air,
        ],
        Spade => [Air, Limestone, Air, Air, Boards, Air, Air, Air, Air],
        Loom => [Boards, Ribbon, Boards, Boards, Air, Boards, Air, Air, Air],
        Store => [
            Boards, Ribbon, Boards, Boards, Boards, Boards, Air, Air, Air,
        ],
        Hearth => [
            Air, Limestone, Air, Limestone, Amber, Limestone, Limestone, Air, Limestone,
        ],
        Skiff => [Air, Sail, Air, Boards, Sail, Boards, Boards, Bar, Boards],
        Iris => [Air, Boards, Air, Air, Coil, Air, Air, Boards, Air],
        Chute => [Air, Air, Air, Boards, Coil, Boards, Air, Air, Air],
        _ => return None,
    })
}
pub fn drawing(p: &Pattern) -> Drawing {
    if let Some(shape) = shape(p) {
        return shape;
    }
    let mut keys = [Air; CELLS];
    for (n, item) in p
        .parts
        .iter()
        .flat_map(|&(item, units)| std::iter::repeat_n(item, units as usize))
        .enumerate()
    {
        keys[n] = item;
    }
    keys
}
fn normal(keys: &Drawing, mirror: bool) -> Drawing {
    let mut shifted = [Air; CELLS];
    let mut x0 = 2;
    let mut y0 = 2;
    for (i, k) in keys.iter().enumerate() {
        if *k != Air {
            x0 = x0.min(if mirror { 2 - i % 3 } else { i % 3 });
            y0 = y0.min(i / 3);
        }
    }
    for (i, k) in keys.iter().enumerate() {
        if *k != Air {
            let x = if mirror { 2 - i % 3 } else { i % 3 };
            shifted[(i / 3 - y0) * 3 + x - x0] = *k;
        }
    }
    shifted
}
fn matches(p: &Pattern, keys: &Drawing, n: usize) -> bool {
    if n == 0 || p.parts.iter().map(|(_, n)| *n as usize).sum::<usize>() != n {
        return false;
    }
    if !p
        .parts
        .iter()
        .all(|&(k, value)| keys.iter().filter(|&&e| e == k).count() == value as usize)
    {
        return false;
    }
    if let Some(shape) = shape(p) {
        let required = normal(&shape, false);
        return normal(keys, false) == required || normal(keys, true) == required;
    }
    true
}
/// Fit loose orders by reading across two columns. A shaped order must
/// translate intact; squeezing the rows would turn a vertical tool into a
/// completely different recipe.
pub fn personal(p: &Pattern) -> Option<Drawing> {
    let source = drawing(p);
    if shape(p).is_some() {
        let a = normal(&source, false);
        return (a
            .iter()
            .enumerate()
            .all(|(i, k)| *k == Air || crate::wardrobe::PERSONAL.contains(&i)))
        .then_some(a);
    }
    let mut at = crate::wardrobe::PERSONAL.into_iter();
    let mut out = [Air; CELLS];
    for k in source.into_iter().filter(|&k| k != Air) {
        out[at.next()?] = k;
    }
    Some(out)
}
impl Pack {
    pub fn products(&self) -> Vec<usize> {
        let keys = self.grid.map(|v| v.kind);
        let occupied = keys.iter().filter(|&&k| k != Air).count();
        if occupied == 0 {
            return vec![];
        }
        RECIPES
            .iter()
            .enumerate()
            .filter_map(|(id, r)| matches(r, &keys, occupied).then_some(id))
            .collect()
    }
    pub fn product(&self) -> Option<usize> {
        let choices = self.products();
        self.design
            .filter(|id| choices.contains(id))
            .or_else(|| choices.first().copied())
    }
    fn clear_candidate(&self) -> Option<Pack> {
        let mut next = self.clone();
        for src in std::mem::take(&mut next.grid) {
            if !next.add(src).empty() {
                return None;
            }
        }
        next.design = None;
        Some(next)
    }
    /// Loading from the book moves individual ingredients, not the result.
    #[cfg(test)]
    fn stage(&self, id: usize, max: bool) -> Option<Pack> {
        self.stage_on(id, max, true)
    }
    fn stage_on(&self, id: usize, max: bool, large: bool) -> Option<Pack> {
        let p = RECIPES.get(id)?;
        let plan = if large { drawing(p) } else { personal(p)? };
        let mut next = self.clear_candidate()?;
        let batches = p
            .parts
            .iter()
            .map(|&(k, n)| (next.count(k) / n).min(k.stack()))
            .min()?;
        if batches == 0 {
            return None;
        }
        let units = if max { batches } else { 1 };
        for (n, k) in plan.into_iter().enumerate() {
            if k != Air {
                let target = &mut next.grid[n];
                for src in next
                    .slots
                    .iter_mut()
                    .rev()
                    .filter(|s| s.kind == k && s.wear == 0)
                {
                    target.accept(src, units - target.n);
                    if target.n == units {
                        break;
                    }
                }
                if target.n != units {
                    return None;
                }
            }
        }
        next.design = Some(id);
        (next.product() == Some(id)).then_some(next)
    }
    fn debit_table(&mut self, units: u16) {
        for parcel in self.grid.iter_mut().filter(|s| !s.empty()) {
            debug_assert!(parcel.n >= units);
            parcel.take(units);
        }
    }
}
impl Game {
    // An empty-result warning has no meaning once the wells form a
    // pattern. Check the actual transaction state before painting it:
    // quick drag and keyboard operations can occur between two ticks.
    pub(crate) fn dismiss_invalid_pattern_notice(&mut self) {
        if self.notice > 0. && self.toast == EMPTY_PATTERN && self.pack.product().is_some() {
            self.notice = 0.;
            self.toast.clear();
        }
    }
    pub fn clear_worktable(&mut self) {
        if let Some(next) = self.pack.clear_candidate() {
            self.pack = next;
            self.cues.push(Cue::Switch);
        } else {
            self.tip("No space. Materials are still on the table.")
        }
    }
    pub fn arrange_pattern(&mut self, id: usize) {
        if !self.kit.large() && RECIPES.get(id).is_some_and(|p| personal(p).is_none()) {
            self.tip("Use a placed bench for a larger pattern.");
            return;
        }
        if let Some(next) = self.pack.stage_on(id, self.keys.shift(), self.kit.large()) {
            self.pack = next;
            self.cues.push(Cue::Switch);
        } else {
            self.tip("Check your materials and free space.")
        }
    }
    pub fn cycle_product(&mut self) {
        let all = self.pack.products();
        if let Some(id) = self.pack.product()
            && let Some(n) = all.iter().position(|i| *i == id)
        {
            self.pack.design = Some(all[(n + 1) % all.len()]);
            self.cues.push(Cue::Switch);
        }
    }
    pub fn take_product(&mut self) {
        let Some(id) = self.pack.product() else {
            self.tip(EMPTY_PATTERN);
            return;
        };
        let p = &RECIPES[id];
        if !self.station(p.near) {
            self.tip(format!("Stand near a {}.", p.near.name()));
            return;
        }
        let max = self.keys.shift();
        let limit = self
            .pack
            .grid
            .iter()
            .filter(|s| !s.empty())
            .map(|s| s.n)
            .min()
            .unwrap_or(0);
        let units = if max { limit } else { 1 };
        let kiln = p.near == Hearth && !self.creative;
        let mut next = self.pack.clone();
        let mut made = 0;
        if kiln {
            let Some(site) = self.free_kiln() else {
                self.tip("No free kiln. Materials unchanged.");
                return;
            };
            let n = units.min(p.product.stack() / p.count);
            if n == 0 {
                return;
            }
            next.debit_table(n);
            made = n * p.count;
            let batch = Firing::start(id, Stack::new(p.product, made), false);
            self.fires.insert(site, batch);
            self.tip(format!(
                "{}  ·  Close the kit to fire for {:.1} s",
                p.product.name(),
                batch.span
            ));
        } else {
            for _ in 0..units {
                let mut candidate = next.clone();
                let mut output = Stack::new(p.product, p.count);
                if max {
                    if !candidate.add(output).empty() {
                        break;
                    }
                } else if candidate.hand.accept(&mut output, u16::MAX) != p.count {
                    break;
                }
                candidate.debit_table(1);
                next = candidate;
                made += p.count;
            }
            if made == 0 {
                self.tip(if max {
                    "Make room in your kit."
                } else {
                    "Clear your hand first."
                });
                return;
            }
            self.tip(format!("Made  {made} × {}", p.product.name()));
        }
        self.pack = next;
        self.cues.push(Cue::Craft);
        self.brush = None;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pack::{CAPACITY, TABLE},
        sim::{Action, Pane},
        terrain::SEED,
    };
    use winit::keyboard::KeyCode::*;
    #[test]
    fn every_pattern_is_a_funded_arrangement_not_a_free_icon() {
        for (id, p) in RECIPES.iter().enumerate() {
            let mut k = Pack::blank();
            for &(kind, n) in p.parts {
                assert!(k.add(Stack::new(kind, n * 2)).empty())
            }
            let staged = k.stage(id, false).expect("all patterns fit and match");
            assert_eq!(staged.product(), Some(id));
            for &(kind, n) in p.parts {
                assert_eq!(staged.count(kind), n)
            }
            let cleared = staged.clear_candidate().unwrap();
            assert!(cleared.products().is_empty());
            for &(kind, n) in p.parts {
                assert_eq!(cleared.count(kind), n * 2)
            }
        }
    }
    #[test]
    fn translated_and_mirrored_tools_but_not_scrambled_tools() {
        let mut k = Pack::blank();
        for i in [1, 2] {
            k.grid[i] = Stack::new(Limestone, 1)
        }
        for i in [4, 7] {
            k.grid[i] = Stack::new(Boards, 1)
        }
        assert_eq!(k.product(), Some(6));
        k.grid.swap(1, 8);
        assert!(k.products().is_empty());
        k.grid.fill(Stack::default());
        k.grid[5] = Stack::new(Limestone, 2);
        k.grid[8] = Stack::new(Boards, 1);
        assert_eq!(k.product(), Some(8));
    }
    #[test]
    fn shift_and_individual_output_have_no_loss_or_partial_credit() {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.kit.surface = Bench;
        g.pack.grid[5] = Stack::new(Cedar, 5);
        g.pack.hand = Stack::new(Boards, 61);
        g.action(Action::TakeProduct, false);
        assert_eq!(g.pack.hand.n, 61);
        assert_eq!(g.pack.grid[5].n, 5);
        g.pack.hand = Stack::default();
        g.action(Action::TakeProduct, false);
        assert_eq!(g.pack.hand, Stack::new(Boards, 4));
        g.action(Action::Slot(1), false);
        g.press(ShiftLeft, true);
        g.action(Action::TakeProduct, false);
        g.press(ShiftLeft, false);
        assert_eq!(g.pack.count(Boards), 20);
        assert!(g.pack.grid[5].empty());
        g.action(Action::TakeProduct, false);
        assert_eq!(g.pack.count(Boards), 20);
        g.pack.slots.fill(Stack::new(Boards, 64));
        g.pack.grid[0] = Stack::new(Cedar, 1);
        g.press(ShiftLeft, true);
        g.action(Action::TakeProduct, false);
        g.press(ShiftLeft, false);
        assert_eq!(g.pack.count(Boards), CAPACITY as u16 * 64);
        g.clear_worktable();
        assert_eq!(g.pack.grid[0], Stack::new(Cedar, 1));
        g.open(Pane::Play);
        assert_eq!(g.drops.len(), 1);
        assert_eq!(g.drops[0].stack, Stack::new(Cedar, 1));
        g.open(Pane::Play);
        assert_eq!(g.drops.len(), 1);
    }
    #[test]
    fn secondary_drag_across_grid_and_digit_nine_conserve_materials() {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.pack.slots[8] = Stack::new(Fibre, 7);
        g.hover = Action::Slot(8);
        g.click(true, true);
        g.click(true, false);
        g.hover = Action::Slot(TABLE);
        g.click(false, true);
        g.hover = Action::Slot(TABLE + 1);
        g.sweep_brush();
        g.click(false, false);
        assert_eq!(g.pack.hand.n, 5);
        assert_eq!(g.pack.product(), Some(3));
        g.hover = Action::Slot(8);
        g.click(true, true);
        g.click(true, false);
        g.hover = Action::Slot(TABLE);
        g.press(Digit9, true);
        g.press(Digit9, false);
        assert_eq!(g.pack.grid[0].n, 5);
        assert_eq!(g.pack.slots[8].n, 1);
        g.press(ShiftLeft, true);
        g.action(Action::Slot(TABLE), false);
        g.press(ShiftLeft, false);
        assert!(g.pack.grid[0].empty());
        g.open(Pane::Play);
        assert_eq!(g.pack.count(Fibre), 7);
    }
    #[test]
    fn station_check_and_alternate_output_are_deliberate() {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.pack.grid[1] = Stack::new(Green, 1);
        assert!(g.pack.products().len() >= 2);
        let id = g.pack.product().unwrap();
        g.cycle_product();
        assert_ne!(g.pack.product(), Some(id));
        g.take_product();
        assert_eq!(g.pack.grid[1].n, 1);
        assert!(g.pack.hand.empty());
        g.creative = true;
        g.take_product();
        assert!(g.pack.grid[1].empty());
        assert_eq!(g.pack.hand.kind, Coil);
        assert_eq!(g.pack.hand.n, 4);
    }
}
