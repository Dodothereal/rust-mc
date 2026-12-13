//! Roving focus for the field kit. An action, not an index into a particular
//! rendering, is the source of truth. This lets mouse and keyboard share the
//! exact same transfer, crafting, quantity and wear operations.
use crate::{
    catalogue::RECIPES,
    pack::{BELT, CAPACITY, LOCKER},
    sim::{Action, Game, Pane},
};
use winit::keyboard::KeyCode::{self, *};

struct Group {
    columns: usize,
    items: Vec<Action>,
}
impl Group {
    fn new(columns: usize, items: impl IntoIterator<Item = Action>) -> Self {
        Self {
            columns,
            items: items.into_iter().collect(),
        }
    }
    fn step(&self, at: usize, key: KeyCode) -> Action {
        let n = self.items.len();
        let col = at % self.columns;
        let row = at - col;
        let width = (n - row).min(self.columns);
        let last = col + ((n - col - 1) / self.columns) * self.columns;
        let i = match key {
            ArrowLeft if self.columns > 1 => row + (col + width - 1) % width,
            ArrowRight if self.columns > 1 => row + (col + 1) % width,
            ArrowUp | ArrowLeft => at.checked_sub(self.columns).unwrap_or(last),
            ArrowDown | ArrowRight => {
                if at + self.columns < n {
                    at + self.columns
                } else {
                    col
                }
            }
            Home => 0,
            End => n - 1,
            _ => at,
        };
        self.items[i]
    }
}
impl Game {
    fn kit_groups(&self) -> Vec<Group> {
        let mut buttons = vec![Action::Sort, Action::Reserve];
        if self.pane == Pane::Pack {
            buttons.extend([Action::Book, Action::Atlas(crate::recipes::Command::Open)]);
            if self.dressing() {
                buttons.push(Action::PlanBench);
            }
        }
        if self.creative && self.pane != Pane::Storage {
            buttons.push(if self.pane == Pane::Index {
                Action::Inventory
            } else {
                Action::Index
            });
        }
        if self.pane == Pane::Index || self.pane == Pane::Pack && self.kit.book {
            buttons.extend([Action::Turn(-1), Action::Turn(1)]);
        }
        buttons.push(Action::Resume);
        let side = match self.pane {
            Pane::Index => Group::new(
                7,
                Self::palette()
                    .into_iter()
                    .skip(self.page * 28)
                    .take(28)
                    .map(Action::Get),
            ),
            Pane::Storage => Group::new(BELT, (CAPACITY..CAPACITY + LOCKER).map(Action::Slot)),
            _ => Group::new(1, (self.page * 6..RECIPES.len()).take(6).map(Action::Craft)),
        };
        let mut groups = vec![
            Group::new(BELT, (BELT..crate::wardrobe::SPARE).map(Action::Slot)),
            Group::new(BELT, (0..BELT).map(Action::Slot)),
            side,
            Group::new(buttons.len(), buttons),
        ];
        if self.pane == Pane::Pack {
            use crate::pack::{CELLS, SIDE, TABLE};
            if self.kit.large() {
                groups.push(Group::new(SIDE, (TABLE..TABLE + CELLS).map(Action::Slot)));
            } else {
                groups.push(Group::new(
                    2,
                    crate::wardrobe::PERSONAL.map(|i| Action::Slot(TABLE + i)),
                ));
            }
            let mut work = vec![Action::TakeProduct, Action::ClearTable];
            if self.pack.products().len() > 1 {
                work.push(Action::CycleOutput);
            }
            groups.push(Group::new(work.len(), work));
        }
        if self.dressing() {
            groups.push(Group::new(
                1,
                (crate::wardrobe::WEAR..=crate::wardrobe::WEAR + crate::wardrobe::LEFT)
                    .map(Action::Slot),
            ));
        }
        if self.kit.reserve {
            groups.push(Group::new(
                BELT,
                (crate::wardrobe::SPARE..CAPACITY).map(Action::Slot),
            ));
        }
        groups
    }
    /// Keep a focused recipe or material in its old row on a page change.
    /// Clamp if the last page is not full; never retain an invisible action.
    pub(super) fn turn_kit_page(&mut self, delta: i32, focus_side: bool) {
        if !matches!(self.pane, Pane::Pack | Pane::Index) {
            return;
        }
        let (count, stride) = if self.pane == Pane::Index {
            (Self::palette().len(), 28)
        } else {
            (RECIPES.len(), 6)
        };
        self.kit.book = self.pane == Pane::Pack;
        let old = self.kit_groups();
        let row = old[2].items.iter().position(|a| Some(*a) == self.nav);
        self.page = (self.page as i32 + delta).rem_euclid(count.div_ceil(stride) as i32) as usize;
        if row.is_some() || focus_side {
            let new = self.kit_groups();
            self.nav = Some(new[2].items[row.unwrap_or(0).min(new[2].items.len() - 1)]);
        }
    }
    pub(super) fn kit_key(&mut self, key: KeyCode) {
        let groups = self.kit_groups();
        let focus = self
            .nav
            .or_else(|| (self.hover != Action::None).then_some(self.hover));
        let position = groups.iter().enumerate().find_map(|(i, g)| {
            g.items
                .iter()
                .position(|&a| Some(a) == focus)
                .map(|p| (i, p))
        });
        let (g, p) = position.unwrap_or((0, 0));
        match key {
            Tab => {
                let step = if self.keys.shift() {
                    groups.len() - 1
                } else {
                    1
                };
                let id = match self.nav {
                    Some(_) => (g + step) % groups.len(),
                    None if self.keys.shift() => groups.len() - 1,
                    None => 0,
                };
                if id == 2 && self.pane == Pane::Pack {
                    self.kit.book = true;
                }
                self.nav = Some(groups[id].items[0]);
            }
            ArrowLeft | ArrowRight | ArrowUp | ArrowDown | Home | End => {
                self.nav = Some(if position.is_none() {
                    groups[0].items[0]
                } else {
                    groups[g].step(p, key)
                });
            }
            PageUp | PageDown | BracketLeft | BracketRight => {
                self.turn_kit_page(
                    if matches!(key, PageDown | BracketRight) {
                        1
                    } else {
                        -1
                    },
                    true,
                );
            }
            Enter | NumpadEnter | Space => {
                let a = groups[g].items[p];
                self.nav = Some(a);
                self.action(a, key == Space || self.keys.ctrl());
            }
            _ => {}
        }
    }
    pub(super) fn swap_belt(&mut self, i: usize, j: usize) {
        if let Some(n) = crate::wardrobe::index(j) {
            if self.dressing() && crate::wardrobe::fits(n, self.pack.slots[i]) {
                std::mem::swap(&mut self.pack.slots[i], &mut self.pack.gear[n]);
            }
        } else if self.pane == Pane::Pack
            && let Some(n) = crate::pack::on_table(j)
        {
            if self.kit.accessible(n) {
                std::mem::swap(&mut self.pack.slots[i], &mut self.pack.grid[n]);
            }
        } else if j < CAPACITY {
            self.pack.slots.swap(i, j);
        } else if let Some(slot) = self
            .locker
            .and_then(|k| self.lockers.get_mut(&k))
            .and_then(|s| s.get_mut(j - CAPACITY))
        {
            std::mem::swap(&mut self.pack.slots[i], slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalogue::Kind::*, pack::Stack, terrain::SEED};
    fn tap(g: &mut Game, key: KeyCode) {
        g.press(key, true);
        g.press(key, false);
    }
    fn chord(g: &mut Game, modifier: KeyCode, key: KeyCode) {
        g.press(modifier, true);
        tap(g, key);
        g.press(modifier, false);
    }
    #[test]
    fn held_movement_survives_kit_but_never_a_release_or_blur() {
        for stop in 0..3 {
            let mut g = Game::prepared(SEED);
            g.press(KeyW, true);
            for _ in 0..15 {
                g.tick(1. / 30.)
            }
            tap(&mut g, KeyE);
            let start = g.player.p;
            for _ in 0..30 {
                g.tick(1. / 30.)
            }
            assert_eq!(start, g.player.p);
            if stop == 1 {
                g.press(KeyW, false);
            }
            if stop == 2 {
                g.pause();
                g.keys = Default::default();
            }
            tap(&mut g, KeyE);
            for _ in 0..30 {
                g.tick(1. / 30.)
            }
            let distance = (g.player.p - start).length();
            if stop == 0 {
                assert!(distance > 3.9, "Walking stalled: {distance}");
            } else {
                assert!(distance < 0.5, "Input stuck: {distance}");
            }
        }
    }
    #[test]
    fn tab_split_place_gather_transfer_and_digit_swap() {
        let mut g = Game::prepared(SEED);
        tap(&mut g, Tab);
        assert_eq!(g.nav, Some(Action::Slot(BELT)));
        tap(&mut g, Tab);
        for _ in 0..3 {
            tap(&mut g, ArrowRight)
        }
        assert_eq!(g.nav, Some(Action::Slot(3)));
        tap(&mut g, Space);
        assert_eq!(g.pack.hand.n, 6);
        chord(&mut g, ShiftLeft, Tab);
        tap(&mut g, Space);
        assert_eq!(g.pack.slots[BELT], Stack::new(Boards, 1));
        assert_eq!(g.pack.hand.n, 5);
        tap(&mut g, KeyZ);
        assert_eq!(g.pack.hand, Stack::new(Boards, 12));
        tap(&mut g, Enter);
        assert!(g.pack.hand.empty());
        tap(&mut g, Digit4);
        assert_eq!(g.pack.slots[3], Stack::new(Boards, 12));
        tap(&mut g, Tab);
        chord(&mut g, ShiftRight, Enter);
        assert!(g.pack.slots[0].empty());
        assert_eq!(g.pack.slots[BELT].kind, Pick);
        tap(&mut g, Escape);
        assert_eq!(g.nav, None);
        assert!(g.pack.valid());
    }
    #[test]
    fn page_clamps_and_recipes_make_in_batches() {
        let mut g = Game::prepared(SEED);
        g.pack.add(Stack::new(Cedar, 3));
        for k in [KeyE, Tab, Tab, Tab, End, PageUp] {
            tap(&mut g, k);
        }
        assert_eq!(g.nav, Some(Action::Craft(RECIPES.len() - 1)));
        for k in [PageDown, Home] {
            tap(&mut g, k);
        }
        assert_eq!(g.nav, Some(Action::Craft(0)));
        chord(&mut g, ShiftLeft, Enter);
        assert_eq!((g.pack.count(Boards), g.pack.count(Cedar)), (24, 0));
        tap(&mut g, Tab);
        assert_eq!(g.nav, Some(Action::Sort));
        tap(&mut g, End);
        tap(&mut g, Enter);
        assert_eq!(g.pane, Pane::Play);
    }
    #[test]
    fn coffer_swap_and_quick_transfer_preserve_stacks() {
        let mut g = Game::prepared(SEED);
        let key = [0, 12, 15, 9];
        g.lockers.insert(key, vec![Stack::default(); LOCKER]);
        g.locker = Some(key);
        g.open(Pane::Storage);
        for k in [Tab, Tab, Tab, Digit1] {
            tap(&mut g, k);
        }
        assert_eq!(g.lockers[&key][0].kind, Pick);
        assert!(g.pack.slots[0].empty());
        chord(&mut g, ShiftLeft, Enter);
        assert!(g.lockers[&key][0].empty());
        assert_eq!(g.pack.slots[0].kind, Pick);
        for k in [ArrowUp, ArrowLeft] {
            tap(&mut g, k)
        }
        assert_eq!(g.nav, Some(Action::Slot(CAPACITY + LOCKER - 1)));
    }
    #[test]
    fn workshop_navigation_never_focuses_unavailable_materials() {
        let mut g = Game::new(SEED, true);
        for k in [KeyB, PageUp, End, ArrowDown, ArrowUp] {
            tap(&mut g, k);
        }
        assert_eq!(g.nav, Some(Action::Get(*Game::palette().last().unwrap())));
        tap(&mut g, Enter);
        assert_eq!(g.pane, Pane::Play);
        assert_eq!(g.pack.active().kind, *Game::palette().last().unwrap());
        tap(&mut g, Tab);
        tap(&mut g, KeyB);
        assert_eq!(g.pane, Pane::Index);
    }
}
