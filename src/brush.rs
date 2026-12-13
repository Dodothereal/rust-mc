//! An item brush. A drag is a sequence of fully committed, conservative
//! transfers, never a hidden or duplicated inventory. Reflow may only change
//! cells that still hold precisely what this gesture put there.
use crate::{
    pack::{CAPACITY, Stack},
    sim::{Action, Game, Pane},
};

/// Previous left pickup. Not a second source of stock: every check is
/// against the live hand, and this marker is forgotten when leaving a well.
#[derive(Clone, Copy)]
pub(crate) struct Pickup {
    id: usize,
    parcel: Stack,
    at: f32,
}
pub struct Brush {
    one: bool,
    origin: Option<usize>,
    parcel: Stack,
    last_hand: Stack,
    cells: Vec<(usize, Stack, Stack)>,
}
impl Brush {
    fn new(one: bool, origin: Option<usize>, parcel: Stack) -> Self {
        Self {
            one,
            origin,
            parcel,
            last_hand: parcel,
            cells: Vec::new(),
        }
    }
    pub fn contains(&self, i: usize) -> bool {
        self.cells.iter().any(|&(n, _, _)| n == i)
    }
}
fn fits(slot: Stack, hand: Stack) -> bool {
    slot.empty() || slot.kind == hand.kind && slot.wear == hand.wear && slot.n < slot.kind.stack()
}
impl Game {
    pub fn gather_kit(&mut self) {
        // With no reference stack, Ctrl-click/Z must not silently choose
        // the first ingredient on the table or somewhere in an open coffer.
        if self.pack.hand.empty() {
            return;
        }
        self.pack.gather();
        if self.pane == Pane::Pack {
            for s in &mut self.pack.grid {
                self.pack.hand.accept(s, u16::MAX);
            }
        } else if self.pane == Pane::Storage
            && let Some(bin) = self.locker.and_then(|k| self.lockers.get_mut(&k))
        {
            for s in bin {
                self.pack.hand.accept(s, u16::MAX);
            }
        }
    }
    fn brush_cell(&self, id: usize) -> Option<Stack> {
        if self.pane == Pane::Pack
            && let Some(n) = crate::pack::on_table(id)
        {
            return self.kit.accessible(n).then_some(self.pack.grid[n]);
        }
        if id < CAPACITY {
            self.pack.slots.get(id).copied()
        } else {
            self.lockers.get(&self.locker?)?.get(id - CAPACITY).copied()
        }
    }
    fn brush_write(&mut self, id: usize, value: Stack) {
        if self.pane == Pane::Pack
            && let Some(n) = crate::pack::on_table(id)
        {
            self.pack.grid[n] = value;
            return;
        }
        if id < CAPACITY {
            self.pack.slots[id] = value;
        } else if let Some(lock) = self.locker.and_then(|key| self.lockers.get_mut(&key)) {
            lock[id - CAPACITY] = value;
        }
    }
    pub fn begin_brush(&mut self, id: usize, one: bool) {
        self.brush = None;
        let pickup = self.pickup.take();
        if self.wearable(id) {
            self.slot(id, one);
            return;
        }
        let Some(slot) = self.brush_cell(id) else {
            return;
        };
        if self.keys.ctrl() && !self.keys.shift() {
            self.gather_kit();
            return;
        }
        if self.keys.shift() {
            self.slot(id, one);
            return;
        }
        let hand = self.pack.hand;
        if hand.empty() {
            self.slot(id, one);
            if !self.pack.hand.empty() {
                self.brush = Some(Brush::new(one, Some(id), self.pack.hand));
                if !one {
                    self.pickup = Some(Pickup {
                        id,
                        parcel: self.pack.hand,
                        at: self.kit_age,
                    });
                }
            }
        } else if !one
            && slot.empty()
            && pickup.is_some_and(|p| {
                p.id == id && p.parcel == hand && (0.0..=0.25).contains(&(self.kit_age - p.at))
            })
            && hand.kind.stack() > 1
        {
            self.gather_kit();
        } else if fits(slot, hand) {
            self.brush = Some(Brush::new(one, None, hand));
            self.sweep_brush();
        } else {
            self.slot(id, one);
        }
    }
    pub fn sweep_brush(&mut self) {
        if self
            .pickup
            .is_some_and(|p| self.hover != Action::Slot(p.id))
        {
            self.pickup = None;
        }
        let Action::Slot(id) = self.hover else { return };
        let Some(mut brush) = self.brush.take() else {
            return;
        };
        if !matches!(self.pane, Pane::Pack | Pane::Storage | Pane::Index)
            || self.pack.hand != brush.last_hand
            || brush
                .cells
                .iter()
                .any(|&(j, _, last)| self.brush_cell(j) != Some(last))
        {
            return;
        }
        let Some(slot) = self.brush_cell(id) else {
            return;
        };
        if Some(id) != brush.origin
            && !brush.contains(id)
            && fits(slot, brush.parcel)
            && brush.cells.len() < brush.parcel.n as usize
        {
            brush.cells.push((id, slot, slot));
            let per = if brush.one {
                1
            } else {
                brush.parcel.n / brush.cells.len() as u16
            };
            let mut left = brush.parcel;
            for (j, before, after) in &mut brush.cells {
                *after = *before;
                after.accept(&mut left, per);
                self.brush_write(*j, *after);
            }
            self.pack.hand = left;
            brush.last_hand = left;
            self.cues.push(crate::sim::Cue::Switch);
        }
        self.brush = Some(brush);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalogue::Kind::*, pack::LOCKER, terrain::SEED};
    use winit::keyboard::KeyCode::*;
    fn drag(g: &mut Game, i: usize) {
        g.hover = Action::Slot(i);
        g.sweep_brush();
    }
    fn down(g: &mut Game, i: usize, left: bool) {
        g.hover = Action::Slot(i);
        g.click(left, true);
    }
    fn kit() -> Game {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.pack.add(Stack::new(Boards, 15));
        g
    }
    #[test]
    fn gather_has_no_implicit_source_in_a_coffer_or_table() {
        let mut g = kit();
        let k = [0, 5, 16, 6];
        let unit = Stack::new(Boards, 1);
        for id in [crate::pack::TABLE, CAPACITY] {
            if id == CAPACITY {
                g.open(Pane::Storage);
                g.locker = Some(k);
                g.lockers.insert(k, vec![Stack::default(); LOCKER]);
            }
            g.brush_write(id, unit);
            g.press(KeyZ, true);
            g.press(KeyZ, false);
            g.press(ControlLeft, true);
            down(&mut g, id, true);
            g.click(true, false);
            g.press(ControlLeft, false);
            assert!(g.pack.hand.empty());
            assert_eq!(g.brush_cell(id), Some(unit));
            let original = g.pack.count(Boards);
            down(&mut g, 0, false);
            g.click(false, false);
            g.press(KeyZ, true);
            g.press(KeyZ, false);
            assert_eq!(g.pack.hand, Stack::new(Boards, original + 1));
            assert_eq!(g.brush_cell(id), Some(Stack::default()));
            down(&mut g, 0, true);
            g.click(true, false);
        }
    }

    #[test]
    fn brush_reflows_only_visited_cells_and_keeps_remainder() {
        let mut g = kit();
        down(&mut g, 0, true);
        assert_eq!(g.pack.hand.n, 15);
        for i in [8, 8, 9, 0, 9] {
            drag(&mut g, i);
        }
        assert_eq!(g.pack.hand.n, 1);
        assert_eq!(g.pack.slots[8].n, 7);
        drag(&mut g, 10);
        assert!(g.pack.hand.empty());
        g.click(true, false);
        drag(&mut g, 11);
        assert_eq!(g.pack.count(Boards), 15);
        assert_eq!(g.pack.slots[0], Stack::default());
        assert_eq!(g.pack.slots[8..=10], [Stack::new(Boards, 5); 3]);
        assert!(g.pack.slots[11].empty());
    }
    #[test]
    fn brush_can_paint_both_surfaces_without_touching_a_worn_tool() {
        let mut g = kit();
        let k = [0, 5, 16, 6];
        g.locker = Some(k);
        g.lockers.insert(k, vec![Stack::default(); LOCKER]);
        g.open(Pane::Storage);
        let mut pick = Stack::new(Pick, 1);
        pick.damage();
        g.pack.slots[9] = pick;
        down(&mut g, 0, false);
        for slot in [CAPACITY + 4, 8, CAPACITY + 4, 9, CAPACITY + 3] {
            drag(&mut g, slot);
        }
        g.click(false, false);
        assert_eq!(g.pack.hand.n, 5);
        assert_eq!(g.lockers[&k][4].n, 1);
        assert_eq!(g.lockers[&k][3].n, 1);
        assert_eq!(g.pack.slots[8].n, 1);
        assert_eq!(g.pack.slots[9], pick);
        g.open(Pane::Play);
        assert!(g.pack.hand.empty() && g.brush.is_none());
        assert_eq!(g.pack.count(Boards), 13);
    }
    #[test]
    fn capacity_shortfall_remains_on_pointer_and_key_cancels_reflow() {
        let mut g = kit();
        let full = Boards.stack();
        g.pack.slots[8] = Stack::new(Boards, full - 1);
        down(&mut g, 0, true);
        g.click(true, false);
        down(&mut g, 8, true);
        drag(&mut g, 9);
        assert_eq!(g.pack.slots[8].n, full);
        assert_eq!(g.pack.slots[9].n, 7);
        assert_eq!(g.pack.hand.n, 7);
        g.press(Tab, true);
        drag(&mut g, 12);
        assert!(g.pack.slots[12].empty());
        g.press(KeyE, true);
        assert_eq!(g.pack.count(Boards), full + 14);
    }
    #[test]
    fn conflicting_edit_never_rolls_back_or_duplicates_any_items() {
        let mut g = kit();
        down(&mut g, 0, true);
        drag(&mut g, 8);
        g.pack.slots.swap(8, 10);
        drag(&mut g, 9);
        assert!(g.brush.is_none());
        assert!(g.pack.slots[8].empty() && g.pack.slots[9].empty());
        assert_eq!(g.pack.slots[10].n, 15);
    }
}
