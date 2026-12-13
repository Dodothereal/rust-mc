//! Isolated adversarial cases. The owner film separately starts at the title
//! and obtains every item by ordinary inputs on a real chartered shoreline.
use super::*;
use crate::{
    leaf::{Offer, Order},
    save,
    sim::{Drop as Parcel, STEP, Wildlife},
    terrain::{SEED, key_at},
    world::World,
};
use glam::{ivec3, vec3};
use std::path::PathBuf;
const MOUTH: IVec3 = ivec3(15, 43, 0);
const EAST: IVec3 = IVec3::X;
const UP: IVec3 = IVec3::Y;
const MID: Vec3 = vec3(0.5, 0., 0.5);
fn tap(g: &mut Game, c: KeyCode) {
    g.press(c, true);
    g.press(c, false);
}
fn stroke(g: &mut Game) {
    g.click(false, true);
    g.click(false, false);
}
fn recover(g: &mut Game) {
    g.press(ShiftLeft, true);
    stroke(g);
    g.press(ShiftLeft, false);
}
fn point(g: &mut Game, p: Vec3) {
    g.player.face(p);
    g.aim();
}
fn set_source(g: &mut Game, p: IVec3) {
    point(g, p.as_vec3() + MID - Vec3::Y * 0.004);
}
fn aim_piece(g: &mut Game, p: IVec3) {
    point(g, p.as_vec3() + Vec3::splat(0.5));
}
fn rig(start: IVec3, axis: IVec3) -> Game {
    let mut g = Game::new(SEED, false);
    g.fauna.clear();
    g.pack.slots[0] = Stack::new(Reel, 1);
    g.pack.slots[1] = Stack::new(Boards, 1);
    g.pack.slots[25] = Stack::new(Boards, 5);
    if start.x.abs() > 64 || start.z.abs() > 64 {
        g.world = World::new(SEED, Realm::Sound, key_at(start), 3, Default::default());
        g.player.carry = vec3(0.017, 0.0, -0.019);
    }
    let heading = DIRECTIONS.iter().position(|d| *d == axis).unwrap();
    let forward = if axis == UP { EAST } else { axis };
    g.player.p = (start - forward).as_vec3() + MID + Vec3::Y * 0.001;
    for i in -3..=9 {
        let b = start + forward * i;
        for dy in 0..=7 {
            g.world.edit(b + UP * dy, Air);
        }
        g.world
            .edit(b - UP, if (1..=5).contains(&i) { Tide } else { Sward });
    }
    for _ in 0..heading.min(3) {
        tap(&mut g, KeyF);
    }
    if axis == UP {
        g.press(ShiftLeft, true);
        tap(&mut g, KeyF);
        g.press(ShiftLeft, false);
    }
    for _ in 0..3 {
        tap(&mut g, BracketRight);
    }
    set_source(&mut g, start);
    assert_eq!(g.focus.unwrap().p, start - UP);
    assert_eq!(g.focus.unwrap().normal, UP);
    assert_eq!(g.spindle.heading, heading as u8);
    g
}
fn kit(g: &Game) -> u16 {
    g.pack.count(Boards)
}
fn built(g: &Game, p: IVec3, axis: IVec3, len: i32, expected: Kind) {
    for i in 0..len {
        assert_eq!(g.world.get(p + i * axis), expected, "cell {i}");
    }
}
fn clear(g: &Game) {
    assert_eq!(kit(g), 6);
    assert!(g.joinery.is_empty() && !g.spindle.held());
    built(g, MOUTH, EAST, 6, Air);
}
fn spans(g: &Game) {
    assert_eq!(kit(g), 0);
    assert_eq!(g.joinery.len(), 1);
    built(g, MOUTH, EAST, 6, Boards);
}
fn across() -> Game {
    let mut g = rig(MOUTH, EAST);
    assert_eq!(g.line_view().unwrap().warning, None);
    stroke(&mut g);
    spans(&g);
    aim_piece(&mut g, MOUTH);
    g
}
fn skipper(at: Vec3) -> Wildlife {
    Wildlife {
        pos: at,
        carry: Vec3::ZERO,
        goal: at,
        heading: 1.75,
        phase: 0.21,
        timid: 0.,
        mood: 0.,
        style: 0,
        resting: false,
    }
}
#[test]
fn all_75_axis_length_and_material_combinations_are_paid_and_reversible() {
    for axis in DIRECTIONS {
        let mut g = rig(MOUTH, axis);
        for (m, kind) in MATERIALS.into_iter().enumerate() {
            if m != 0 {
                tap(&mut g, KeyX);
            }
            assert_eq!(g.spindle.stock(), kind);
            g.pack.slots[1] = Stack::new(kind, 1);
            g.pack.slots[25] = Stack::new(kind, 5);
            for n in (2..=6).rev() {
                if n == 6 {
                    for _ in 0..5 {
                        g.wheel(-1);
                    }
                } else {
                    g.wheel(1);
                }
                assert_eq!(g.spindle.len, n);
                assert_eq!(g.pack.selected, 0);
                set_source(&mut g, MOUTH);
                let v = g.line_view().unwrap();
                assert_eq!(v.warning, None, "{v:?}");
                assert_eq!(v.span.compass(), g.spindle.compass());
                assert_eq!(v.span.cells().count(), n as usize);
                let stamp = g.world.stamp;
                for _ in 0..3 {
                    g.press(Enter, true);
                }
                assert!(g.spindle.held());
                assert_eq!(g.pack.count(kind), 6);
                assert_eq!(g.world.stamp, stamp);
                for _ in 0..3 {
                    g.press(Enter, false);
                }
                assert_eq!(g.world.stamp, stamp + n as u64);
                assert_eq!(g.pack.count(kind), 6 - u16::from(n));
                built(&g, MOUTH, axis, n.into(), kind);
                aim_piece(&mut g, MOUTH);
                for _ in 0..3 {
                    tap(&mut g, Backspace);
                }
                assert_eq!(g.world.stamp, stamp + 2 * n as u64);
                assert_eq!(g.pack.count(kind), 6);
                assert!(g.joinery.is_empty());
                built(&g, MOUTH, axis, n.into(), Air);
            }
        }
    }
}
#[test]
fn identical_span_controls_work_on_both_far_meridians_and_negative_seams() {
    for n in [-1_999_872, -16, 15, 1_999_872] {
        let p = ivec3(n, 43, n);
        let mut g = rig(p, EAST);
        stroke(&mut g);
        built(&g, p, EAST, 6, Boards);
        assert_eq!(kit(&g), 0);
        aim_piece(&mut g, p);
        recover(&mut g);
        built(&g, p, EAST, 6, Air);
        assert_eq!(kit(&g), 6);
    }
}
#[test]
fn invalid_tail_duplicate_and_unknown_chunk_leave_the_entire_prefix_and_stamp_alone() {
    let mut g = rig(MOUTH, EAST);
    for bad in [
        MOUTH,
        MOUTH + UP * 120,
        MOUTH + EAST * 3000,
        MOUTH - UP,
        MOUTH + EAST * 2,
    ] {
        let stamp = g.world.stamp;
        assert!(
            !g.world
                .lay_line(&[MOUTH, MOUTH + EAST, MOUTH + EAST * 2, bad], Air, Boards)
        );
        assert_eq!(g.world.stamp, stamp);
        clear(&g);
    }
    for p in [ivec3(1_999_998, 43, 0), ivec3(-1_999_998, 43, 0)] {
        let axis = if p.x > 0 { EAST } else { -EAST };
        let mut g = rig(p, axis);
        let stamp = g.world.stamp;
        stroke(&mut g);
        assert_eq!(g.world.stamp, stamp);
        assert_eq!(kit(&g), 6);
        assert!(g.joinery.is_empty());
    }
}
#[test]
fn the_scope_reveals_the_real_held_line_for_keyboard_and_mouse() {
    for mouse in [false, true] {
        let mut g = rig(MOUTH, EAST);
        g.press(KeyC, true);
        assert!(!g.show_target());
        let shown = g.line_view();
        for down in [true, false] {
            if mouse {
                g.click(false, down);
            } else {
                g.press(Enter, down);
            }
            assert_eq!(g.show_target(), down);
            if down {
                assert_eq!(g.line_view(), shown);
                assert!(g.spindle.held() && g.joinery.is_empty());
                assert_eq!(kit(&g), 6);
                built(&g, MOUTH, EAST, 6, Air);
            } else {
                spans(&g);
                let receipt = g.joined().unwrap();
                assert!(!receipt.recover);
                assert_eq!(receipt.span, g.joinery[0]);
                tap(&mut g, KeyX);
                assert!(g.joined().is_none());
            }
        }
        g.press(KeyC, false);
        assert!(g.show_target());
    }
}
#[test]
fn full_cost_is_debited_once_or_not_at_all_and_press_identity_cannot_leak() {
    let mut g = rig(MOUTH, EAST);
    g.pack.slots[1] = Stack::default();
    let stamp = g.world.stamp;
    assert_eq!(
        g.line_view().unwrap().warning,
        Some("Not enough in your kit")
    );
    stroke(&mut g);
    assert_eq!(g.world.stamp, stamp);
    assert_eq!(kit(&g), 5);
    g.pack.slots[1] = Stack::new(Boards, 1);
    g.click(false, true);
    assert!(g.spindle.held());
    g.pack.slots[1] = Stack::default();
    g.click(false, false);
    assert_eq!(g.world.stamp, stamp);
    g.pack.slots[1] = Stack::new(Boards, 1);
    clear(&g);
    g.click(false, true);
    g.press(Enter, true);
    g.press(Enter, false);
    assert_eq!(g.world.stamp, stamp);
    g.click(false, false);
    spans(&g);
    g.click(false, false);
    for _ in 0..120 {
        g.tick(STEP);
    }
    spans(&g);
}
#[test]
fn modal_focus_key_and_portal_changes_disarm_the_line_before_release() {
    for i in 0..10 {
        let mut g = rig(MOUTH, EAST);
        g.click(false, true);
        assert!(g.spindle.held());
        match i {
            0 => {
                tap(&mut g, KeyE);
                tap(&mut g, KeyE);
            }
            1 => {
                g.pause();
                g.open(Pane::Play);
            }
            2 => {
                tap(&mut g, Digit2);
                tap(&mut g, Digit1);
            }
            3 => {
                tap(&mut g, KeyF);
                g.press(ControlLeft, true);
                tap(&mut g, KeyF);
                g.press(ControlLeft, false);
            }
            4 => {
                g.wheel(1);
                g.wheel(-1);
            }
            5 => {
                g.player.pitch = 1.2;
                g.tick(STEP);
                set_source(&mut g, MOUTH);
            }
            6 => {
                tap(&mut g, KeyQ);
            }
            7 => {
                g.portal = Some(Realm::Hollow);
            }
            8 => {
                g.click(true, true);
                g.click(true, false);
            }
            9 => {
                g.log.aboard = true;
                g.tick(STEP);
                g.log.aboard = false;
            }
            _ => unreachable!(),
        }
        g.click(false, false);
        assert!(kit(&g) == 6, "subcase {i} missing stock");
        clear(&g);
    }
}
#[test]
fn every_last_cell_and_hidden_middle_invalidates_held_work_without_spending() {
    for k in [
        Tide, Flax, Cedar, Chute, Loom, IrisOpen, Iris, Seedling, Store, Hearth,
    ] {
        let mut g = rig(MOUTH, EAST);
        let end = MOUTH + EAST * 5;
        g.click(false, true);
        assert!(g.spindle.held());
        assert!(g.world.edit(end, k));
        let stamp = g.world.stamp;
        let v = g.line_view().unwrap();
        assert_eq!(v.blocked & 32, 32);
        g.click(false, false);
        assert_eq!(g.world.stamp, stamp);
        assert_eq!(g.world.get(end), k);
        built(&g, MOUTH, EAST, 5, Air);
        assert_eq!(kit(&g), 6);
        assert!(g.joinery.is_empty());
    }
    let mut g = rig(MOUTH, EAST);
    // A lintel is not a proposed cell. It masks only the far end of the run.
    assert!(g.world.edit(MOUTH + EAST + UP, Basalt));
    assert_eq!(
        g.line_view().unwrap().warning,
        Some("Keep every joint in sight")
    );
    stroke(&mut g);
    clear(&g);
    g.world.edit(MOUTH + EAST + UP, Air);
    point(&mut g, MOUTH.as_vec3() + MID - UP.as_vec3() * 0.02);
    tap(&mut g, KeyF);
    tap(&mut g, KeyF);
    assert_eq!(
        g.line_view().unwrap().warning,
        Some("Step clear of the line")
    );
    stroke(&mut g);
    clear(&g);
}
#[test]
fn unloaded_heavy_or_living_timber_cannot_be_wound_in() {
    let mut g = across();
    let p = MOUTH + EAST * 4;
    for k in [Bush, Lamp, Chute, Store, Hearth, Boards] {
        assert!(g.world.edit(p + UP, k));
        recover(&mut g);
        spans(&g);
        assert!(g.world.edit(p + UP, Air));
    }
    g.fauna = vec![skipper((p + UP).as_vec3() + MID)];
    recover(&mut g);
    spans(&g);
    g.fauna.clear();
    g.drops.push(Parcel {
        pos: (p + UP).as_vec3() + MID + Vec3::Y * 0.13,
        carry: Vec3::ZERO,
        vel: Vec3::ZERO,
        age: 1.,
        stack: Stack::new(Berry, 3),
    });
    recover(&mut g);
    spans(&g);
    g.drops.clear();
    g.player.p = (p + UP).as_vec3() + MID;
    aim_piece(&mut g, p - EAST);
    recover(&mut g);
    spans(&g);
    g.player.p = (MOUTH - EAST).as_vec3() + MID;
    aim_piece(&mut g, MOUTH);
    for s in &mut g.pack.slots[1..] {
        *s = Stack::new(Ivory, 64);
    }
    g.pack.slots[3] = Stack::new(Boards, 59);
    let before = g.pack.slots.clone();
    recover(&mut g);
    assert_eq!(g.pack.slots, before);
    assert_eq!(g.joinery.len(), 1);
    g.pack.slots[3] = Stack::new(Boards, 58);
    recover(&mut g);
    assert_eq!(g.pack.count(Boards), 64);
    assert!(g.joinery.is_empty());
}
#[test]
fn a_mined_joint_cannot_be_claimed_again_even_if_a_matching_block_is_replaced() {
    let mut g = across();
    g.click(true, true);
    for _ in 0..86 {
        g.tick(STEP);
        if g.world.get(MOUTH) == Air {
            break;
        }
    }
    g.click(true, false);
    assert!(g.joinery.is_empty());
    assert_eq!(g.world.get(MOUTH), Air);
    assert_eq!(
        g.drops
            .iter()
            .filter(|d| d.stack.kind == Boards)
            .map(|d| d.stack.n)
            .sum::<u16>()
            + kit(&g),
        1
    );
    assert!(g.world.edit(MOUTH, Boards));
    aim_piece(&mut g, MOUTH);
    for _ in 0..8 {
        recover(&mut g);
    }
    assert_eq!(g.world.get(MOUTH), Boards);
    assert_eq!(
        g.drops
            .iter()
            .filter(|d| d.stack.kind == Boards)
            .map(|d| d.stack.n)
            .sum::<u16>()
            + kit(&g),
        1
    );
}
#[test]
fn workshop_lines_do_not_export_free_stock() {
    let mut g = rig(MOUTH, EAST);
    g.creative = true;
    g.pack.slots[1] = Stack::default();
    g.pack.slots[25] = Stack::default();
    for _ in 0..50 {
        set_source(&mut g, MOUTH);
        stroke(&mut g);
        spans(&g);
        aim_piece(&mut g, MOUTH);
        tap(&mut g, Backspace);
        assert_eq!(kit(&g), 0);
        assert!(g.joinery.is_empty());
    }
}
struct Desk(PathBuf);
impl Desk {
    fn new() -> anyhow::Result<Self> {
        let p = PathBuf::from("target").join(format!(
            "reel-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&p)?;
        Ok(Self(p))
    }
    fn cycle(&self, g: &mut Game) -> anyhow::Result<()> {
        let claim = g.joinery.clone();
        let stock = g.pack.slots.clone();
        let post = g.post;
        save::write(&self.0, g)?;
        let mut decoded = Game::new(SEED, false);
        save::start(&self.0, &mut decoded, false)?;
        assert_eq!(decoded.pane, Pane::Play);
        assert_eq!(decoded.joinery, claim);
        assert_eq!(decoded.pack.slots, stock);
        assert_eq!(decoded.post, post);
        assert!(!decoded.spindle.held());
        *g = decoded;
        Ok(())
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn save_after_press_then_after_a_paid_span_and_after_retraction() -> anyhow::Result<()> {
    let root = Desk::new()?;
    let mut g = rig(MOUTH, EAST);
    g.click(false, true);
    assert!(g.spindle.held());
    root.cycle(&mut g)?;
    g.click(false, false);
    clear(&g);
    tap(&mut g, KeyF);
    for _ in 0..3 {
        tap(&mut g, BracketRight);
    }
    set_source(&mut g, MOUTH);
    stroke(&mut g);
    spans(&g);
    root.cycle(&mut g)?;
    spans(&g);
    aim_piece(&mut g, MOUTH);
    recover(&mut g);
    clear(&g);
    root.cycle(&mut g)?;
    clear(&g);
    aim_piece(&mut g, MOUTH);
    recover(&mut g);
    clear(&g);
    Ok(())
}
#[test]
fn forged_ledger_rejected_without_overwrite_or_partial_restore() -> anyhow::Result<()> {
    use serde_json::{Value, json};
    let root = Desk::new()?;
    let mut g = across();
    save::write(&root.0, &mut g)?;
    let slot = save::file(&root.0, false);
    let data: Value = serde_json::from_slice(&std::fs::read(&slot)?)?;
    for i in 0..12 {
        let mut bad = data.clone();
        let s = &data["joinery"][0];
        match i {
            0 => bad["joinery"] = json!([s, s]),
            1 => bad["joinery"][0]["len"] = json!(7),
            2 => bad["joinery"][0]["len"] = json!(1),
            3 => bad["joinery"][0]["start"] = json!([i32::MAX, 43, 0]),
            4 => bad["joinery"][0]["heading"] = json!(5),
            5 => bad["joinery"][0]["shore"] = json!("Hollow"),
            6 => bad["joinery"][0]["material"] = json!("Reel"),
            7 => bad["joinery"][0]["material"] = json!("Ivory"),
            8 => bad["joinery"][0]["unexpected"] = json!(2),
            9 => bad["edits"][0]
                .as_array_mut()
                .unwrap()
                .push(json!([[15, 43, 0], "Boards"])),
            10 => bad["edits"][0]
                .as_array_mut()
                .unwrap()
                .push(json!([[15, 43, 0], "Air"])),
            _ => bad["joinery"] = json!(vec![s; 257]),
        }
        let bytes = serde_json::to_vec(&bad)?;
        std::fs::write(&slot, &bytes)?;
        let mut pristine = Game::new(42, false);
        assert!(
            save::start(&root.0, &mut pristine, false).is_err(),
            "corruption {i}"
        );
        assert_eq!(pristine.world.seed, 42);
        assert!(pristine.joinery.is_empty());
        assert_eq!(std::fs::read(&slot)?, bytes);
    }
    Ok(())
}
#[test]
fn purl_crosses_real_paid_span_foot_by_foot_and_save_does_not_unpin_a_moving_paw()
-> anyhow::Result<()> {
    let mut g = rig(MOUTH, EAST);
    let nest = (MOUTH - 2 * EAST).as_vec3() + MID;
    g.fauna = vec![skipper(nest)];
    g.pack.slots[2] = Stack::new(Berry, 1);
    tap(&mut g, Digit3);
    point(&mut g, nest + Vec3::Y * 0.31);
    assert_eq!(g.offer(), Some(Offer::Meet(0)));
    tap(&mut g, KeyP);
    tap(&mut g, Digit1);
    for _ in 0..60 {
        g.tick(STEP);
    }
    set_source(&mut g, MOUTH);
    stroke(&mut g);
    spans(&g);
    let root = Desk::new()?;
    let mut seen = 0_u8;
    let mut saved = false;
    let mut old = g.post.unwrap().at(Vec3::ZERO);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = 0.;
    g.press(KeyW, true);
    g.press(Space, true);
    for frame in 0..540 {
        if frame == 18 {
            g.press(Space, false);
        }
        if g.player.p.x >= 22.55 {
            g.press(KeyW, false);
        }
        g.tick(STEP);
        let s = g.post.unwrap();
        let a = s.at(Vec3::ZERO);
        assert!((a - old).length() < 0.083, "frame={frame} {old:?} -> {a:?}");
        old = a;
        if s.feet[1] == 44 && (15..=20).contains(&s.feet[0]) {
            seen |= 1 << (s.feet[0] - 15);
            let support = IVec3::from_array(s.feet) - UP;
            assert_eq!(g.world.get(support), Boards);
            assert!(g.post_reserves(support));
            if !saved && s.feet[0] >= 18 && s.moving() && g.player.p.x > 21.5 {
                g.press(KeyW, false);
                g.press(Space, false);
                root.cycle(&mut g)?;
                let here = g.post.unwrap().at(Vec3::ZERO);
                assert_eq!(here, a);
                aim_piece(&mut g, support);
                assert_eq!(
                    g.preview(true).unwrap().warning,
                    Some("Wait for Purl to pass")
                );
                recover(&mut g);
                spans(&g);
                // The save landed while the owner was within Purl’s
                // one-step stopping radius. Walk on to the far bank.
                g.player.yaw = std::f32::consts::FRAC_PI_2;
                g.player.pitch = 0.;
                g.press(KeyW, true);
                saved = true;
            }
        }
    }
    assert_eq!(seen, 63);
    assert!(saved, "crossing {:?} player {:?}", g.post, g.player.p);
    assert_eq!(g.post.unwrap().order, Order::Heel);
    assert!(
        g.post.unwrap().feet[0] >= 21,
        "player {:?} post {:?}",
        g.player.p,
        g.post
    );
    Ok(())
}
