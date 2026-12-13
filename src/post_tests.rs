//! Independent of the filmed coastal route: a hand-built, isolated trail.
//! These are controlled synthetic fixtures; none run in a player's chart.
use super::*;
use crate::{
    pack::Pack,
    save,
    sim::{Pane, STEP},
    terrain::{SEED, focus_box},
};
use anyhow::Result;
use glam::ivec3;
use winit::keyboard::KeyCode::*;

const NEST: IVec3 = ivec3(-2, 43, 0);
const OWNER: IVec3 = ivec3(0, 43, 0);
const CROP: IVec3 = ivec3(7, 43, 0);
fn tick(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.post_step();
    }
}
fn point(p: IVec3) -> Vec3 {
    p.as_vec3() + MID
}
fn aim(g: &mut Game, p: Vec3) {
    g.player.face(p);
    g.aim();
}
fn aim_purl(g: &mut Game) {
    let a = g.post.unwrap().at(Vec3::ZERO);
    aim(g, a + Vec3::Y * 0.31);
}
fn press(g: &mut Game) {
    g.press(KeyP, true);
    g.press(KeyP, false);
}
fn wild(p: Vec3) -> Wildlife {
    Wildlife {
        pos: p,
        carry: Vec3::ZERO,
        goal: p,
        heading: 1.75,
        phase: 0.21,
        timid: 0.,
        mood: 0.,
        style: 0,
        resting: false,
    }
}
fn track() -> Game {
    let mut g = Game::new(SEED, false);
    g.player.p = point(OWNER) + Vec3::Y * 0.001;
    g.pack = Pack::blank();
    g.pack.slots[0] = Stack::new(Berry, 3);
    g.pack.slots[1] = Stack::new(Ribbon, 1);
    g.pack.slots[12] = Stack::new(Ribbon, 1);
    for x in -5..=9 {
        for z in -2..=2 {
            let p = ivec3(x, 43, z);
            for h in 0..=4 {
                g.world.edit(p + IVec3::Y * h, Air);
            }
            g.world.edit(p - IVec3::Y, Sward);
        }
    }
    assert!(g.world.edit(CROP, Bush));
    g.fauna = vec![wild(point(NEST))];
    aim(&mut g, point(NEST) + Vec3::Y * 0.35);
    g
}
fn fitted() -> Game {
    let mut g = track();
    assert_eq!(g.offer(), Some(Offer::Meet(0)));
    press(&mut g);
    aim_purl(&mut g);
    g.select(1);
    assert_eq!(g.offer(), Some(Offer::Tie));
    press(&mut g);
    g.select(7);
    assert_eq!(g.pack.count(Ribbon), 0);
    assert_eq!(g.pack.count(Berry), 2);
    assert_eq!(g.post.unwrap().sling, Sling::Woven);
    assert!(g.fauna.is_empty());
    tick(&mut g, 80);
    g
}
fn dispatch(g: &mut Game) {
    aim(g, focus_box(CROP, Bush).0);
    assert_eq!(g.offer(), Some(Offer::Send(CROP)));
    press(g);
}
struct Scratch(std::path::PathBuf);
impl Scratch {
    fn new(name: &str) -> Result<Self> {
        let dir = std::path::PathBuf::from("target").join(format!(
            "leaf-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
    fn reload(&self, g: &mut Game) -> Result<()> {
        let post = g.post;
        let pack = g.pack.slots.clone();
        let garden = g.garden.clone();
        save::write(&self.0, g)?;
        let mut next = Game::new(SEED, true);
        save::start(&self.0, &mut next, false)?;
        assert_eq!(next.pane, Pane::Play);
        assert_eq!(next.post, post);
        assert_eq!(next.pack.slots, pack);
        assert_eq!(next.garden, garden);
        if next.post.unwrap().shore == next.world.realm {
            assert!(next.fauna.iter().filter(|a| a.style == 0).count() <= 6);
        }
        *g = next;
        Ok(())
    }
}
impl std::ops::Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn no_gift_by_holding_a_key_through_a_wall_or_from_a_boat() {
    let mut g = track();
    g.world.edit(NEST + IVec3::X, Boards);
    g.world.edit(NEST + IVec3::X + IVec3::Y, Boards);
    press(&mut g);
    assert!(g.post.is_none());
    g.world.edit(NEST + IVec3::X, Air);
    g.world.edit(NEST + IVec3::X + IVec3::Y, Air);
    g.log.aboard = true;
    press(&mut g);
    g.log.aboard = false;
    g.portal = Some(Realm::Hollow);
    press(&mut g);
    g.portal = None;
    g.open(Pane::Pack);
    press(&mut g);
    g.open(Pane::Play);
    g.select(7);
    press(&mut g);
    assert!(g.post.is_none());
    assert_eq!(g.pack.count(Berry), 3);
    g.select(0);
    g.fauna[0].resting = true;
    press(&mut g);
    assert!(g.post.is_none());
    g.fauna[0].resting = false;
    g.fauna[0].pos += vec3(0.35, 0., 0.27);
    let at = g.fauna[0].pos;
    aim(&mut g, at + Vec3::Y * 0.3);
    for _ in 0..10 {
        g.press(KeyP, true);
    }
    g.press(KeyP, false);
    let s = g.post.unwrap();
    assert_eq!(s.at(Vec3::ZERO), at);
    assert_eq!(s.order, Order::Heel);
    assert_eq!(g.pack.count(Berry), 2);
    assert!(g.fauna.is_empty());
    g.select(1);
    g.pack.slots[12] = Stack::default();
    aim_purl(&mut g);
    press(&mut g);
    assert_eq!(g.post.unwrap().sling, Sling::None);
    assert_eq!(g.pack.count(Ribbon), 1);
    let mut prev = at;
    for _ in 0..75 {
        g.post_step();
        let now = g.post.unwrap().at(Vec3::ZERO);
        assert!((now - prev).length() < 0.066);
        prev = now;
    }
}
#[test]
fn a_delivery_must_fit_the_whole_kit_and_survive_every_reopen() -> Result<()> {
    let mut g = fitted();
    let dir = Scratch::new("cargo")?;
    dispatch(&mut g);
    tick(&mut g, 39);
    assert!(g.post.unwrap().moving());
    dir.reload(&mut g)?;
    for _ in 0..440 {
        if matches!(g.post.unwrap().order, Order::Gather { reached: 80, .. }) {
            break;
        }
        assert!(g.post.unwrap().base().x <= 6);
        tick(&mut g, 1);
        assert!(!g.post.unwrap().stuck);
    }
    dir.reload(&mut g)?;
    assert_eq!(g.world.get(CROP), Bush);
    assert!(matches!(
        g.post.unwrap().order,
        Order::Gather { reached: 80, .. }
    ));
    tick(&mut g, 35);
    assert_eq!(g.post.unwrap().sling, Sling::Full);
    assert_eq!(g.world.get(CROP), Seedling);
    assert_eq!(g.garden[&g.site(CROP)], 0);
    assert_eq!(g.pack.count(Berry), 2);
    assert_eq!(
        g.post.unwrap().order,
        Order::Stow {
            bush: CROP.to_array(),
            tick: 9
        }
    );
    let packed = g.post;
    g.press(ShiftLeft, true);
    press(&mut g);
    g.press(ShiftLeft, false);
    press(&mut g);
    assert_eq!(g.post, packed);
    assert!(g.post_reserves(CROP));
    dir.reload(&mut g)?;
    tick(&mut g, 350);
    aim_purl(&mut g);
    assert_eq!(g.offer(), Some(Offer::Take));
    let bar = g.pack.slots.clone();
    g.pack.slots.fill(Stack::new(Boards, Boards.stack()));
    g.pack.slots[3] = Stack::new(Berry, Berry.stack() - 2);
    let full = g.pack.slots.clone();
    for _ in 0..16 {
        press(&mut g);
    }
    assert_eq!(g.pack.slots, full);
    assert_eq!(g.post.unwrap().sling, Sling::Full);
    dir.reload(&mut g)?;
    assert_eq!(g.pack.slots, full);
    g.pack.slots = bar;
    aim_purl(&mut g);
    for _ in 0..22 {
        press(&mut g);
    }
    assert_eq!(g.post.unwrap().sling, Sling::Woven);
    assert_eq!(g.pack.count(Berry), 5);
    dir.reload(&mut g)?;
    for _ in 0..4 {
        aim_purl(&mut g);
        press(&mut g);
    }
    assert_eq!(g.pack.count(Berry), 5);
    assert_eq!(g.world.get(CROP), Seedling);
    Ok(())
}
#[test]
fn a_closed_or_flooded_crossing_never_wins_an_unseen_crop() {
    for k in [Tide, Boards, Iris] {
        let mut g = fitted();
        dispatch(&mut g);
        for z in -2..=2 {
            let p = ivec3(3, 43, z);
            g.world.edit(p, k);
            if k != Tide {
                g.world.edit(p + IVec3::Y, k);
            }
        }
        let here = g.post.unwrap().feet;
        tick(&mut g, 800);
        assert!(g.post.unwrap().stuck);
        assert_eq!(g.post.unwrap().feet, here);
        assert_eq!(g.world.get(CROP), Bush);
        assert_eq!(g.post.unwrap().sling, Sling::Woven);
        for dy in [0, 1] {
            g.world.edit(ivec3(3, 43 + dy, -2), Air);
        }
        let mut detour = false;
        for _ in 0..950 {
            g.post_step();
            let at = g.post.unwrap().at(Vec3::ZERO).floor().as_ivec3();
            if at.x == 3 {
                assert_eq!(at.z, -2);
                detour = true;
            }
            assert!(clear(g.world.get(at)));
        }
        assert!(detour);
        assert_eq!(g.post.unwrap().sling, Sling::Full);
        assert_eq!(g.world.get(CROP), Seedling);
    }
}
#[test]
fn reaping_the_branch_first_cancels_the_delivery_without_creating_fruit() {
    let mut g = fitted();
    dispatch(&mut g);
    for _ in 0..600 {
        if matches!(g.post.unwrap().order, Order::Gather { reached: 105, .. }) {
            break;
        }
        g.post_step();
    }
    assert!(matches!(
        g.post.unwrap().order,
        Order::Gather { reached: 105, .. }
    ));
    g.reap(CROP);
    g.reap(CROP);
    tick(&mut g, 530);
    assert_eq!(g.pack.count(Berry), 5);
    assert_eq!(g.post.unwrap().sling, Sling::Woven);
    assert_eq!(g.post.unwrap().order, Order::Heel);
    assert_eq!(g.world.get(CROP), Seedling);
    assert_eq!(g.garden.len(), 1);
}
#[test]
fn stride_is_continuous_across_a_ledge_and_stops_under_a_low_beam() {
    let mut g = fitted();
    dispatch(&mut g);
    let step = ivec3(3, 43, 0);
    for z in [-2, -1, 1, 2] {
        g.world.edit(step.with_z(z), Tide);
    }
    g.world.edit(step, Boards);
    g.world.edit(step - IVec3::X + IVec3::Y, Boards);
    tick(&mut g, 320);
    assert!(g.post.unwrap().stuck);
    g.world.edit(step - IVec3::X + IVec3::Y, Air);
    let mut up = false;
    let mut down = false;
    let mut previous = g.post.unwrap().at(Vec3::ZERO);
    for _ in 0..870 {
        g.post_step();
        let now = g.post.unwrap().at(Vec3::ZERO);
        assert!((now - previous).length() < 0.08);
        if now.y > previous.y {
            up = true;
            assert_eq!(now.x, previous.x);
        }
        if now.y < previous.y {
            down = true;
            assert_eq!(now.x, previous.x);
        }
        if (2.51..4.49).contains(&now.x) {
            assert_eq!(now.y, 44.);
        }
        previous = now;
    }
    assert!(up && down);
    assert_eq!(g.post.unwrap().sling, Sling::Full);
}
#[test]
fn an_open_iris_waits_for_the_entire_crossing_before_shutting() {
    let mut g = fitted();
    dispatch(&mut g);
    let gate = ivec3(2, 43, 0);
    for z in [-2, -1, 1, 2] {
        g.world.edit(gate.with_z(z), Tide);
    }
    assert!(g.world.edit(gate, IrisOpen));
    assert!(g.world.edit(gate + IVec3::Y, IrisOpen));
    // Synchronize one genuine choir beat in the middle of the opening.
    tick(&mut g, 65);
    assert!(g.post_reserves(gate));
    assert!(g.post_reserves(gate - IVec3::Y));
    for _ in 0..23 {
        g.post_step();
        g.choir_step(STEP);
        assert_eq!(g.world.get(gate), IrisOpen);
        assert_eq!(g.world.get(gate + IVec3::Y), IrisOpen);
    }
    tick(&mut g, 84);
    assert!(!g.post_reserves(gate));
    for _ in 0..30 {
        g.choir_step(STEP);
    }
    assert_eq!(g.world.get(gate), Iris);
    assert_eq!(g.world.get(gate + IVec3::Y), Iris);
    tick(&mut g, 720);
    assert!(
        g.post
            .is_some_and(|s| s.stuck && s.sling == Sling::Full && s.feet[0] > 2)
    );
}
#[test]
fn identical_job_on_four_draw_rates_and_a_foreign_shore() -> Result<()> {
    let mut result = None;
    for hz in [24, 30, 60, 120] {
        let mut g = fitted();
        dispatch(&mut g);
        for _ in 0..(hz * 7) {
            g.tick(1. / hz as f32);
        }
        let s = g.post.unwrap();
        assert_eq!(s.sling, Sling::Full);
        let end = (s.feet, s.order, s.sling, g.pack.count(Berry));
        assert_eq!(*result.get_or_insert(end), end);
    }
    let dir = Scratch::new("away")?;
    let mut g = fitted();
    dispatch(&mut g);
    tick(&mut g, 96);
    let s = g.post.unwrap();
    g.world.cross(Realm::Hollow, glam::IVec2::ZERO);
    g.respawn();
    g.visits |= 2;
    g.populate();
    tick(&mut g, 500);
    assert_eq!(g.post, Some(s));
    assert!(g.offer().is_none());
    dir.reload(&mut g)?;
    g.world.cross(Realm::Sound, glam::IVec2::ZERO);
    g.player.p = point(OWNER) + Vec3::Y * 0.001;
    g.populate();
    tick(&mut g, 650);
    assert_eq!(g.post.unwrap().sling, Sling::Full);
    assert_eq!(g.world.get(CROP), Seedling);
    Ok(())
}
#[test]
fn no_bridge_is_built_or_removed_through_a_waiting_companion() -> Result<()> {
    let mut g = fitted();
    aim_purl(&mut g);
    press(&mut g);
    assert_eq!(g.post.unwrap().order, Order::Stay);
    let at = g.post.unwrap().base();
    let under = at - IVec3::Y;
    g.pack.slots[2] = Stack::new(Boards, 4);
    g.select(2);
    aim(&mut g, point(at) - Vec3::Y * 0.015);
    assert_eq!(g.focus.unwrap().p, under);
    g.click(false, true);
    g.click(false, false);
    g.click(true, true);
    for _ in 0..250 {
        g.tick(STEP);
    }
    g.click(true, false);
    assert_eq!(g.world.get(at), Air);
    assert_eq!(g.world.get(under), Sward);
    assert_eq!(g.pack.count(Boards), 4);
    assert_eq!(g.post.unwrap().base(), at);
    Scratch::new("footing")?.reload(&mut g)?;
    Ok(())
}

#[test]
fn a_loaded_post_holds_subpixel_stride_at_both_meridians() -> Result<()> {
    for q in [-1_999_872, 1_999_872] {
        let dir = Scratch::new("meridian")?;
        let mut g = Game::new(SEED, false);
        g.world.cross(Realm::Sound, crate::terrain::key(q, q));
        let p = ivec3(q, 43, q);
        for x in -2..=8 {
            let at = p + IVec3::X * x;
            g.world.edit(at - IVec3::Y, Sward);
            g.world.edit(at, Air);
        }
        let crop = p + IVec3::X * 7;
        g.world.edit(crop, Bush);
        g.player.p = point(p) + Vec3::Y * 0.001;
        let mut s = Post::new(&g.world, &wild(point(p - IVec3::X))).unwrap();
        s.sling = Sling::Woven;
        g.post = Some(s);
        g.pack = Pack::blank();
        aim(&mut g, focus_box(crop, Bush).0);
        assert_eq!(g.offer(), Some(Offer::Send(crop)));
        press(&mut g);
        let origin = crate::meridian::origin(g.player.p);
        let mut before = g.post.unwrap().at(origin);
        let mut steps = 0;
        for n in 0..650 {
            g.post_step();
            let at = g.post.unwrap().at(origin);
            let d = before.distance(at);
            assert!(d < 0.064, "position jumped {d}");
            if d > 0.0001 {
                steps += 1;
            }
            if n == 65 || n == 377 {
                dir.reload(&mut g)?;
                assert_eq!(g.post.unwrap().at(origin), at);
            }
            before = at;
        }
        assert!(steps >= 275);
        assert_eq!(g.world.get(crop), Seedling);
        assert_eq!(g.post.unwrap().sling, Sling::Full);
        aim_purl(&mut g);
        press(&mut g);
        assert_eq!(g.pack.count(Berry), 3);
    }
    Ok(())
}

#[test]
fn no_cutting_a_corner_through_a_freshly_opened_lift() {
    let mut g = fitted();
    dispatch(&mut g);
    let at = g.post.unwrap().base();
    let door = at + IVec3::X;
    g.world.edit(door, IrisOpen);
    let gesture = crate::choir::Gesture {
        when: g.time,
        target: Vec3::ZERO,
        bin: Vec3::ZERO,
    };
    g.choir.motion.insert(door.to_array(), gesture);
    g.post.as_mut().unwrap().heading = std::f32::consts::PI * 1.5;
    for _ in 0..26 {
        g.time += STEP;
        g.post_step();
        assert_eq!(g.post.unwrap().at(Vec3::ZERO), point(at));
    }
    let s = g.post.unwrap();
    assert!(s.aligned(IVec3::X) && s.reserves(door));
    g.time += STEP;
    g.post_step();
    assert!(g.post.unwrap().at(Vec3::ZERO).x > point(at).x);
    tick(&mut g, 24);
    assert_eq!(g.post.unwrap().feet, door.to_array());
}

#[test]
fn a_rising_picker_and_purl_can_only_exchange_one_branch() -> Result<()> {
    for machine_first in [true, false] {
        let mut g = fitted();
        let base = CROP + IVec3::Z * 2;
        let tap = base + IVec3::NEG_X;
        let bin = base + IVec3::X;
        g.world.edit(base, Picker);
        g.world.edit(tap, Tap);
        g.world.edit(bin, Store);
        dispatch(&mut g);
        for _ in 0..540 {
            if matches!(g.post.unwrap().order, Order::Gather { reached: 105, .. }) {
                break;
            }
            g.post_step();
        }
        assert!(matches!(
            g.post.unwrap().order,
            Order::Gather { reached: 105, .. }
        ));
        g.configure(tap, Tap);
        if machine_first {
            g.choir_step(0.125);
            g.post_step();
        } else {
            g.post_step();
            g.choir_step(0.125);
        }
        let dir = Scratch::new("race")?;
        dir.reload(&mut g)?;
        tick(&mut g, 450);
        let stored = g
            .lockers
            .get(&g.site(bin))
            .into_iter()
            .flatten()
            .filter(|s| s.kind == Berry)
            .map(|s| s.n)
            .sum::<u16>();
        let sling = g.post.unwrap().sling;
        assert_eq!(g.world.get(CROP), Seedling);
        assert_eq!(g.pack.count(Berry), 2);
        // The machine keeps its normal one-berry replanting charge.
        assert_eq!(
            (stored, sling),
            if machine_first {
                (2, Sling::Woven)
            } else {
                (0, Sling::Full)
            }
        );
        assert_eq!(g.choir.picked, stored as u32);
    }
    Ok(())
}

#[test]
fn bad_post_orders_unreachable_coordinates_and_obstructed_footing_are_rejected() -> Result<()> {
    let mut g = fitted();
    dispatch(&mut g);
    tick(&mut g, 10);
    let dir = Scratch::new("invalid")?;
    save::write(&dir.0, &mut g)?;
    let path = save::file(&dir.0, false);
    let bytes = std::fs::read(&path)?;
    let saved: serde_json::Value = serde_json::from_slice(&bytes)?;
    let mut bad = Vec::new();
    for (field, val) in [
        ("feet", serde_json::json!([i32::MIN, 43, 1])),
        ("shore", serde_json::json!("Orchard")),
        ("sling", serde_json::json!("Full")),
        ("settling", serde_json::json!(3)),
        ("phase", serde_json::json!(-1)),
        ("edge", serde_json::json!({"to":[14,43,-5],"tick":1})),
        ("edge", serde_json::json!({"to":[0,43,0],"tick":250})),
        (
            "order",
            serde_json::json!({"Gather":{"bush":[7,43,0],"reached":1}}),
        ),
        (
            "order",
            serde_json::json!({"Stow":{"bush":[7,43,0],"tick":1}}),
        ),
        ("landing", serde_json::json!([0.3, 0., 1.2])),
    ] {
        let mut altered = saved.clone();
        altered["post"][field] = val;
        bad.push(altered);
    }
    let mut blocked = saved.clone();
    blocked["edits"][0]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!([saved["post"]["feet"], "Boards"]));
    bad.push(blocked);
    for v in bad {
        let changed = serde_json::to_vec(&v)?;
        std::fs::write(&path, &changed)?;
        let prior = g.post;
        assert!(save::start(&dir.0, &mut g, false).is_err());
        assert_eq!(g.post, prior);
        assert_eq!(std::fs::read(&path)?, changed);
    }
    Ok(())
}

const POST_PAD: IVec3 = ivec3(-1, 43, 0);
fn coast_tick(g: &mut Game, ticks: usize) {
    for _ in 0..ticks {
        g.tick(STEP);
    }
}

#[test]
fn coastal_waiting_sling_holds_dry_while_a_real_breach_floods_then_vacates() -> Result<()> {
    let dir = Scratch::new("waiting-inlet")?;
    let mut g = fitted();
    g.post.as_mut().unwrap().direct(Order::Stay);
    assert_eq!(g.post.unwrap().base(), POST_PAD);
    let inlet = POST_PAD - IVec3::X;
    let spring = inlet - IVec3::X;
    for x in -4..=0 {
        for z in [-1, 1] {
            g.world.edit(ivec3(x, 43, z), Boards);
        }
    }
    g.world.edit(spring - IVec3::X, Boards);
    g.world.edit(inlet, Boards);
    g.world.edit(spring, Tide);
    // Mine a true adjacent bank. Blocking the entire frontier, making the
    // cut a permanent source, or draining this whole inlet all fail here.
    aim(&mut g, inlet.as_vec3() + Vec3::splat(0.5));
    assert_eq!(g.focus.unwrap().p, inlet);
    g.click(true, true);
    for _ in 0..480 {
        g.tick(STEP);
        if g.world.get(inlet) != Boards {
            break;
        }
    }
    g.click(true, false);
    for _ in 0..6 {
        coast_tick(&mut g, 120);
        assert_eq!((g.world.get(inlet), g.world.depth(inlet)), (Tide, 1));
        assert_eq!(g.world.get(POST_PAD), Air);
        assert_eq!(g.post.unwrap().base(), POST_PAD);
        dir.reload(&mut g)?;
    }
    dispatch(&mut g);
    coast_tick(&mut g, 16);
    assert!(g.post.unwrap().edge.is_some());
    assert_eq!(g.world.get(POST_PAD), Air);
    dir.reload(&mut g)?;
    coast_tick(&mut g, 72);
    assert_ne!(g.post.unwrap().base(), POST_PAD);
    assert_eq!((g.world.get(POST_PAD), g.world.depth(POST_PAD)), (Tide, 2));
    assert_eq!(g.world.depth(spring), 0);
    dir.reload(&mut g)?;
    assert!(g.world.edit(inlet, Boards));
    coast_tick(&mut g, 120);
    assert_eq!(g.world.get(POST_PAD), Air);
    dir.reload(&mut g)
}

#[test]
fn coastal_delayed_sand_preserves_a_post_support_through_departure_and_reload() -> Result<()> {
    let dir = Scratch::new("sand-foot")?;
    let mut g = fitted();
    g.post.as_mut().unwrap().direct(Order::Stay);
    let pad = POST_PAD - IVec3::Y;
    let lower = pad - IVec3::Y;
    g.world.edit(lower - IVec3::Y, Boards);
    g.world.edit(lower, Boards);
    g.world.edit(pad, Sand);
    coast_tick(&mut g, 24);
    assert!(g.world.edit(lower, Air));
    coast_tick(&mut g, 120);
    assert_eq!(g.world.get(pad), Sand);
    assert_eq!(g.world.get(lower), Air);
    dir.reload(&mut g)?;
    dispatch(&mut g);
    coast_tick(&mut g, 20);
    assert!(g.post.unwrap().edge.is_some());
    assert_eq!(g.world.get(pad), Sand);
    dir.reload(&mut g)?;
    let mut falling = false;
    for _ in 0..72 {
        g.tick(STEP);
        if !falling && g.world.reserve_sand(lower) {
            assert_ne!(g.post.unwrap().base(), POST_PAD);
            assert_eq!(g.world.get(pad), Air);
            dir.reload(&mut g)?;
            falling = true;
        }
    }
    assert!(falling);
    assert_eq!((g.world.get(pad), g.world.get(lower)), (Air, Sand));
    assert!(!g.world.reserve_sand(lower));
    dir.reload(&mut g)
}

#[test]
fn coastal_crossing_reserves_both_pads_and_the_lower_step_headroom() -> Result<()> {
    for rise in [-1, 1] {
        let dir = Scratch::new("lip")?;
        let mut g = fitted();
        g.player.p = point(OWNER + IVec3::X) + Vec3::Y * 0.001;
        let lower_step = POST_PAD + IVec3::X - IVec3::Y;
        let flat = POST_PAD + IVec3::X;
        if rise < 0 {
            g.world.edit(lower_step - IVec3::Y, Boards);
            g.world.edit(lower_step, Air);
        } else {
            g.world.edit(flat, Boards);
        }
        let dest = flat + IVec3::Y * rise;
        let lip = if rise < 0 { flat } else { POST_PAD + IVec3::Y };
        dispatch(&mut g);
        coast_tick(&mut g, 1);
        assert_eq!(g.post.unwrap().edge.unwrap().to, dest.to_array());
        for p in [POST_PAD, dest, lip] {
            g.world.edit(p + IVec3::Z, Tide);
        }
        for _ in 0..3 {
            coast_tick(&mut g, 13);
            let s = g.post.unwrap();
            assert!(s.edge.is_some());
            for p in [POST_PAD, dest, lip] {
                assert_eq!(g.world.get(p), Air, "rise={rise} at {p:?}");
            }
            dir.reload(&mut g)?;
        }
        coast_tick(&mut g, 24);
        assert_eq!(g.post.unwrap().base(), dest);
        assert_eq!(g.world.get(POST_PAD), Tide);
        dir.reload(&mut g)?;
    }
    Ok(())
}

#[test]
fn coastal_landing_defers_a_swept_corner_but_rechecks_its_donor() -> Result<()> {
    for close in [true, false] {
        let dir = Scratch::new("landing")?;
        let mut g = track();
        let pos = point(NEST) + vec3(0.19, 0., 0.17);
        g.fauna = vec![wild(pos)];
        aim(&mut g, pos + Vec3::Y * 0.3);
        press(&mut g);
        g.post.as_mut().unwrap().direct(Order::Stay);
        let corner = NEST + IVec3::X + IVec3::Z;
        assert!(g.post_reserves(corner));
        let source = corner + IVec3::Z;
        // A single, walled spring can only drain into the swept cell.
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Z] {
            g.world.edit(source + d, Boards);
        }
        g.world.edit(source, Tide);
        coast_tick(&mut g, 18);
        assert!(g.post_reserves(corner));
        assert_eq!(g.world.get(corner), Air);
        dir.reload(&mut g)?;
        if close {
            assert!(g.world.edit(source, Boards));
        }
        coast_tick(&mut g, 30);
        assert!(!g.post_reserves(corner));
        assert_eq!(g.world.get(corner), if close { Air } else { Tide });
        dir.reload(&mut g)?;
    }
    Ok(())
}

#[test]
fn coastal_live_fall_is_neither_a_corridor_nor_a_step_until_committed() -> Result<()> {
    let dir = Scratch::new("sand-cross")?;
    let mut g = fitted();
    g.post.as_mut().unwrap().direct(Order::Stay);
    let at = NEST;
    let above = at + IVec3::Y;
    assert!(g.world.edit(above, Sand));
    coast_tick(&mut g, 12);
    assert!(g.world.reserve_sand(at));
    assert_eq!(g.world.get(at), Air);
    dir.reload(&mut g)?;
    let path = |q| traversable_cell(&g.world, q);
    assert!(!corridor(&mut { path }, POST_PAD, at));
    assert!(!corridor(&mut { path }, POST_PAD, above));
    assert!(Post::new(&g.world, &wild(point(at))).is_none());
    coast_tick(&mut g, 12);
    assert!(!g.world.reserve_sand(at));
    assert_eq!(g.world.get(at), Sand);
    assert!(corridor(
        &mut |q| traversable_cell(&g.world, q),
        POST_PAD,
        above
    ));
    dir.reload(&mut g)
}
