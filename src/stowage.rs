//! Pull a block you can see into your hand, or refill the stack you are
//! using, without opening the kit. No search in an open recipe, equipment,
//! a storage trunk, a loose pile or a companion pannier.
use super::*;

impl Game {
    pub fn sample(&mut self) {
        if self.pane != Pane::Play
            || self.portal.is_some()
            || self.log.aboard
            || self.keys.right
            || self.keys.left
            || self.spindle.held()
        {
            return;
        }
        let selected = self.pack.selected;
        if self.keys.shift() {
            let (belt, pockets) = self.pack.slots.split_at_mut(BELT);
            let held = &mut belt[selected];
            if held.empty() || held.n == held.kind.stack() {
                return;
            }
            let before = held.n;
            for source in pockets {
                held.accept(source, u16::MAX);
                if held.n == held.kind.stack() {
                    break;
                }
            }
            let moved = held.n - before;
            let name = held.kind.name();
            if moved > 0 {
                self.cues.push(Cue::Switch);
                self.tip(format!("{name}    +{moved} from pack"));
            } else {
                self.tip(format!("No spare {name} in pack"));
            }
            return;
        }
        // Recast now. The last render's hover may predate a turn or edit.
        self.aim();
        let Some(hit) = self.focus else { return };
        let article = hit.k.article();
        if !article.placeable() || self.pack.active().kind == article {
            return;
        }
        let existing = self.pack.slots.iter().position(|s| s.kind == article);
        if let Some(i) = existing
            && i < BELT
        {
            self.select(i);
            return;
        }
        if existing.is_none() && !self.creative {
            self.tip(format!("{}    Not in pack", article.name()));
            return;
        }
        let target = (0..BELT)
            .map(|i| (selected + i) % BELT)
            .find(|&i| self.pack.slots[i].empty())
            .unwrap_or(selected);
        let source = if let Some(i) = existing {
            i
        } else {
            // Workshop can produce a fresh stack but never at the expense of
            // an existing item. A full kit needs an explicit library choice.
            if self.pack.slots[target].empty() {
                target
            } else if let Some(i) = self.pack.slots.iter().position(|s| s.empty()) {
                i
            } else {
                self.tip("No free pocket. Use B to replace a stack.");
                return;
            }
        };
        // Start the handoff while the outgoing model still belongs to the
        // old selected slot, even if its number is not changing.
        self.belt_exchange(target);
        self.pack.slots.swap(target, source);
        if existing.is_none() {
            self.pack.slots[target] = Stack::new(article, article.stack());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pack::CAPACITY, wardrobe::LEFT};
    use glam::ivec3;

    fn facing(creative: bool) -> Game {
        let mut g = Game::new(SEED, creative);
        g.pack = Pack::blank();
        g.open(Pane::Play);
        let p = ivec3(0, 16, 3);
        assert!(g.world.edit(p, Boards));
        g.player.face(p.as_vec3() + Vec3::splat(0.5));
        g.aim();
        assert_eq!(g.focus.unwrap().p, p);
        g
    }
    fn key(g: &mut Game) {
        g.press(KeyU, true);
        g.press(KeyU, false);
    }

    #[test]
    fn full_belt_exchanges_exact_stack_and_worn_tool_even_at_the_last_slot() {
        let mut g = facing(false);
        for i in [0, 4, BELT - 1] {
            for j in [BELT, 34, CAPACITY - 1] {
                let mut pick = Stack::new(Pick, 1);
                pick.damage();
                let odd = Stack::new(Boards, 23);
                g.pack.slots.fill(Stack::new(Cedar, 64));
                g.pack.selected = i;
                g.pack.slots[i] = pick;
                g.pack.slots[j] = odd;
                g.motion.reset();
                let mut want = g.pack.slots.clone();
                want.swap(i, j);
                key(&mut g);
                assert_eq!(g.pack.slots, want);
                assert_eq!(g.pack.selected, i);
                assert_eq!(g.motion.model(g.pack.active().kind), Pick);
                assert!(g.pack.valid());
                key(&mut g);
                assert_eq!(g.pack.slots, want);
                assert!(g.drops.is_empty());
            }
        }
    }
    #[test]
    fn nearest_free_socket_wraps_but_already_belted_items_take_precedence() {
        let mut g = facing(false);
        g.pack.selected = BELT - 1;
        g.pack.slots[BELT - 1] = Stack::new(Ax, 1);
        g.pack.slots[0] = Stack::new(Berry, 3);
        g.pack.slots[BELT] = Stack::new(Boards, 6);
        key(&mut g);
        assert_eq!(g.pack.selected, 1);
        assert_eq!(g.pack.active(), Stack::new(Boards, 6));
        g.pack.slots[3] = Stack::new(Boards, 41);
        g.pack.slots[CAPACITY - 1] = Stack::new(Boards, 60);
        let prior = g.pack.slots.clone();
        g.select(3);
        key(&mut g);
        assert_eq!(g.pack.selected, 3);
        g.select(2);
        key(&mut g);
        assert_eq!(g.pack.selected, 1);
        assert_eq!(g.pack.slots, prior);
    }
    #[test]
    fn top_up_takes_only_matching_loose_stock_and_never_uses_an_order_or_offhand() {
        let mut g = facing(false);
        g.pack.slots[0] = Stack::new(Boards, 27);
        g.pack.slots[1] = Stack::new(Boards, 50);
        g.pack.slots[BELT] = Stack::new(Boards, 25);
        g.pack.slots[BELT + 1] = Stack::new(Berry, 5);
        g.pack.slots[CAPACITY - 1] = Stack::new(Boards, 21);
        g.pack.gear[LEFT] = Stack::new(Boards, 2);
        g.pack.grid[0] = Stack::new(Boards, 3);
        let before = g.pack.count(Boards);
        g.press(ShiftLeft, true);
        key(&mut g);
        key(&mut g);
        assert_eq!(g.pack.selected, 0);
        assert_eq!(g.pack.active(), Stack::new(Boards, 64));
        assert_eq!(g.pack.slots[1], Stack::new(Boards, 50));
        assert!(g.pack.slots[BELT].empty());
        assert_eq!(g.pack.slots[BELT + 1], Stack::new(Berry, 5));
        assert_eq!(g.pack.slots[CAPACITY - 1], Stack::new(Boards, 9));
        assert_eq!(g.pack.count(Boards), before);
        assert_eq!(g.pack.gear[LEFT], Stack::new(Boards, 2));
        assert_eq!(g.pack.grid[0], Stack::new(Boards, 3));
        g.select(2);
        key(&mut g);
        assert!(g.pack.active().empty());
        g.select(1);
        key(&mut g);
        assert_eq!(g.pack.active(), Stack::new(Boards, 59));
        assert_eq!(g.pack.count(Boards), before);
        g.press(ShiftLeft, false);
    }
    #[test]
    fn no_mint_in_expedition_no_implicit_destruction_in_workshop() {
        let mut g = facing(false);
        g.pack.gear[LEFT] = Stack::new(Boards, 26);
        key(&mut g);
        assert!(g.pack.active().empty());
        assert_eq!(g.pack.gear[LEFT], Stack::new(Boards, 26));
        g.pack.slots[BELT] = Stack::new(Boards, 5);
        let initial = g.pack.slots.clone();
        g.keys.left = true;
        key(&mut g);
        g.keys.left = false;
        g.keys.right = true;
        key(&mut g);
        g.keys.right = false;
        g.log.aboard = true;
        key(&mut g);
        g.log.aboard = false;
        g.open(Pane::Pack);
        g.sample();
        assert_eq!(g.pack.slots, initial);
        let mut studio = facing(true);
        studio.pack.slots.fill(Stack::new(Berry, 64));
        key(&mut studio);
        assert_eq!(studio.pack.count(Boards), 0);
        studio.pack.slots[CAPACITY - 1] = Stack::default();
        key(&mut studio);
        assert_eq!(studio.pack.slots[CAPACITY - 1], Stack::new(Berry, 64));
        assert_eq!(studio.pack.active(), Stack::new(Boards, 64));
        assert!(studio.pack.valid());
    }
}
