//! The wells are for real owned stacks: use existing press, release, pointer
//! and transition paths here rather than an inventory-specific simulator.
use super::*;
use crate::{sim::STEP, terrain::SEED};
use winit::keyboard::KeyCode::{self, *};

fn tap(g: &mut Game, k: KeyCode) {
    g.press(k, true);
    g.press(k, false);
}
fn click(g: &mut Game, n: usize, right: bool) {
    g.hover = Action::Slot(n);
    g.sweep_brush();
    g.click(!right, true);
    g.click(!right, false);
}

#[test]
fn wardrobe_checks_fit_numkeys_damage_and_breakage() {
    let mut g = Game::new(SEED, false);
    g.pack.slots[0] = Stack::new(Amber, 7);
    for (j, k) in CLOTHING.into_iter().enumerate() {
        g.pack.slots[j + 1] = Stack::new(k, 1);
    }
    tap(&mut g, KeyE);
    click(&mut g, 0, false);
    for i in 0..LEFT {
        click(&mut g, WEAR + i, false);
        assert!(g.pack.gear[i].empty());
        assert_eq!(g.pack.hand, Stack::new(Amber, 7));
    }
    click(&mut g, WEAR + LEFT, false);
    g.press(ShiftLeft, true);
    for j in 1..=4 {
        click(&mut g, j, false);
    }
    g.press(ShiftLeft, false);
    assert_eq!(g.pack.protection(), 10);
    assert!(g.pack.valid() && !g.pack.valid_for(14));
    g.hover = Action::Slot(WEAR + 3);
    tap(&mut g, Digit9);
    assert_eq!(g.pack.slots[8].kind, Boots);
    assert_eq!(g.pack.protection(), 9);
    g.hover = Action::Slot(WEAR);
    tap(&mut g, Digit9);
    assert_eq!(g.pack.slots[8].kind, Boots);
    assert_eq!(g.pack.gear[0].kind, Oilcap);
    g.hover = Action::Slot(WEAR + 3);
    tap(&mut g, Digit9);
    tap(&mut g, Escape);
    let hp = g.player.health;
    g.damage(10.);
    assert_eq!(g.player.health, hp - 6.);
    assert!(g.pack.gear[..LEFT].iter().all(|s| s.wear == 1));
    assert_eq!(g.pack.gear[LEFT], Stack::new(Amber, 7));
    g.pack.gear[0].wear = Oilcap.life() - 1;
    for _ in 0..95 {
        g.tick(STEP);
    }
    g.damage(1.);
    assert!(g.pack.gear[0].empty());
    assert_eq!(g.pack.protection(), 8);
    assert!(g.pack.valid());
    for k in [Waders, Boots, Amber, Berry, Slicker] {
        let mut p = g.pack.clone();
        p.gear[0] = Stack::new(k, 1);
        assert!(!p.valid());
    }
}

#[test]
fn gathering_requires_a_paired_unmodified_pickup_and_never_uses_worn_stock() {
    for mode in 0..5 {
        let mut g = Game::new(SEED, false);
        g.pack.slots[0] = Stack::new(Sand, 7);
        g.pack.slots[23] = Stack::new(Sand, 23);
        g.pack.gear[LEFT] = Stack::new(Sand, 2);
        tap(&mut g, KeyE);
        click(&mut g, 0, false);
        match mode {
            0 => g.tick(STEP),
            1 => {
                for _ in 0..33 {
                    g.tick(STEP);
                }
            }
            2 => {
                g.hover = Action::None;
                g.sweep_brush();
            }
            3 => tap(&mut g, ControlLeft),
            _ => {
                tap(&mut g, KeyT);
                tap(&mut g, KeyT);
            }
        }
        click(&mut g, 0, false);
        if mode == 0 {
            assert_eq!(g.pack.hand, Stack::new(Sand, 30));
            assert_eq!(g.pack.count(Sand), 0);
        } else {
            assert!(g.pack.hand.empty(), "{mode}");
            assert_eq!(g.pack.count(Sand), 30);
        }
        assert_eq!(g.pack.gear[LEFT], Stack::new(Sand, 2));
        tap(&mut g, KeyE);
        assert_eq!(g.pack.count(Sand), 30);
        assert!(g.drops.is_empty());
    }
}

#[test]
fn overfilled_pack_closes_without_erasing_hand_grid_or_spare() {
    let mut g = Game::new(SEED, false);
    g.pack.slots.fill(Stack::new(Boards, 64));
    let before = g.pack.slots.clone();
    tap(&mut g, KeyE);
    assert!(g.kit.reserve);
    g.pack.grid[4] = Stack::new(Flax, 6);
    g.pack.hand = Stack::new(Limestone, 8);
    tap(&mut g, Escape);
    assert!(g.pack.hand.empty() && g.pack.grid.iter().all(|s| s.empty()));
    assert_eq!(before, g.pack.slots);
    assert_eq!(g.drops.len(), 2);
    assert!(g.drops.iter().any(|d| d.stack == Stack::new(Flax, 6)));
    assert!(g.drops.iter().any(|d| d.stack == Stack::new(Limestone, 8)));
    for _ in 0..4 {
        tap(&mut g, KeyE);
    }
    assert_eq!(g.drops.len(), 2);
    assert_eq!(before, g.pack.slots);
}

#[test]
fn both_hands_keep_their_own_models_and_stock_until_their_own_swap() {
    let mut g = Game::new(SEED, false);
    g.pack.slots[0] = Stack::new(Pick, 1);
    g.pack.slots[0].wear = 10;
    g.pack.gear[LEFT] = Stack::new(Berry, 3);
    let pick = g.pack.active();
    let berry = g.pack.gear[LEFT];
    tap(&mut g, KeyX);
    assert_eq!((g.pack.active(), g.pack.gear[LEFT]), (berry, pick));
    assert_eq!(
        (g.motion.model(Berry), g.support.model(Pick)),
        (Pick, Berry)
    );
    for _ in 0..17 {
        g.tick(STEP);
    }
    assert_eq!(
        (g.motion.model(Berry), g.support.model(Pick)),
        (Berry, Pick)
    );
    for _ in 0..18 {
        g.tick(STEP);
    }
    assert_eq!(g.support.swap_distance(), None);
    tap(&mut g, KeyX);
    for _ in 0..35 {
        g.tick(STEP);
    }
    assert_eq!((g.pack.active(), g.pack.gear[LEFT]), (pick, berry));
    g.pack.slots[0] = Stack::new(Skiff, 1);
    g.log.aboard = true;
    for key in [KeyX, KeyE, KeyB, Tab, KeyQ] {
        tap(&mut g, key);
    }
    assert_eq!(g.pane, Pane::Play);
    assert_eq!(g.pack.active().kind, Skiff);
    assert_eq!(g.pack.gear[LEFT], berry);
}

#[test]
#[ignore = "real Metal client, cursor and hit-list roundtrip at two display sizes"]
fn outside_transfer_and_old_drawer_hits_obey_displayed_geometry() -> anyhow::Result<()> {
    use winit::event::MouseButton::{Left, Right};
    for (w, h) in [(1024, 640), (1280, 720)] {
        let mut c = crate::proof::memory(w, h)?;
        c.physical_key(Enter, true);
        c.physical_key(Enter, false);
        c.update(STEP);
        c.g.pack.slots[9] = Stack::new(Boards, 11);
        c.physical_key(KeyE, true);
        c.physical_key(KeyE, false);
        let frame = c.r.picture();
        let view = frame.create_view(&Default::default());
        c.draw(&view);
        c.r.wait()?;
        let (x, y) = (w as f32 * 0.5, h as f32 * 0.5);
        c.pointer(x - 240., y + 30.);
        assert_eq!(c.g.hover, Action::Slot(9));
        c.button(Left, true);
        c.button(Left, false);
        assert_eq!(c.g.pack.hand.n, 11);
        c.physical_key(KeyT, true);
        c.physical_key(KeyT, false);
        c.pointer(x - 240., y + 30.);
        assert_eq!(c.g.hover, Action::None);
        c.button(Left, true);
        c.button(Left, false);
        assert_eq!(c.g.pack.hand.n, 11);
        c.advance_hits();
        c.pointer(x - 240., y + 30.);
        assert_ne!(c.g.hover, Action::Slot(9));
        c.pointer(2., 2.);
        assert_eq!(c.g.hover, Action::CastOff);
        c.button(Right, true);
        c.button(Right, false);
        assert_eq!(c.g.pack.hand.n, 10);
        c.button(Left, true);
        c.button(Left, false);
        assert!(c.g.pack.hand.empty());
        c.button(Left, true);
        c.button(Left, false);
        assert_eq!(c.g.drops.len(), 2);
        assert_eq!(c.g.drops[0].stack, Stack::new(Boards, 1));
        assert_eq!(c.g.drops[1].stack, Stack::new(Boards, 10));
        c.physical_key(Escape, true);
        c.physical_key(Escape, false);
        assert_eq!(c.g.pane, Pane::Play);
        assert_eq!(c.g.pack.count(Boards), 0);
    }
    Ok(())
}
