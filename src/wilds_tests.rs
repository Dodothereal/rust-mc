use super::*;
use crate::{
    pack::Stack,
    save,
    sim::first_light::Berth,
    terrain::{SEED, key_at},
};
use glam::ivec3;
use winit::keyboard::KeyCode::ShiftLeft;

// The test stage has no natural forage within 14 cells except the tagged
// square. The integration film, in contrast, uses actual rolled landscapes.
fn stage(shore: Realm) -> (Game, IVec3) {
    let area = (10..100)
        .map(|x| [x, 0])
        .find(|&p| species(SEED, shore, p).hostile())
        .unwrap();
    let at = ivec3(area[0] * WIDTH + 5, 76, 5);
    let mut g = Game::new(SEED, false);
    g.world = World::new(SEED, shore, key_at(at), 2, Default::default());
    g.visits = 1 | (1 << shore as u8);
    for x in -2..=2 {
        for z in -2..=4 {
            let p = at + ivec3(x, 0, z);
            for y in 0..4 {
                g.world.edit(p + IVec3::Y * y, Air);
            }
            g.world.edit(p - IVec3::Y, Sward);
        }
    }
    g.player.p = at.as_vec3() + ORIGIN + Vec3::Z * 2.;
    g.played = FIRST_WATCH + 5.;
    g.intro = 0.;
    g.arrivals = 0.;
    g.wilds.grace = 0;
    g.wilds.scan = 59;
    let mut r = Resident::start(at, species(SEED, shore, area), 111);
    r.yaw = PI;
    g.player.face(r.at(Vec3::ZERO) + Vec3::Y * r.animal.core());
    g.wilds.shores[shore as usize].push(r);
    assert!(g.wilds.valid(SEED, g.visits));
    assert!(footing(&g.world, at));
    (g, at)
}
fn first(g: &Game) -> &Resident {
    &g.wilds.shores[g.world.realm as usize][0]
}
fn run(g: &mut Game, n: u16) {
    for _ in 0..n {
        g.wild_step();
    }
}
#[test]
fn three_shores_have_distinct_telegraphs_and_bounded_damage() {
    for shore in Realm::all() {
        let (mut g, _) = stage(shore);
        let kind = first(&g).animal;
        run(&mut g, kind.telegraph());
        assert_eq!(first(&g).charge(), 1.);
        assert_eq!(g.player.health, 20.);
        assert!(g.cues.contains(&Cue::Buoy(2)));
        g.wild_step();
        assert_eq!(first(&g).charge(), 0.);
        assert_eq!(
            g.player.health,
            if shore == Realm::Hollow { 17. } else { 18. }
        );
        assert!(g.cues.contains(&Cue::Hurt));
        let before = g.player.health;
        run(&mut g, kind.recovery());
        assert_eq!(before, g.player.health);
        assert!(g.wilds.valid(SEED, g.visits));
    }
}
#[test]
fn no_attack_at_the_landing_on_arrival_by_berth_or_in_workshop() {
    for realm in Realm::all() {
        for x in -11..=11 {
            for z in -11..=11 {
                let p = ivec3(x * WIDTH, 0, z * WIDTH);
                let d = p.as_vec3() + vec3(5., 0., 5.);
                if d.length_squared() < REFUGE * REFUGE {
                    assert!(!species(SEED, realm, [x, z]).hostile());
                }
            }
        }
    }
    let (mut g, at) = stage(Realm::Sound);
    g.wilds.arrival();
    run(&mut g, WAKE);
    assert_eq!(g.player.health, 20.);
    assert_eq!(first(&g).charge, 0);
    for mode in 0..6 {
        g.played = if mode == 0 {
            FIRST_WATCH - 0.01
        } else {
            FIRST_WATCH + 0.01
        };
        g.creative = mode == 1;
        g.log.aboard = mode == 2;
        g.berth = (mode == 3).then_some(Berth {
            shore: Realm::Sound,
            chest: (at + IVec3::Z * 3).to_array(),
            door: 0,
        });
        g.arrivals = if mode == 4 { 0.4 } else { 0. };
        g.portal = (mode == 5).then_some(Realm::Hollow);
        assert!(safe(&g));
        run(&mut g, 208);
        assert_eq!(first(&g).charge, 0);
        assert_eq!(g.player.health, 20.);
    }
}
#[test]
fn cover_strafe_or_distance_cancel_a_latched_charge() {
    for condition in 0..5 {
        let (mut g, at) = stage(Realm::Sound);
        run(&mut g, 110);
        assert!(first(&g).charge > 0);
        match condition {
            0 => {
                assert!(g.world.edit(at + IVec3::Z + IVec3::Y, Boards));
            }
            1 => {
                assert!(g.world.edit(at + IVec3::Z, Boards));
            }
            2 => g.player.p += Vec3::Z,
            3 => g.player.p += 2. * Vec3::X - 2. * Vec3::Z,
            _ => {
                assert!(g.world.edit(at + IVec3::Z + IVec3::Y, Bellglass));
            }
        }
        run(&mut g, 65);
        assert_eq!(g.player.health, 20.);
        assert_eq!(first(&g).charge, 0);
        assert!(!g.repel_wild());
        assert_eq!(first(&g).pulse(), 0.);
    }
}
#[test]
fn a_non_target_is_not_a_free_parry() {
    let (mut g, at) = stage(Realm::Sound);
    assert!(!g.repel_wild());
    run(&mut g, 41);
    assert_eq!(g.wild_target(), Some(0));
    assert!(!g.show_target());
    let toward = g.player.yaw;
    g.player.yaw += PI;
    assert!(g.show_target());
    assert!(!g.repel_wild());
    g.player.yaw = toward;
    g.press(ShiftLeft, true);
    assert!(!g.repel_wild());
    g.press(ShiftLeft, false);
    g.portal = Some(Realm::Hollow);
    assert!(!g.repel_wild());
    g.portal = None;
    g.log.aboard = true;
    assert!(!g.repel_wild());
    g.log.aboard = false;
    g.pane = Pane::Pack;
    assert!(!g.repel_wild());
    let frozen = g.wilds.clone();
    run(&mut g, 120);
    assert_eq!(frozen, g.wilds);
    g.pane = Pane::Play;
    g.world.realm = Realm::Orchard;
    assert!(!g.repel_wild());
    g.world.realm = Realm::Sound;
    let here = g.player.p;
    for away in [Vec3::Z * 3., Vec3::X * 2.] {
        g.player.p = at.as_vec3() + ORIGIN + away;
        g.player
            .face(at.as_vec3() + ORIGIN + Vec3::Y * first(&g).animal.core());
        assert_eq!(g.wild_target(), None);
        assert!(g.show_target());
        assert!(!g.repel_wild());
    }
    g.player.p = here + Vec3::Z * 3.;
    g.player
        .face(at.as_vec3() + ORIGIN + Vec3::Y * first(&g).animal.core());
    assert!(!g.repel_wild());
    g.player.p = here;
    g.player
        .face(at.as_vec3() + ORIGIN + Vec3::Y * first(&g).animal.core());
    assert!(g.world.edit(at + IVec3::Z + IVec3::Y, Boards));
    assert!(!g.repel_wild());
    assert!(g.world.edit(at + IVec3::Z + IVec3::Y, Air));
    assert!(g.repel_wild());
    assert!(!g.repel_wild());
}
#[test]
fn real_rmb_consumes_the_press_not_its_item_and_does_not_repeat() {
    let (mut g, at) = stage(Realm::Sound);
    g.pack.slots[0] = Stack::new(Boards, 8);
    g.select(0);
    g.world.edit(at - IVec3::Z, Slate);
    g.aim();
    let terrain = g.world.changes.clone();
    run(&mut g, 76);
    g.click(false, true);
    assert!(g.pending_save);
    assert!(!g.keys.right);
    for _ in 0..100 {
        g.tick(STEP);
    }
    g.click(false, false);
    assert_eq!(g.world.changes, terrain);
    assert_eq!(g.pack.count(Boards), 8);
    assert!(g.drops.is_empty());
    assert_eq!(g.wilds.quiet[0][0].left, SLEEP - 100);
    assert!(g.wilds.valid(SEED, g.visits));
    assert!(g.wilds.asleep(Realm::Sound, first(&g)) > 0.999);
    // No target this time; the same input must reach ordinary placement.
    g.player.face((at - IVec3::Z).as_vec3() + Vec3::splat(0.5));
    g.aim();
    g.click(false, true);
    g.click(false, false);
    assert_eq!(g.pack.count(Boards), 7);
}
#[test]
fn rows_round_trip_and_a_forgery_cannot_replace_the_live_world() {
    let (mut g, _) = stage(Realm::Sound);
    let dir = std::path::Path::new("target").join(format!(
        "wilds-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::fs::create_dir(&dir).unwrap();
    run(&mut g, 48);
    save::write(&dir, &mut g).unwrap();
    let before = g.wilds.shores.clone();
    save::start(&dir, &mut g, false).unwrap();
    assert_eq!(before, g.wilds.shores);
    assert!(!g.repel_wild()); // Can't farm a frozen warning.
    assert_eq!(g.wilds.grace, WAKE);
    for _ in 0..WAKE {
        g.tick(STEP);
    }
    assert_eq!(g.player.health, 20.);
    for _ in 0..580 {
        g.tick(STEP);
        if first(&g).charge > 0 {
            break;
        }
    }
    g.player
        .face(first(&g).at(Vec3::ZERO) + Vec3::Y * first(&g).animal.core());
    assert!(g.repel_wild());
    save::write(&dir, &mut g).unwrap();
    let marks = g.wilds.quiet.clone();
    save::start(&dir, &mut g, false).unwrap();
    assert_eq!(marks, g.wilds.quiet);
    let path = save::file(&dir, false);
    let data = std::fs::read(&path).unwrap();
    let mut bad: serde_json::Value = serde_json::from_slice(&data).unwrap();
    bad["wilds"]["quiet"][0][0]["left"] = serde_json::json!(0);
    std::fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
    let keep = g.wilds.clone();
    assert!(save::start(&dir, &mut g, false).is_err());
    assert_eq!(g.wilds, keep);
    assert_eq!(g.player.health, 20.);
    // Legacy files without a wildlife ledger remain valid.
    bad.as_object_mut().unwrap().remove("wilds");
    std::fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
    save::start(&dir, &mut g, false).unwrap();
    assert!(g.wilds.empty());
    g.wild_step();
    assert!(g.wilds.valid(SEED, g.visits));
}
#[test]
fn far_meridian_walks_are_contiguous_and_persist_mid_stride() {
    for x in [-1_999_994, 1_999_991] {
        let at = ivec3(x, 12, -32);
        for dy in [-1, 0, 1] {
            let b = at + ivec3(0, dy, 1);
            let area = patch(at);
            let mut r = Resident::start(at, species(SEED, Realm::Orchard, area), 7);
            r.pause = 0;
            r.edge = Some(Crossing {
                to: b.to_array(),
                tick: 0,
                haste: true,
            });
            let origin = at.as_vec3();
            let mut prev = r.at(origin);
            while r.edge.is_some() {
                assert!(r.valid(SEED, Realm::Orchard));
                let recovered: Resident =
                    serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
                assert_eq!(r.at(origin), recovered.at(origin));
                r.step_edge();
                let now = r.at(origin);
                assert!(now.distance(prev) < 0.054, "{prev:?} -> {now:?}");
                if dy > 0 && now.z > 0.51 {
                    assert!(now.y >= 0.9999);
                }
                if dy < 0 && now.y < -0.01 {
                    assert!(now.z > 1.49);
                }
                prev = now;
            }
            assert_eq!(r.tile(), b);
            assert_eq!(r.at(origin), ORIGIN + (b - at).as_vec3());
        }
    }
}
#[test]
fn validation_rejects_unvisited_cross_patch_and_malformed_actors() {
    let (g, _) = stage(Realm::Sound);
    let clean = g.wilds.clone();
    assert!(!clean.valid(SEED, 0));
    let mut dup = clean.clone();
    dup.shores[0].push(first(&g).clone());
    assert!(!dup.valid(SEED, 1));
    for n in 0..9 {
        let mut bad = clean.clone();
        let r = &mut bad.shores[0][0];
        let to = r.tile() + IVec3::Z;
        r.pause = 0;
        match n {
            0 => r.feet[0] = i32::MAX,
            1 => r.charge = u16::MAX,
            2 => r.animal = Thistle,
            3 => r.yaw = f32::NAN,
            4 => {
                r.edge = Some(Crossing {
                    to: (to + IVec3::X).to_array(),
                    tick: 0,
                    haste: true,
                })
            }
            5 => {
                r.edge = Some(Crossing {
                    to: to.to_array(),
                    tick: 255,
                    haste: false,
                })
            }
            6 => {
                r.charge = 1;
                r.rest = 2;
            }
            7 => {
                r.edge = Some(Crossing {
                    to: [i32::MIN, 0, 0],
                    tick: 2,
                    haste: false,
                })
            }
            _ => {
                r.edge = Some(Crossing {
                    to: (to + IVec3::X * WIDTH).to_array(),
                    tick: 0,
                    haste: false,
                })
            }
        }
        assert!(!bad.valid(SEED, 1), "variant {n} accepted");
    }
}
#[test]
fn mining_flooding_or_a_low_beam_never_rehomes_an_actor_at_the_player() {
    let (mut g, at) = stage(Realm::Sound);
    let ledge = at + IVec3::Y + IVec3::X;
    g.world.edit(ledge - IVec3::Y, Basalt);
    assert!(lane(&g.world, at, ledge));
    assert!(g.world.edit(at + IVec3::Y * 2, Boards));
    assert!(!lane(&g.world, at, ledge));
    assert!(!lane(&g.world, ledge, at));
    let actor = first(&g).clone();
    for (p, k) in [(at - IVec3::Y, Air), (at, Tide), (at + IVec3::Y, Boards)] {
        g.wilds.shores[0] = vec![actor.clone()];
        let old = g.world.get(p);
        assert!(g.world.edit(p, k));
        g.wild_step();
        assert!(g.wilds.shores[0].is_empty());
        assert!(g.world.edit(p, old));
    }
}
#[test]
fn natural_habitats_are_seeded_bounded_nonempty_and_respect_terrain() {
    let mut seen = [false; 8];
    let mut g = Game::new(SEED, false);
    for shore in Realm::all() {
        for x in [0, 120, -174, 260, -283] {
            let center = ivec3(x, 16, -24);
            g.world = World::new(SEED, shore, key_at(center), 4, Default::default());
            g.visits |= 1 << shore as u8;
            g.player.p = center.as_vec3() + ORIGIN;
            g.wilds = Wilds::default();
            g.wilds.arrival();
            g.wild_step();
            let first = g.wilds.locals(shore).to_vec();
            assert!(first.len() <= LIVE);
            if x == 0 {
                assert!(!first.is_empty());
            }
            for r in &first {
                assert!(r.grounded(&g.world));
                seen[r.animal as usize] = true;
            }
            g.wilds = Wilds::default();
            g.wilds.arrival();
            g.wild_step();
            assert_eq!(first, g.wilds.locals(shore));
            run(&mut g, 200);
            assert!(g.wilds.valid(SEED, g.visits));
        }
    }
    assert!(seen.into_iter().all(|v| v), "not all encountered: {seen:?}");
}

// A truce belongs to land, not an ephemeral actor slot. It must neither
// evaporate when the actor streams out nor run on another shore's clock.
#[test]
fn truce_outlives_the_actor_and_ticks_only_on_its_own_shore() {
    let (mut g, at) = stage(Realm::Sound);
    run(&mut g, 40);
    assert!(g.repel_wild());
    let actor = first(&g).clone();
    let near = g.player.p;
    g.player.p += Vec3::X * (STEP_OUT + 3.);
    g.wild_step();
    assert!(g.wilds.shores[0].is_empty());
    assert_eq!(g.wilds.quiet[0][0].left, SLEEP - 1);
    g.world.realm = Realm::Hollow;
    g.visits |= 1 << Realm::Hollow as u8;
    g.wilds.scan = 59;
    run(&mut g, 43);
    assert_eq!(g.wilds.quiet[0][0].left, SLEEP - 1);
    g.world.realm = Realm::Sound;
    g.player.p = near;
    g.wilds.shores[0].push(actor);
    // Let the entire 90 s run rather than forcing the last tick.
    run(&mut g, SLEEP - 2);
    assert_eq!(g.wilds.quiet[0][0].left, 1);
    assert_eq!(first(&g).tile(), at);
    assert_eq!(first(&g).charge, 0);
    assert_eq!(g.player.health, 20.);
    assert!(g.wilds.valid(SEED, g.visits));
    g.wild_step();
    assert!(g.wilds.quiet[0].is_empty());
    assert_eq!(first(&g).charge, 1);
    assert_eq!(g.player.health, 20.);
    assert_eq!(g.wild_target(), Some(0));
    assert!(g.wilds.valid(SEED, g.visits));
}

#[test]
fn flagbuck_browses_while_idle_without_nodding_at_each_step() {
    let area = (0..100)
        .map(|x| [x, 0])
        .find(|&p| species(SEED, Realm::Sound, p) == Flagbuck)
        .unwrap();
    let at = ivec3(area[0] * WIDTH + 3, 76, 5);
    let mut r = Resident::start(at, Flagbuck, 883);
    let mut park = Wilds::default();
    park.shores[0].push(r.clone());
    assert!(park.supports(15));
    let old = serde_json::to_string(&r).unwrap();
    assert!(!old.contains("browse"));
    assert_eq!(r, serde_json::from_str::<Resident>(&old).unwrap());
    let g = Game::new(SEED, false);
    r.pause = 146;
    for _ in 0..106 {
        r.advance(&g, true);
    }
    assert_eq!(r.grazing(), 1.);
    assert!(r.valid(SEED, Realm::Sound));
    r.pause = 0;
    let mut last = r.grazing();
    for tick in 0..196 {
        if r.edge.is_none() {
            r.edge = Some(Crossing {
                to: (r.tile() + IVec3::X).to_array(),
                tick: 0,
                haste: false,
            });
            r.pause = 0;
        }
        r.step_edge();
        let now = r.grazing();
        assert!((0.0..0.016).contains(&(last - now)));
        last = now;
        if tick == 47 {
            assert_eq!(now, 0.5);
            let saved = serde_json::to_vec(&r).unwrap();
            let copy: Resident = serde_json::from_slice(&saved).unwrap();
            assert_eq!(copy, r);
            park.shores[0][0] = copy;
            assert!(park.supports(16));
            assert!(!park.supports(15));
            assert!(park.valid(SEED, 1));
            park.shores[0][0].browse = BROWSE + 1;
            assert!(!park.valid(SEED, 1));
        }
    }
    assert_eq!(r.grazing(), 0.);
}

#[test]
fn quiet_ledger_rejects_phantom_areas_bad_timers_and_conflicting_motion() {
    let (mut g, _) = stage(Realm::Sound);
    run(&mut g, 20);
    assert!(g.repel_wild());
    let clean = g.wilds.clone();
    assert!(clean.valid(SEED, g.visits));
    for n in 0..8 {
        let mut bad = clean.clone();
        let m = &mut bad.quiet[0][0];
        match n {
            0 => m.left = 0,
            1 => m.left = SLEEP + 1,
            2 => m.area = [i32::MIN, 0],
            3 => m.area = [0, 0],
            4 => bad.quiet[0].push(clean.quiet[0][0]),
            5 => bad.quiet[2].push(clean.quiet[0][0]),
            6 => bad.shores[0][0].rest = 1,
            _ => {
                bad.shores[0][0].pause = 0;
                bad.shores[0][0].charge = 3;
            }
        }
        assert!(!bad.valid(SEED, g.visits), "bad truce {n} accepted")
    }
}

#[test]
fn nearing_a_thistle_barehanded_and_holding_a_berry_choose_opposite_paths() {
    let area = (0..100)
        .map(|x| [x, 0])
        .find(|&p| species(SEED, Realm::Sound, p) == Thistle)
        .unwrap();
    let at = ivec3(area[0] * WIDTH + 5, 76, 5);
    let mut g = Game::new(SEED, false);
    g.world = World::new(SEED, Realm::Sound, key_at(at), 2, Default::default());
    g.wilds.scan = 59;
    for z in -2..=3 {
        let cell = at + IVec3::Z * z;
        g.world.edit(cell - IVec3::Y, Sward);
        g.world.edit(cell, Air);
        g.world.edit(cell + IVec3::Y, Air);
    }
    let actor = Resident::start(at, Thistle, 181);
    g.player.p = at.as_vec3() + ORIGIN + Vec3::Z * 2.35;
    g.player.crouch = 0.;
    for (held, direction) in [(Air, -1), (Berry, 1)] {
        g.wilds.shores[0] = vec![actor.clone()];
        g.wilds.shores[0][0].pause = 0;
        if held == Berry {
            g.pack.slots[0] = Stack::new(Berry, 3);
        }
        g.select(0);
        let count = g.pack.count(Berry);
        g.wild_step();
        assert_eq!(
            first(&g).edge.unwrap().to,
            (at + IVec3::Z * direction).to_array()
        );
        assert_eq!(g.pack.count(Berry), count);
        assert!(g.wilds.valid(SEED, g.visits));
    }
}

#[test]
fn the_idle_outline_never_labels_a_creature_with_the_block_behind_it() {
    let (mut g, at) = stage(Realm::Sound);
    let far = at - IVec3::Z;
    assert!(g.world.edit(far, Slate));
    g.aim();
    assert_eq!(g.focus.unwrap().p, far);
    assert_eq!(g.wild_target(), None);
    assert!(g.wild_masks_block());
    assert!(!g.show_target());
    assert!(!g.repel_wild());
    g.keys.left = true;
    assert!(g.show_target());
    g.keys.left = false;
    g.keys.right = true;
    assert!(g.show_target());
    g.keys.right = false;
    g.press(ShiftLeft, true);
    assert!(g.show_target());
    g.press(ShiftLeft, false);
    let close = at + IVec3::Z + IVec3::Y;
    assert!(g.world.edit(close, Boards));
    g.aim();
    assert_eq!(g.focus.unwrap().p, close);
    assert!(g.show_target());
    assert!(!g.wild_masks_block());
}
