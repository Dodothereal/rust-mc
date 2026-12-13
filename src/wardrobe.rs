//! A second hand, four pieces of fitted weather gear and a fold-out reserve.
//! Gear and the grid are separate owned stacks. Crafting never spends worn
//! clothes, a carried light, or an item held on the pointer.
use crate::{
    catalogue::Kind::{self, *},
    pack::{BELT, CAPACITY, CELLS, Pack, Stack, TABLE},
    sim::{Action, Cue, Game, Pane},
};

#[cfg(test)]
#[path = "wardrobe_tests.rs"]
mod tests;

pub const WEAR: usize = TABLE + CELLS;
pub const LEFT: usize = 4;
pub const SPARE: usize = BELT * 4;
pub const CLOTHING: [Kind; LEFT] = [Oilcap, Slicker, Waders, Boots];
pub const PERSONAL: [usize; 4] = [0, 1, 3, 4];
pub const WORKBENCH: usize = 75;
pub type Gear = [Stack; LEFT + 1];

pub fn folded(gear: &Gear) -> bool {
    gear.iter().all(|s| s.empty())
}
pub fn index(id: usize) -> Option<usize> {
    id.checked_sub(WEAR).filter(|&n| n <= LEFT)
}
pub fn fits(at: usize, s: Stack) -> bool {
    s.empty() || at == LEFT || CLOTHING.get(at) == Some(&s.kind)
}
pub fn garment(k: Kind) -> Option<usize> {
    CLOTHING.iter().position(|&id| id == k)
}

impl Pack {
    pub fn protection(&self) -> u8 {
        [2, 4, 3, 1]
            .iter()
            .zip(&self.gear)
            .filter_map(|(&value, s)| (!s.empty()).then_some(value))
            .sum()
    }
    pub fn fitted(&self) -> bool {
        self.gear
            .iter()
            .enumerate()
            .all(|(i, s)| s.valid() && fits(i, *s))
    }
    pub fn spare_used(&self) -> usize {
        self.slots[SPARE..].iter().filter(|s| !s.empty()).count()
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kit {
    pub surface: Kind,
    pub book: bool,
    pub reserve: bool,
}
impl Kit {
    pub fn large(self) -> bool {
        matches!(self.surface, Bench | Loom | Hearth)
    }
    pub fn accessible(self, n: usize) -> bool {
        n < CELLS && (self.large() || PERSONAL.contains(&n))
    }
}

impl Game {
    pub fn in_kit(&self) -> bool {
        matches!(self.pane, Pane::Pack | Pane::Storage | Pane::Index)
    }
    pub fn dressing(&self) -> bool {
        self.pane == Pane::Pack && !self.kit.large()
    }
    pub fn switch_drawer(&mut self, book: bool) {
        if !self.in_kit() || book && self.pane != Pane::Pack {
            return;
        }
        let target = if book {
            &mut self.kit.book
        } else {
            &mut self.kit.reserve
        };
        *target = !*target;
        self.hover = Action::None;
        self.brush = None;
        self.nav = self
            .nav
            .map(|_| if book { Action::Book } else { Action::Reserve });
        self.cues.push(Cue::Open);
    }
    pub fn wearable(&self, id: usize) -> bool {
        self.dressing() && index(id).is_some()
    }
    pub fn outfit(&mut self, at: usize, right: bool) {
        if !self.dressing() || at > LEFT {
            return;
        }
        if self.keys.shift() {
            self.pack.gear[at] = self.pack.add(self.pack.gear[at]);
        } else if fits(at, self.pack.hand) {
            Pack::click(&mut self.pack.gear[at], &mut self.pack.hand, right);
        } else {
            self.tip(format!("Only {} fits here.", CLOTHING[at].name()));
            return;
        }
        self.cues.push(Cue::Switch);
    }
    pub fn slip_on(&mut self, i: usize, swap: bool) -> bool {
        let p = &mut self.pack;
        let Some(n) = garment(p.slots[i].kind) else {
            return false;
        };
        if !swap && !p.gear[n].empty() {
            return false;
        }
        std::mem::swap(&mut p.slots[i], &mut p.gear[n]);
        self.cues.push(Cue::Switch);
        true
    }
    pub fn hand_change(&mut self) {
        if self.log.aboard || self.portal.is_some() {
            return;
        }
        if matches!(self.pane, Pane::Play) {
            self.spindle.cancel();
            self.lift = self.motion.exchange(self.pack.active().kind);
            self.support.exchange(self.pack.gear[LEFT].kind);
            self.keys.right = false;
            self.keys.left = false;
            self.dig_at = None;
            self.progress = 0.;
            self.swing = 0.;
            let p = &mut self.pack;
            std::mem::swap(&mut p.slots[p.selected], &mut p.gear[LEFT]);
        } else if self.in_kit() {
            match self.nav.unwrap_or(self.hover) {
                Action::Slot(i) if i < CAPACITY => {
                    std::mem::swap(&mut self.pack.slots[i], &mut self.pack.gear[LEFT])
                }
                Action::Slot(i) if self.wearable(i) => {
                    let j = i - WEAR;
                    if j == LEFT || !fits(j, self.pack.gear[LEFT]) {
                        return;
                    }
                    self.pack.gear.swap(j, LEFT);
                }
                Action::Slot(i) if self.pane == Pane::Pack => {
                    let Some(n) = crate::pack::on_table(i).filter(|&n| self.kit.accessible(n))
                    else {
                        return;
                    };
                    std::mem::swap(&mut self.pack.grid[n], &mut self.pack.gear[LEFT]);
                }
                Action::Slot(i) if self.pane == Pane::Storage => {
                    if let Some(slot) = self
                        .locker
                        .and_then(|k| self.lockers.get_mut(&k))
                        .and_then(|v| v.get_mut(i - CAPACITY))
                    {
                        std::mem::swap(slot, &mut self.pack.gear[LEFT]);
                    }
                }
                _ => return,
            }
        } else {
            return;
        }
        self.cues.push(Cue::Switch);
    }
    // A deliberate click in the dimmed world throws only the pointer parcel,
    // never the highlighted cell. Q is a separate command over a real slot.
    pub fn cast_off(&mut self, one: bool, key: bool) {
        if !self.in_kit() || self.log.aboard || self.portal.is_some() {
            return;
        }
        let count = if one { 1 } else { u16::MAX };
        let stack = if !self.pack.hand.empty() {
            self.pack.hand.take(count)
        } else if key {
            let Action::Slot(i) = self.nav.unwrap_or(self.hover) else {
                return;
            };
            if i < CAPACITY {
                self.pack.slots[i].take(count)
            } else if self.wearable(i) {
                self.pack.gear[i - WEAR].take(count)
            } else if self.pane == Pane::Pack
                && let Some(n) = crate::pack::on_table(i)
                && self.kit.accessible(n)
            {
                self.pack.grid[n].take(count)
            } else if let Some(s) = self
                .locker
                .and_then(|k| self.lockers.get_mut(&k))
                .and_then(|v| v.get_mut(i - CAPACITY))
            {
                s.take(count)
            } else {
                return;
            }
        } else {
            return;
        };
        if !stack.empty() {
            self.brush = None;
            self.toss(stack, true);
            self.cues.push(Cue::Switch);
        }
    }
}
