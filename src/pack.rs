//! Value-preserving operations for the player's field kit and for coffers.
//! No hidden slot magic: when the hand is full, close returns what won't fit.
use crate::catalogue::{Kind, Kind::*, Pattern};
use serde::{Deserialize, Serialize};

pub const BELT: usize = 9;
pub const CAPACITY: usize = BELT * 5;
pub const LOCKER: usize = BELT * 3;
pub const TABLE: usize = CAPACITY + LOCKER;
pub const SIDE: usize = 3;
pub const CELLS: usize = SIDE * SIDE;
pub fn on_table(id: usize) -> Option<usize> {
    id.checked_sub(TABLE).filter(|&i| i < CELLS)
}
fn clear_table(grid: &[Stack; CELLS]) -> bool {
    grid.iter().all(|s| s.empty())
}
/// Keep the same (column, row) and digit shortcut when going from 8 to 9.
pub fn widen(slots: &mut Vec<Stack>) {
    debug_assert_eq!(slots.len() % 8, 0);
    for end in (1..=slots.len() / 8).rev() {
        slots.insert(end * 8, Stack::default());
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Stack {
    pub kind: Kind,
    pub n: u16,
    pub wear: u16,
}
impl Stack {
    pub fn new(kind: Kind, n: u16) -> Self {
        if n == 0 || kind == Air {
            return Self::default();
        }
        Stack { kind, n, wear: 0 }
    }
    pub fn empty(self) -> bool {
        self.kind == Air || self.n == 0
    }
    pub fn valid(self) -> bool {
        if self.empty() {
            return self == Self::default();
        }
        self.kind == self.kind.article()
            && self.n <= self.kind.stack()
            && (self.wear == 0 || self.wear < self.kind.life())
    }
    pub fn take(&mut self, n: u16) -> Self {
        if self.empty() || n == 0 {
            return Self::default();
        }
        let result = Self {
            n: self.n.min(n),
            ..*self
        };
        self.n -= result.n;
        if self.n == 0 {
            *self = Self::default();
        }
        result
    }
    /// Pour up to n matching items into self, without swapping unlike items.
    pub fn accept(&mut self, src: &mut Self, n: u16) -> u16 {
        if src.empty() || (!self.empty() && (self.kind != src.kind || self.wear != src.wear)) {
            return 0;
        }
        let add = src.take(n.min(src.kind.stack().saturating_sub(self.n)));
        if !add.empty() {
            self.kind = add.kind;
            self.wear = add.wear;
            self.n += add.n;
        }
        add.n
    }
    pub fn damage(&mut self) -> bool {
        if self.kind.life() == 0 {
            return false;
        }
        self.wear += 1;
        if self.wear >= self.kind.life() {
            *self = Self::default();
            return true;
        }
        false
    }
}

pub fn put(slots: &mut [Stack], mut item: Stack) -> Stack {
    for filled in [true, false] {
        for slot in slots.iter_mut() {
            if slot.empty() != filled {
                slot.accept(&mut item, u16::MAX);
            }
            if item.empty() {
                return Stack::default();
            }
        }
    }
    item
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pack {
    pub slots: Vec<Stack>,
    pub hand: Stack,
    #[serde(default, skip_serializing_if = "crate::wardrobe::folded")]
    pub gear: crate::wardrobe::Gear,
    pub selected: usize,
    /// Real ingredients. When the menu is dismissed these are returned, never forgotten.
    #[serde(default, skip_serializing_if = "clear_table")]
    pub grid: [Stack; CELLS],
    #[serde(skip)]
    pub design: Option<usize>,
}
impl Default for Pack {
    fn default() -> Self {
        let mut p = Self::blank();
        for (k, n) in [
            (Pick, 1),
            (Ax, 1),
            (Spade, 1),
            (Boards, 12),
            (Lamp, 4),
            (Berry, 6),
            (Masonry, 8),
        ] {
            p.add(Stack::new(k, n));
        }
        p
    }
}
impl Pack {
    pub fn blank() -> Self {
        Self {
            slots: vec![Stack::default(); CAPACITY],
            hand: Stack::default(),
            gear: Default::default(),
            selected: 0,
            grid: [Stack::default(); CELLS],
            design: None,
        }
    }
    pub fn valid(&self) -> bool {
        self.valid_for(crate::save::SCHEMA)
    }
    pub fn valid_for(&self, revision: u32) -> bool {
        let width = if revision < 13 { 8 } else { BELT };
        self.selected < width
            && self.slots.len() == width * 5
            && self.grid.iter().all(|s| s.valid())
            && (revision >= 13 || clear_table(&self.grid))
            && self.hand.valid()
            && self.fitted()
            && (revision >= 15 || crate::wardrobe::folded(&self.gear))
            && self.slots.iter().all(|s| s.valid())
    }
    pub fn active(&self) -> Stack {
        self.slots[self.selected]
    }
    pub fn selected_mut(&mut self) -> &mut Stack {
        &mut self.slots[self.selected]
    }
    pub fn add(&mut self, item: Stack) -> Stack {
        put(&mut self.slots, item)
    }
    pub fn settle(&mut self) -> Stack {
        let hand = std::mem::take(&mut self.hand);
        self.add(hand)
    }
    pub fn count(&self, kind: Kind) -> u16 {
        self.slots
            .iter()
            .filter(|s| s.kind == kind)
            .map(|s| s.n)
            .sum()
    }
    pub(crate) fn consume(&mut self, kind: Kind, mut n: u16) -> bool {
        for slot in self.slots.iter_mut().rev().filter(|s| s.kind == kind) {
            n -= slot.take(n).n;
            if n == 0 {
                return true;
            }
        }
        false
    }
    /// Debit only complete batches. Output is held by the station until the
    /// firing finishes; this function never inserts any product into the kit.
    pub fn reserve(&mut self, recipe: &Pattern, maximum: bool) -> Stack {
        let mut units = 0;
        while units + recipe.count <= recipe.product.stack() {
            let mut next = self.clone();
            if !recipe.parts.iter().all(|&(k, n)| next.consume(k, n)) {
                break;
            }
            *self = next;
            units += recipe.count;
            if !maximum {
                break;
            }
        }
        Stack::new(recipe.product, units)
    }
    pub fn make(&mut self, recipe: &Pattern, near: bool, maximum: bool) -> u16 {
        if !near && recipe.near != Air {
            return 0;
        }
        let mut crafted = 0;
        loop {
            let mut next = self.clone();
            if !recipe.parts.iter().all(|&(k, n)| next.consume(k, n)) {
                break;
            }
            if !next.add(Stack::new(recipe.product, recipe.count)).empty() {
                break;
            }
            *self = next;
            crafted += recipe.count;
            if !maximum || crafted >= 64 {
                break;
            }
        }
        crafted
    }
    pub fn tidy(&mut self) {
        let s = &mut self.slots[BELT..];
        let before = s.to_vec();
        s.fill(Stack::default());
        for item in before {
            let rest = put(s, item);
            debug_assert!(rest.empty());
        }
        s.sort_by_key(|s| (s.empty(), s.kind as u8, s.wear));
    }
    pub fn click(slot: &mut Stack, hand: &mut Stack, half: bool) {
        if hand.empty() {
            *hand = slot.take(if half { slot.n.div_ceil(2) } else { slot.n });
        } else if slot.empty() || (slot.kind == hand.kind && slot.wear == hand.wear) {
            slot.accept(hand, if half { 1 } else { u16::MAX });
        } else if !half {
            std::mem::swap(slot, hand);
        }
    }
    pub fn shift(&mut self, i: usize) {
        let mut stack = std::mem::take(&mut self.slots[i]);
        stack = if i < BELT {
            put(&mut self.slots[BELT..], stack)
        } else {
            put(&mut self.slots[..BELT], stack)
        };
        self.slots[i] = stack;
    }
    pub fn gather(&mut self) {
        if self.hand.empty() {
            return;
        }
        for slot in &mut self.slots {
            self.hand.accept(slot, u16::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::RECIPES;
    #[test]
    fn split_merge_and_full() {
        let mut h = Stack::default();
        let mut s = Stack::new(Amber, 63);
        Pack::click(&mut s, &mut h, true);
        assert_eq!((h.n, s.n), (32, 31));
        Pack::click(&mut s, &mut h, true);
        assert_eq!((h.n, s.n), (31, 32));
        Pack::click(&mut s, &mut h, false);
        assert!(h.empty());
        assert_eq!(s.n, 63);
        let mut t = Stack::new(Amber, 20);
        s.accept(&mut t, 99);
        assert_eq!((s.n, t.n), (64, 19));
    }
    #[test]
    fn craft_is_atomic() {
        let mut p = Pack::blank();
        p.slots.fill(Stack::new(Amber, 64));
        p.slots[2] = Stack::new(Cedar, 2);
        let before = p.slots.clone();
        assert_eq!(p.make(&RECIPES[0], true, true), 0);
        assert_eq!(p.slots, before);
        p.slots[1] = Stack::default();
        assert_eq!(p.make(&RECIPES[0], true, true), 8);
        assert_eq!(p.count(Cedar), 0);
        assert_eq!(p.count(Boards), 8);
    }
    #[test]
    fn all_recipes_check_station_and_output() {
        for recipe in RECIPES {
            let mut p = Pack::blank();
            for &(k, n) in recipe.parts {
                assert!(p.add(Stack::new(k, n)).empty())
            }
            if recipe.near != Air {
                assert_eq!(p.make(recipe, false, false), 0)
            }
            assert_eq!(p.make(recipe, true, false), recipe.count);
            assert_eq!(p.count(recipe.product), recipe.count);
            assert!(p.valid());
        }
    }
    #[test]
    fn randomized_transfers_preserve_every_item() {
        let mut p = Pack::default();
        for i in 0..28 {
            p.add(Stack::new(if i % 2 == 0 { Brick } else { Turf }, 43));
        }
        let tally = |p: &Pack| {
            let mut counts = [0u32; 256];
            for x in p.slots.iter().chain([&p.hand]) {
                counts[x.kind as usize] += x.n as u32
            }
            counts
        };
        let expected = tally(&p);
        let mut r = 9830u32;
        for _ in 0..15000 {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            let i = (r >> 10) as usize % CAPACITY;
            match r % 19 {
                1 => p.tidy(),
                2 => p.shift(i),
                3 => p.gather(),
                4 => p.slots.swap(i, (r >> 6) as usize % BELT),
                _ => Pack::click(&mut p.slots[i], &mut p.hand, r & 1 == 0),
            }
            assert!(p.valid());
            assert_eq!(tally(&p), expected);
        }
    }
}
