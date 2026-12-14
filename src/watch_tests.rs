//! All geometry below is a synthetic failure harness. The separate input
//! film earns, crafts and uses a berth on an untouched expedition.
use super::*;
use crate::{save, tending::Firing, ui::Journal};
use glam::{ivec3, vec3};
use serde_json::{Value, json};
use std::path::PathBuf;

#[test]
fn one_paid_board_never_buries_a_return_or_lifts_it_over_the_vault() -> anyhow::Result<()> {
    for seed in [SEED, 2873, 5194, 3606, 1, 2, 3, 4, 5, 6, 7, 8] {
        let mut g = Game::new(seed, false);
        g.cross(Realm::Hollow);
        assert_eq!(g.player.p, HOME);
        let at = HOME.floor().as_ivec3();
        // Place one real board from a position beside the destination.
        let far = HOME + 2. * Vec3::X;
        g.player.p = far;
        assert!(!g.player.blocked(&g.world));
        g.player.face(at.as_vec3() + Vec3::new(0.5, -0.01, 0.5));
        g.aim();
        assert_eq!(g.focus.map(|h| h.p + h.normal), Some(at));
        g.select(0);
        g.pack.slots[0] = Stack::new(Boards, 1);
        g.click(false, true);
        g.click(false, false);
        assert_eq!(g.world.get(at), Boards);
        assert!(g.pack.slots[0].empty());
        let original = g.world.changes.clone();
        let kit = g.pack.slots.clone();
        let clock = (g.clock, g.played);
        g.action(Action::Recall, false);
        assert_eq!(g.player.p, far);
        g.action(Action::Recall, false);
        let actual = g.player.p;
        let here = actual.floor().as_ivec3();
        assert!(SIDES.contains(&(here - at)), "seed {seed}: {actual:?}");
        assert!(!g.player.blocked(&g.world));
        assert!(g.dry_landing(here) && SIDES.iter().any(|d| g.dry_landing(here + *d)));
        assert_eq!(g.pack.slots, kit);
        assert_eq!(g.world.changes, original);
        assert_eq!((g.clock, g.played), clock);
        // An older chart might already have the traveller stuck on top.
        g.player.p = vec3(0.5, TOP as f32 + 0.001, 5.5);
        let dir = Record::new()?;
        dir.cycle(&mut g, Pane::Play)?;
        g.action(Action::Recall, false);
        g.action(Action::Recall, false);
        assert_eq!(g.player.p, actual);
        lost(&mut g);
        dir.cycle(&mut g, Pane::Lost)?;
        returns(&mut g, actual);
        assert_eq!(g.world.changes, original);
        g.cross(Realm::Orchard);
        g.cross(Realm::Hollow);
        assert_eq!(g.player.p, actual);
        assert_eq!(g.pack.slots, kit);
        assert_eq!(g.world.changes, original);
    }
    Ok(())
}
#[test]
fn vault_cap_and_disconnected_choir_roof_are_never_landing_surfaces() {
    let mut g = Game::new(SEED, false);
    g.cross(Realm::Hollow);
    assert!(!g.dry_landing(ivec3(0, TOP, 5)));
    assert!(!g.dry_landing(ivec3(0, 44, 5)));
    let centre = HOME.floor().as_ivec3();
    for x in -2..=2 {
        for z in -2..=2 {
            let at = centre + ivec3(x, 0, z);
            for y in 1..=26 {
                let p = at.with_y(y);
                if !matches!(g.world.get(p), Bed | Beacon) {
                    g.world.changes[Realm::Hollow as usize].insert(p.to_array(), Tide);
                }
            }
        }
    }
    g.world.cross(Realm::Hollow, IVec2::ZERO);
    let unchanged = g.world.changes.clone();
    assert!(g.walkable_quay(centre, 2).is_none());
    assert!(g.respawn());
    let landing = g.player.p.floor().as_ivec3();
    assert!((1..=26).contains(&landing.y));
    assert!(
        (landing.x - centre.x)
            .abs()
            .max((landing.z - centre.z).abs())
            >= 3
    );
    assert!(g.dry_landing(landing));
    assert_eq!(g.world.changes, unchanged);
}

const QUAY: IVec3 = ivec3(15, 43, -1);
const STEP_OUT: IVec3 = ivec3(16, 43, -1);
const MID: Vec3 = vec3(0.5, 0.001, 0.5);
fn tap(g: &mut Game, c: KeyCode) {
    g.press(c, true);
    g.press(c, false);
}
fn put(g: &mut Game, p: IVec3, k: Kind) {
    if g.world.get(p) != k {
        assert!(g.world.edit(p, k), "could not edit {p} to {k:?}");
    }
}
fn shed(at: IVec3, side: usize, h: i32) -> Game {
    let mut g = Game::new(SEED, false);
    if at.x.abs() > 64 || at.z.abs() > 64 {
        g.world.cross(Realm::Sound, key_at(at));
    }
    let dir = SIDES[side];
    let tile = at + dir;
    g.fauna.clear();
    g.player.p = tile.as_vec3() + MID;
    for x in -2..=2 {
        for z in -2..=2 {
            let u = at + ivec3(x, 0, z);
            for y in 0..=4 {
                put(&mut g, u + y * UP, Air);
            }
            put(
                &mut g,
                u - UP,
                if [at, tile, tile + dir].contains(&u) {
                    Boards
                } else {
                    Tide
                },
            );
        }
    }
    for p in [at, tile] {
        put(&mut g, p + UP * h, Ivory);
    }
    put(&mut g, at, Bunk);
    put(&mut g, at + SIDES[(side + 1) % 4], Lamp);
    g.player.face(at.as_vec3() + Vec3::splat(0.5));
    g.aim();
    g
}
fn deck() -> Game {
    shed(QUAY, 1, 2)
}
fn raise(g: &mut Game) {
    tap(g, KeyF);
    assert_eq!(g.pane, Pane::Watch, "{:?}", g.focus);
}
fn tie(g: &mut Game) {
    raise(g);
    assert!(
        g.proposed_berth().is_some_and(|(_, s)| s.good()),
        "{:?}",
        g.proposed_berth()
    );
    tap(g, Enter);
    assert_eq!(g.pane, Pane::Play);
    assert!(g.berth.is_some());
}
fn lost(g: &mut Game) {
    g.player.immune = 0.;
    g.damage(21.);
    assert_eq!(g.pane, Pane::Lost);
}
fn returns(g: &mut Game, want: Vec3) {
    let kit = g.pack.slots.clone();
    let cells = g.world.changes.clone();
    let clock = g.clock;
    let played = g.played;
    for a in [
        Action::Recall,
        Action::Recall,
        Action::Resume,
        Action::Inventory,
        Action::Journal,
    ] {
        g.action(a, false);
    }
    assert_eq!(g.pane, Pane::Lost);
    tap(g, Enter);
    assert_eq!(g.pane, Pane::Play);
    assert_eq!(g.player.p, want);
    assert!(!g.player.blocked(&g.world));
    assert_eq!(g.pack.slots, kit);
    assert_eq!(g.world.changes, cells);
    assert_eq!(g.clock, clock);
    assert_eq!(g.played, played);
    assert_eq!(g.player.health, 20.);
    assert!(!g.player.swim);
}
#[test]
fn same_floor_all_four_sides_both_roof_heights_and_both_meridians() {
    for x in [15, -1_572_864, 1_572_864] {
        for (side, dir) in SIDES.into_iter().enumerate() {
            for h in [2, 3] {
                let p = ivec3(x, 43, QUAY.z);
                let mut g = shed(p, side, h);
                if x.abs() > 256 {
                    g.player.carry = vec3(0.038, 0., 0.);
                }
                let original = g.player.p;
                tie(&mut g);
                let mark = g.berth.unwrap();
                assert_eq!(mark.chest, p.to_array());
                assert_eq!(mark.door, side as u8);
                g.world.cross(Realm::Sound, IVec2::ZERO);
                g.player.p = HOME;
                lost(&mut g);
                returns(&mut g, original);
                assert_eq!(g.player.carry, Vec3::ZERO);
                assert!(g.player.look().with_y(0.).normalize().dot(dir.as_vec3()) > 0.99999);
                g.player.p = HOME + 2. * Vec3::X;
                g.player.health = 7.;
                g.action(Action::Recover, false);
                assert_eq!(g.player.health, 7.);
                assert_eq!(g.player.p, HOME + 2. * Vec3::X);
            }
        }
    }
}
#[test]
fn no_mark_or_watch_without_a_sound_shelter_and_the_exact_registered_tile() {
    let mut g = deck();
    raise(&mut g);
    for shift in [Vec3::Y * 0.02, Vec3::X, Vec3::Z, Vec3::Y * 1.1] {
        g.player.p = STEP_OUT.as_vec3() + MID + shift;
        for key in [Enter, Digit1, Digit2] {
            tap(&mut g, key);
            assert!(g.berth.is_none() && g.watch.turn.is_none());
        }
    }
    g.player.p = STEP_OUT.as_vec3() + MID;
    for (p, k) in [
        (QUAY - UP, Air),
        (QUAY - UP, Tide),
        (QUAY + UP, Boards),
        (QUAY + 2 * UP, Air),
        (QUAY + 2 * UP, Leaves),
        (QUAY + IVec3::Z, Air),
        (STEP_OUT + UP, Tide),
        (STEP_OUT + UP, IrisOpen),
        (STEP_OUT, Brick),
        (STEP_OUT - UP, Coil),
        (STEP_OUT + 2 * UP, Air),
        (STEP_OUT + IVec3::X, Boards),
    ] {
        let old = g.world.get(p);
        put(&mut g, p, k);
        for key in [Enter, KeyN, KeyD] {
            tap(&mut g, key);
            assert!(g.berth.is_none() && g.watch.turn.is_none(), "{p} {k:?}");
        }
        put(&mut g, p, old);
    }
    tap(&mut g, Enter);
    assert!(g.berth.is_some());
}
#[test]
fn blocked_void_wet_or_sealed_mark_falls_back_without_removing_a_single_block() {
    let mut g = deck();
    tie(&mut g);
    for (p, k) in [
        (QUAY, Birch),
        (QUAY - UP, Air),
        (QUAY + UP, Brick),
        (QUAY + 2 * UP, Air),
        (STEP_OUT, Boards),
        (STEP_OUT, Tide),
        (STEP_OUT + UP, IrisOpen),
        (STEP_OUT + UP, Tide),
        (STEP_OUT - UP, Air),
        (STEP_OUT - UP, Tide),
        (STEP_OUT - UP, Tread),
        (STEP_OUT + 2 * UP, Air),
        (STEP_OUT + IVec3::X, Masonry),
        (STEP_OUT + IVec3::X + UP, Tide),
        (QUAY + IVec3::Z, Air),
    ] {
        let old = g.world.get(p);
        put(&mut g, p, k);
        lost(&mut g);
        returns(&mut g, HOME);
        assert!(g.berth.is_some());
        put(&mut g, p, old);
    }
    lost(&mut g);
    returns(&mut g, STEP_OUT.as_vec3() + MID);
}
#[test]
fn the_first_seven_rings_can_flood_without_a_wet_return_or_overwriting_builds() {
    let mut g = deck();
    tie(&mut g);
    put(&mut g, STEP_OUT + UP, Tide);
    let at = HOME.floor().as_ivec3();
    // A heavily modified fixture on the real edition. Preserve the mark
    // but flood its clearance and also surround the original dock.
    for x in -6..=6 {
        for z in -6..=6 {
            for y in 1..TOP {
                let p = ivec3(x, y, z + 5);
                if !matches!(g.world.get(p), Bed | Beacon) {
                    g.world.changes[0].insert(p.to_array(), Tide);
                }
            }
        }
    }
    g.world.cross(Realm::Sound, IVec2::ZERO);
    let changes = g.world.changes.clone();
    let stock = g.pack.slots.clone();
    let clock = g.clock;
    let elapsed = g.played;
    lost(&mut g);
    tap(&mut g, Enter);
    let tile = cell(g.player.p, g.player.carry, Vec3::Y * 0.004);
    let disp = (tile - at).abs();
    assert!(disp.x.max(disp.z) > 6);
    assert_eq!(g.pane, Pane::Play);
    assert!(g.dry_landing(tile) && SIDES.iter().any(|d| g.dry_landing(tile + *d)));
    assert_eq!(g.world.changes, changes);
    assert_eq!(g.pack.slots, stock);
    assert_eq!((g.clock, g.played), (clock, elapsed));
    for _ in 0..180 {
        g.tick(STEP);
    }
    assert!(!g.player.swim && !g.player.blocked(&g.world) && g.player.health == 20.);
}
#[test]
fn route_notice_distinguishes_surveyed_unsafe_and_unloaded_berths() {
    let mut g = deck();
    tie(&mut g);
    lost(&mut g);
    assert_eq!(g.return_caption().1, "Wake at the berth");
    put(&mut g, QUAY + 2 * UP, Air);
    assert_eq!(g.return_caption().1, "Return to the landing");
    assert!(g.return_caption().0.contains("roof"));
    g.world.cross(Realm::Sound, IVec2::new(30, 40));
    assert_eq!(g.return_caption().1, "Check berth, else landing");
    returns(&mut g, HOME);
}
#[test]
fn a_sealed_harbour_column_is_not_an_exit() {
    let mut g = deck();
    let here = HOME.floor().as_ivec3();
    for d in SIDES {
        put(&mut g, here + d, Boards);
        put(&mut g, here + d + UP, Boards);
    }
    assert!(g.dry_landing(here));
    let before = g.world.changes.clone();
    lost(&mut g);
    tap(&mut g, Enter);
    let tile = cell(g.player.p, g.player.carry, Vec3::Y * 0.004);
    assert_ne!(here, tile);
    assert_eq!(g.pane, Pane::Play);
    assert!(g.dry_landing(tile) && SIDES.iter().any(|d| g.dry_landing(tile + *d)));
    assert_eq!(before, g.world.changes);
}
#[test]
fn purl_has_priority_over_the_morning_watch_and_recovery() {
    let mut g = deck();
    tie(&mut g);
    let s: Value =
        serde_json::from_slice(include_bytes!("../tests/fixtures/p9-wait.json")).unwrap();
    let mut p: crate::leaf::Post = serde_json::from_value(s["post"].clone()).unwrap();
    for at in [STEP_OUT, STEP_OUT + IVec3::X] {
        p.feet = at.to_array();
        g.post = Some(p);
        lost(&mut g);
        returns(&mut g, HOME);
        assert_eq!(g.post, Some(p));
        assert_eq!(g.world.get(at), Air);
    }
}
#[test]
fn recall_does_not_spend_a_mark_and_crossing_does_not_pay_for_a_shortcut() {
    let mut g = deck();
    tie(&mut g);
    let home = g.berth;
    g.player.health = 8.;
    g.action(Action::Recall, false);
    assert_ne!(g.player.p, HOME);
    g.action(Action::Recall, false);
    assert_eq!(g.player.p, HOME);
    assert_eq!(g.player.health, 8.);
    assert_eq!(g.berth, home);
    g.cross(Realm::Hollow);
    assert_eq!(g.world.realm, Realm::Hollow);
    let landing = g.player.p;
    lost(&mut g);
    returns(&mut g, landing);
    assert_eq!(g.world.realm, Realm::Hollow);
    g.cross(Realm::Sound);
    assert_eq!(g.player.p, HOME);
    assert_eq!(g.berth, home);
    g.bearings.abroad = true;
    lost(&mut g);
    returns(&mut g, HOME);
    assert!(!g.bearings.abroad);
    lost(&mut g);
    returns(&mut g, STEP_OUT.as_vec3() + MID);
}
#[test]
fn a_watch_is_not_a_free_tick_of_food_growth_or_manufacture() {
    for hz in [24, 30, 45, 60, 120] {
        let mut g = deck();
        tie(&mut g);
        g.player.food = 5.;
        g.player.health = 4.;
        g.pack.slots[2] = Stack::new(Bar, 3);
        let kiln = [0, 12, 43, 0];
        let plot = [0, 12, 43, 1];
        g.garden.insert(plot, 117);
        g.fires
            .insert(kiln, Firing::start(15, Stack::new(Bar, 3), true));
        let kit = g.pack.slots.clone();
        let mark = g.berth;
        let time = g.time;
        let played = g.played;
        let garden = g.garden.clone();
        let fires = g.fires.clone();
        for (code, target) in [
            (Digit2, 0.795),
            (Digit1, 0.270),
            (KeyN, 0.795),
            (KeyD, 0.270),
        ] {
            raise(&mut g);
            tap(&mut g, code);
            tap(&mut g, Delete);
            tap(&mut g, Digit1);
            let before = g.clock;
            let mut steps = 0;
            let mut last = g.clock;
            let mut total = 0.;
            while g.pane == Pane::Watch {
                g.tick(1. / hz as f32);
                if g.pane == Pane::Watch {
                    assert_eq!(g.clock, before);
                }
                let view = g.view();
                assert!(view.forward.is_normalized());
                let d = (view.clock - last).rem_euclid(1.);
                assert!(d < 0.015, "{d}, from {last} to {} / {hz}", view.clock);
                total += d;
                last = view.clock;
                steps += 1;
                assert!(steps <= 6 * hz + 1);
            }
            assert!(steps >= 6 * hz - 1 && total > 0.3);
            assert_eq!(g.clock, target);
            assert_eq!(
                (g.berth, g.player.food, g.player.health, g.played, g.time),
                (mark, 5., 4., played, time)
            );
            assert_eq!(g.garden, garden);
            assert_eq!(g.fires, fires);
            assert_eq!(g.pack.slots, kit);
        }
    }
}
#[test]
fn keyboard_cancel_blur_and_changed_roof_roll_back_the_sky() {
    let mut g = deck();
    for by in 0..3 {
        let before = g.clock;
        raise(&mut g);
        tap(&mut g, Digit2);
        for _ in 0..100 {
            g.tick(1. / 30.);
        }
        assert_ne!(g.view().clock, before);
        match by {
            0 => tap(&mut g, Escape),
            1 => {
                g.pause();
                assert_eq!(g.pane, Pane::Pause);
                g.open(Pane::Play);
            }
            _ => {
                put(&mut g, QUAY + UP * 2, Air);
                g.tick(STEP);
            }
        }
        assert_eq!(g.pane, Pane::Play);
        assert_eq!(g.view().clock, before);
        assert!(g.berth.is_none());
        assert_eq!(g.player.p, STEP_OUT.as_vec3() + MID);
    }
}
#[test]
fn mining_a_marked_berth_cuts_the_mark_no_matter_who_replaces_it() {
    let mut g = deck();
    tie(&mut g);
    g.click(true, true);
    for _ in 0..95 {
        g.tick(STEP);
    }
    g.click(true, false);
    assert_eq!(g.world.get(QUAY), Air);
    assert_eq!(
        g.pack.count(Bunk)
            + g.drops
                .iter()
                .filter(|d| d.stack.kind == Bunk)
                .map(|d| d.stack.n)
                .sum::<u16>(),
        1
    );
    assert!(g.berth.is_none());
    put(&mut g, QUAY, Bunk);
    lost(&mut g);
    returns(&mut g, HOME);
}
struct Record(PathBuf);
impl Record {
    fn new() -> anyhow::Result<Self> {
        Ok(Self(save::fixture("watch")?))
    }
    fn cycle(&self, g: &mut Game, state: Pane) -> anyhow::Result<()> {
        let kit = g.pack.slots.clone();
        let berth = g.berth;
        let clock = g.clock;
        save::write(&self.0, g)?;
        let mut opened = Game::new(SEED, false);
        save::start(&self.0, &mut opened, false)?;
        assert_eq!(opened.pane, state);
        assert!(opened.watch.turn.is_none());
        assert_eq!(opened.pack.slots, kit);
        assert_eq!(opened.berth, berth);
        assert_eq!(opened.clock, clock);
        *g = opened;
        Ok(())
    }
}
impl std::ops::Drop for Record {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn same_tick_watch_and_reel_shelves_are_exclusive_and_leave_stale_entries_untouched()
-> anyhow::Result<()> {
    use std::{collections::HashSet, fs, sync::Barrier, thread};
    let root = Record::new()?;
    for family in ["watch", "reel"] {
        let base = root.0.join(family).join("target");
        assert!(!base.exists());
        let stamp = 42;
        let stem = format!("{family}-{}-{stamp}", std::process::id());
        let prior = save::reserve_fixture(&base, family, stamp)?;
        assert_eq!(prior, base.join(&stem));
        let note = prior.join("occupied");
        let file = base.join(format!("{stem}-1"));
        fs::write(&note, b"earlier test")?;
        fs::write(&file, b"foreign file")?;
        let gate = Barrier::new(8);
        let records = thread::scope(|s| {
            let jobs: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        gate.wait();
                        save::reserve_fixture(&base, family, stamp).map(Record)
                    })
                })
                .collect();
            jobs.into_iter()
                .map(|job| job.join().unwrap())
                .collect::<std::io::Result<Vec<_>>>()
        })?;
        let paths: HashSet<_> = records.iter().map(|r| r.0.clone()).collect();
        assert_eq!(paths.len(), 8);
        assert!(!paths.contains(&prior) && !paths.contains(&file));
        for record in &records {
            assert!(fs::read_dir(&record.0)?.next().is_none());
            fs::write(record.0.join("occupied"), b"own test")?;
        }
        drop(records);
        assert!(paths.iter().all(|p| !p.exists()));
        assert_eq!(fs::read(note)?, b"earlier test");
        assert_eq!(fs::read(&file)?, b"foreign file");
        assert!(save::reserve_fixture(&file, family, stamp).is_err());
    }
    Ok(())
}

#[test]
fn exhausted_test_shelf_never_claims_an_occupied_path() -> anyhow::Result<()> {
    use std::{fs, io::ErrorKind};
    let root = Record::new()?;
    let stem = format!("watch-{}-33", std::process::id());
    fs::create_dir(root.0.join(&stem))?;
    for i in 1..128 {
        fs::create_dir(root.0.join(format!("{stem}-{i}")))?;
    }
    assert_eq!(
        save::reserve_fixture(&root.0, "watch", 33)
            .unwrap_err()
            .kind(),
        ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read_dir(&root.0)?.count(), 128);
    Ok(())
}
#[test]
fn interruption_loss_recovery_and_broken_roof_all_cross_disk() -> anyhow::Result<()> {
    let mut g = deck();
    let dir = Record::new()?;
    tie(&mut g);
    dir.cycle(&mut g, Pane::Play)?;
    raise(&mut g);
    tap(&mut g, Digit2);
    for _ in 0..19 {
        g.tick(1. / 8.);
    }
    assert_ne!(g.view().clock, g.clock);
    dir.cycle(&mut g, Pane::Play)?;
    lost(&mut g);
    dir.cycle(&mut g, Pane::Lost)?;
    returns(&mut g, STEP_OUT.as_vec3() + MID);
    dir.cycle(&mut g, Pane::Play)?;
    put(&mut g, QUAY + UP * 2, Air);
    lost(&mut g);
    dir.cycle(&mut g, Pane::Lost)?;
    returns(&mut g, HOME);
    dir.cycle(&mut g, Pane::Play)?;
    assert!(g.berth.is_some());
    Ok(())
}
#[test]
fn prior_versions_foreign_mark_coordinates_and_stale_chest_claims_fail_closed() -> anyhow::Result<()>
{
    let mut g = deck();
    tie(&mut g);
    let dir = Record::new()?;
    save::write(&dir.0, &mut g)?;
    let path = save::file(&dir.0, false);
    let s: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    for (i, key) in [
        "door",
        "door",
        "chest",
        "chest",
        "chest",
        "shore",
        "ghost",
        "bad-revision",
        "duplicate",
        "no-berth",
        "old-pin",
    ]
    .into_iter()
    .enumerate()
    {
        let mut d = s.clone();
        let m = &mut d["berth"];
        match i {
            0 | 1 => m[key] = if i == 0 { json!(4) } else { json!(255) },
            2 => m[key] = json!([i32::MAX, 43, -1]),
            3 => m[key] = json!([15, i32::MIN, -1]),
            4 => m[key] = json!([13, 43, -1]),
            5 => m[key] = json!("Orchard"),
            6 => m[key] = json!(false),
            7 => d["revision"] = json!(10),
            8 => d["edits"][0]
                .as_array_mut()
                .unwrap()
                .push(json!([[15, 43, -1], "Bunk"])),
            9 => {
                d["berth"] = Value::Null;
                d["revision"] = json!(10);
            }
            _ => {
                d = serde_json::from_slice(include_bytes!(
                    "../tests/fixtures/p10-expedition.json"
                ))?;
                d["recipe_pin"] = json!(45);
            }
        }
        let bytes = serde_json::to_vec(&d)?;
        std::fs::write(&path, &bytes)?;
        let mut untouched = Game::new(77, false);
        assert!(
            save::start(&dir.0, &mut untouched, false).is_err(),
            "case {key}"
        );
        assert_eq!(untouched.world.seed, 77);
        assert_eq!(std::fs::read(&path)?, bytes);
    }
    Ok(())
}
#[test]
fn at_six_sizes_use_actual_visible_controls_including_when_unavailable() {
    let ctx = egui::Context::default();
    let mut j = Journal::default();
    for size in [
        [600, 350],
        [1024, 640],
        [1280, 720],
        [1920, 1080],
        [3456, 2234],
        [5120, 1440],
    ] {
        let mut g = deck();
        let click = |j: &mut Journal, g: &mut Game, c: Cmd, right: bool| {
            j.draw(&ctx, g, size).drop_without_applying_deltas();
            let rect = j.hits.iter().find(|h| h.1 == Action::Watch(c)).unwrap().0;
            for x in [rect.left() + 2., rect.center().x, rect.right() - 2.] {
                j.pointer = [x * j.scale, rect.center().y * j.scale];
                g.hover = j.hit();
                assert_eq!(g.hover, Action::Watch(c));
            }
            g.click(!right, true);
            g.click(!right, false);
        };
        raise(&mut g);
        click(&mut j, &mut g, Cmd::Moor, true);
        assert!(g.berth.is_none());
        click(&mut j, &mut g, Cmd::Moor, false);
        assert!(g.berth.is_some());
        raise(&mut g);
        click(&mut j, &mut g, Cmd::Dusk, false);
        assert_eq!(g.watch.turn, Some(Cmd::Dusk));
        tap(&mut g, Escape);
        raise(&mut g);
        click(&mut j, &mut g, Cmd::Clear, false);
        assert!(g.berth.is_none());
        raise(&mut g);
        put(&mut g, QUAY + UP * 2, Air);
        j.draw(&ctx, &mut g, size).drop_without_applying_deltas();
        assert_eq!(
            j.hits.iter().map(|h| h.1).collect::<Vec<_>>(),
            [Action::Watch(Cmd::Back)]
        );
        click(&mut j, &mut g, Cmd::Back, false);
        assert_eq!(g.pane, Pane::Play);
    }
}

#[test]
fn port_berth_accepts_each_placed_lantern_and_a_ceramic_roof_across_disk() -> anyhow::Result<()> {
    for light in [Lamp, PearlShade, BlueShade] {
        for height in [0, 1] {
            let mut g = deck();
            let spot = QUAY + IVec3::Z + height * UP;
            // The test supplies the shelter and one lantern. Placement,
            // debit, tying the mark, recovery and both reopens are live.
            put(&mut g, QUAY + 2 * UP, Celadon);
            put(&mut g, STEP_OUT + 2 * UP, CobaltRose);
            put(&mut g, spot, Air);
            put(&mut g, spot - UP, SaltAshlar);
            g.select(0);
            g.pack.slots[0] = Stack::new(light, 1);
            g.player.face(spot.as_vec3() + vec3(0.75, -0.01, 0.65));
            g.aim();
            assert_eq!(g.focus.map(|h| h.p + h.normal), Some(spot));
            g.click(false, true);
            g.click(false, false);
            assert!(g.pack.slots[0].empty());
            assert_eq!(g.world.get(spot), light);
            g.player.face(QUAY.as_vec3() + Vec3::splat(0.5));
            g.aim();
            tie(&mut g);
            let dir = Record::new()?;
            dir.cycle(&mut g, Pane::Play)?;
            assert!(g.berth.unwrap().examine(&g).good());
            lost(&mut g);
            dir.cycle(&mut g, Pane::Lost)?;
            assert_eq!(g.world.get(spot), light);
            assert_eq!(g.world.get(QUAY + 2 * UP), Celadon);
            assert_eq!(g.world.get(STEP_OUT + 2 * UP), CobaltRose);
            returns(&mut g, STEP_OUT.as_vec3() + MID);

            // A bright stone in the same socket keeps the mark, not its safety.
            put(&mut g, spot, Amber);
            lost(&mut g);
            returns(&mut g, HOME);
            assert!(g.berth.is_some());
        }
    }
    Ok(())
}

#[test]
fn port_berth_rejects_raw_light_and_misplaced_lanterns() {
    let mut g = deck();
    let socket = QUAY + IVec3::Z;
    put(&mut g, socket, Air);
    raise(&mut g);
    for (p, light) in [
        (socket, Amber),
        (socket, Glint),
        (socket + UP, Pearl),
        (socket, SeaGlass),
        (socket, Hearth),
        (socket + UP * 2, PearlShade),
        (socket + IVec3::Z, BlueShade),
    ] {
        assert!(light.glow() > 0);
        put(&mut g, p, light);
        let survey = g.proposed_berth().unwrap().1;
        assert!(!survey.lamp && !survey.good(), "{light:?} at {p:?}");
        tap(&mut g, Enter);
        assert!(g.berth.is_none() && g.watch.turn.is_none());
        put(&mut g, p, Air);
    }
}
