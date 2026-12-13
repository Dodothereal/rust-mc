//! An isolated high quarry and calibrated flume, not a survival grant.
//! The seam runs through the first gate, so closing it tests both the
//! original water and the independently re-meshed downstream chunk.
use super::*;
use crate::{
    mesh::{Geometry, Neighbourhood},
    save,
    sim::{Pane, STEP},
    terrain::{Realm, SEED},
};
use glam::vec3;
use std::path::{Path as Folder, PathBuf};
use winit::keyboard::KeyCode::*;

fn fresh(name: &str) -> PathBuf {
    let v = PathBuf::from("target").join(format!(
        "swash-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&v).unwrap();
    v
}
fn reopen(g: &mut Game, dir: &Folder) {
    let before = g.world.swash.clone();
    save::write(dir, g).unwrap();
    let mut next = Game::new(SEED, false);
    save::start(dir, &mut next, false).unwrap();
    assert_eq!(next.pane, Pane::Play);
    assert_eq!(next.world.swash, before);
    *g = next;
}
fn drive(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.tick(STEP);
    }
}
fn beat(g: &mut Game, n: usize) {
    drive(g, n * BEAT as usize);
}
use super::trial::{account, flume, quarry};
fn mine(g: &mut Game, p: IVec3) {
    g.player.face(p.as_vec3() + Vec3::splat(0.5));
    g.aim();
    assert_eq!(g.focus.unwrap().p, p);
    let old = g.world.get(p);
    g.click(true, true);
    for _ in 0..480 {
        g.tick(STEP);
        if g.world.get(p) != old {
            break;
        }
    }
    g.click(true, false);
    assert_ne!(g.world.get(p), old);
}
fn mobile(g: &Game) -> Vec<(IVec3, f32)> {
    g.world.moving_sand().collect()
}

#[test]
fn three_stacked_blocks_have_one_owner_each_in_dry_air_water_and_reloads() {
    for wet in [false, true] {
        let (mut g, beam) = quarry(1, wet);
        let path = fresh("dune");
        beat(&mut g, 4);
        assert!(mobile(&g).is_empty());
        assert_eq!(account(&g, beam), 3);
        mine(&mut g, beam);
        assert_eq!(account(&g, beam), 3);
        let mut saw_mid = false;
        for i in 0..125 {
            drive(&mut g, 1);
            let bodies = mobile(&g);
            if bodies.len() == 3 && !saw_mid && (0.25..0.75).contains(&bodies[0].1) {
                saw_mid = true;
                let mut geom = Geometry::default();
                crate::puppet::world(&mut geom, &g);
                let before = mobile(&g);
                for (p, _) in &bodies {
                    assert!(!g.world.edit(*p, Amber));
                }
                reopen(&mut g, &path);
                assert_eq!(mobile(&g), before);
            }
            assert_eq!(account(&g, beam), 3, "step {i}");
        }
        assert!(saw_mid);
        reopen(&mut g, &path);
        beat(&mut g, 6);
        for n in -3..=3 {
            assert_eq!(
                g.world.get(beam + UP * n),
                if n < 0 { Sand } else { Air },
                "{wet} {n}"
            );
        }
        assert_eq!(account(&g, beam), 3);
        assert!(mobile(&g).is_empty());
        std::fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn settling_never_overwrites_a_later_obstruction_and_resumes_after_removal() {
    let (mut g, p) = quarry(0, false);
    mine(&mut g, p);
    beat(&mut g, 1);
    assert_eq!(mobile(&g).len(), 3);
    assert!(g.world.edit(p - 2 * UP, Amber));
    beat(&mut g, 10);
    assert!(mobile(&g).is_empty());
    assert_eq!(g.world.get(p - 2 * UP), Amber);
    for n in -1..=1 {
        assert_eq!(g.world.get(p + n * UP), Sand);
    }
    assert_eq!(account(&g, p), 3);
    assert!(g.world.edit(p - 2 * UP, Air));
    beat(&mut g, 7);
    for n in -3..=-1 {
        assert_eq!(g.world.get(p + n * UP), Sand);
    }
    assert_eq!(account(&g, p), 3);
}

#[test]
fn body_refuses_burial_then_unmasks_the_landing() {
    let (mut g, p) = quarry(1, false);
    assert!(g.world.edit(p, Air));
    g.player.p = (p - 3 * UP).as_vec3() + vec3(0.5, 0.001, 0.5);
    beat(&mut g, 14);
    for d in [-3, -2] {
        assert_eq!(g.world.get(p + d * UP), Air);
    }
    assert_eq!(g.player.health, 20.);
    assert_eq!(account(&g, p), 3);
    g.press(KeyD, true);
    drive(&mut g, 75);
    g.press(KeyD, false);
    beat(&mut g, 12);
    for n in -3..=-1 {
        assert_eq!(g.world.get(p + n * UP), Sand);
    }
    assert_eq!(account(&g, p), 3);
}

fn plug(g: &mut Game, q: IVec3) {
    g.select(2);
    g.player.face(q.as_vec3() + vec3(0.5, 0.004, 0.5));
    g.aim();
    let h = g.focus.unwrap();
    assert_eq!(h.p + h.normal, q);
    let n = g.pack.count(Amber);
    g.click(false, true);
    g.click(false, false);
    assert_eq!(g.world.get(q), Amber);
    assert_eq!(g.pack.count(Amber), n - 1);
}
#[test]
fn mined_gate_is_flow_not_a_source_and_paid_plug_drains_both_sides_of_seams() {
    for x in [2, 15, -1, -17] {
        let dir = fresh("reach");
        let (mut g, p) = flume(x, false);
        mine(&mut g, p + IVec3::X);
        let mut front = 0;
        for _ in 0..9 {
            beat(&mut g, 1);
            let n = g.world.bank().flow.len();
            assert!(n == front + 1 || n == 7 && n == front, "{x} {n} {front}");
            front = n;
            if n == 3 {
                reopen(&mut g, &dir);
            }
        }
        assert_eq!(front, 7);
        reopen(&mut g, &dir);
        assert_eq!(g.world.depth(p), 0);
        for d in 1..=7 {
            let at = p + d * IVec3::X;
            assert_eq!(g.world.get(at), Tide);
            assert_eq!(g.world.depth(at), d as u8);
            let ch = &g.world.chunks[&key_at(at)];
            assert_eq!(
                ch.runoff.get(&Chunk::index(at.x, at.y, at.z)),
                Some(&(d as u8))
            );
        }
        assert_eq!(g.world.get(p + 8 * IVec3::X), Air);
        let edge = (p + 7 * IVec3::X).as_vec3();
        assert!(g.world.wet_sample(edge, Vec3::ZERO, vec3(0.5, 0.1, 0.5)));
        assert!(!g.world.wet_sample(edge, Vec3::ZERO, vec3(0.5, 0.6, 0.5)));
        plug(&mut g, p + IVec3::X);
        beat(&mut g, 2);
        reopen(&mut g, &dir);
        beat(&mut g, 24);
        assert_eq!(g.world.get(p), Tide);
        assert!(g.world.bank().flow.is_empty());
        assert!(g.world.bank().quiet());
        for d in 2..=8 {
            assert_eq!(g.world.get(p + d * IVec3::X), Air);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn cascading_column_hits_the_lower_bed_before_it_runs_laterally() {
    let (mut g, p) = flume(15, true);
    mine(&mut g, p + IVec3::X);
    beat(&mut g, 5);
    let brink = p + 3 * IVec3::X;
    assert_eq!(g.world.depth(brink - UP), DROP);
    assert_eq!(g.world.get(brink + IVec3::X), Air);
    beat(&mut g, 18);
    assert_eq!(g.world.depth(brink - 4 * UP), DROP);
    assert_eq!(g.world.depth(brink - 4 * UP + IVec3::X), 1);
    assert_eq!(g.world.depth(brink - 4 * UP + 7 * IVec3::X), 7);
    assert_eq!(g.world.get(brink - 4 * UP + 8 * IVec3::X), Air);
    plug(&mut g, p + IVec3::X);
    beat(&mut g, 42);
    assert!(g.world.bank().flow.is_empty());
}

#[test]
fn actual_surface_matches_across_the_seam_and_invalidates_old_meshes() {
    let (mut g, p) = flume(15, false);
    let a = key_at(p);
    let b = key_at(p + IVec3::X);
    let pre = Neighbourhood::capture(&g.world, a);
    mine(&mut g, p + IVec3::X);
    beat(&mut g, 14);
    assert!(!pre.current(&g.world));
    let cut = |ck| {
        let origin = crate::meridian::tile_origin(ck);
        let land = Neighbourhood::capture(&g.world, ck).draw();
        let mut ys = Vec::new();
        for v in land.water.vertices {
            let pos = Vec3::from_array(v.coordinates()) + origin.as_vec3();
            if pos.x == 16. && (pos.z == 7. || pos.z == 8.) && pos.y > 39.0 {
                assert_eq!(
                    v.water_drift(),
                    [255, 128, 0],
                    "Source seam current is not due east"
                );
                ys.push(pos.y);
            }
        }
        ys
    };
    let (left, right) = (cut(a), cut(b));
    assert!(left.len() >= 2 && right.len() >= 2);
    for &y in left.iter().chain(&right) {
        assert!((y - 39.825).abs() < 0.00001, "{y}");
    }
    let prior = Neighbourhood::capture(&g.world, b);
    let q = p + 4 * IVec3::X;
    assert!(g.world.replace(q, Tide, 6));
    assert!(!prior.current(&g.world));
    assert!(!g.world.replace(q, Tide, 6));
    g.world.cross(Realm::Hollow, glam::IVec2::ZERO);
    assert!(g.world.bank().empty());
    g.world.cross(Realm::Sound, glam::IVec2::ZERO);
    assert_eq!(g.world.depth(q), 6);
    assert_eq!(g.world.chunks[&b].runoff[&Chunk::index(q.x, q.y, q.z)], 6);
}

#[test]
fn signed_rills_travel_both_directions_across_each_axis_and_retire_on_drain() {
    for step in [IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z] {
        let mut g = Game::new(SEED, false);
        g.intro = 0.;
        let first = IVec3::new(-16, 49, 0) - step.max(IVec3::ZERO);
        // Put two isolated columns astride a negative or zero seam. This
        // deliberately tests the packed geometry without waiting for a tick.
        let second = first + step;
        assert!(g.world.edit(first, Tide));
        assert!(g.world.replace(second, Tide, 1));
        assert_ne!(key_at(first), key_at(second));
        let edge = first.max(second);
        let unpack = |g: &Game, q: IVec3| {
            let ck = key_at(q);
            let origin = crate::meridian::tile_origin(ck);
            let land = Neighbourhood::capture(&g.world, ck).draw();
            let mut found = Vec::new();
            for v in land.water.vertices {
                let p = Vec3::from_array(v.coordinates()) + origin.as_vec3();
                if p.x == edge.x as f32 && p.z == edge.z as f32 && p.y > 49. {
                    found.push(v.water_drift());
                }
            }
            assert!(!found.is_empty(), "No water vertex at {edge:?} on {ck:?}");
            found
        };
        let expected = [(128 + 127 * step.x) as u8, (128 + 127 * step.z) as u8, 0];
        for q in [first, second] {
            assert!(unpack(&g, q).iter().all(|v| *v == expected));
        }
        assert!(g.world.edit(second, Air));
        assert!(unpack(&g, first).iter().all(|v| *v == [128, 128, 0]));
    }
}
#[test]
fn falling_sheet_retains_downstroke_and_becomes_quiet_at_source_after_plug() {
    let (mut g, p) = flume(-1, true);
    mine(&mut g, p + IVec3::X);
    beat(&mut g, 23);
    let at = p + 3 * IVec3::X;
    let sheet = |g: &Game| {
        let ck = key_at(at);
        let origin = crate::meridian::tile_origin(ck);
        let land = Neighbourhood::capture(&g.world, ck).draw();
        land.water
            .vertices
            .iter()
            .filter(|v| {
                let p = Vec3::from_array(v.coordinates()) + origin.as_vec3();
                p.y >= 35. && v.water_drift()[2] == 255
            })
            .count()
    };
    let before = sheet(&g);
    assert!(before >= 8, "missing sheet: {before} falling vertices");
    let dir = fresh("sheet");
    reopen(&mut g, &dir);
    assert_eq!(sheet(&g), before);
    plug(&mut g, p + IVec3::X);
    beat(&mut g, 45);
    assert_eq!(sheet(&g), 0);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn an_unedited_natural_shore_refills_a_mined_bank_not_a_new_spring() {
    use crate::terrain::WATER;
    let mut g = Game::new(SEED, false);
    g.intro = 0.;
    g.world.fill(5);
    let mut found = None;
    'z: for z in -45..=45 {
        for x in -45..=45 {
            let at = IVec3::new(x, WATER, z);
            if g.world.get(at) != Sand
                || !g.world.can_edit(at, Air)
                || (1..=3).any(|h| g.world.get(at + h * UP) != Air)
            {
                continue;
            }
            if let Some(q) = SIDES
                .into_iter()
                .map(|d| at + d)
                .find(|q| g.world.get(*q) == Tide)
            {
                found = Some((at, q));
                break 'z;
            }
        }
    }
    let (at, q) = found.expect("a normal beach");
    assert!(g.world.changes.iter().all(|shore| shore.is_empty()));
    assert!(g.world.swash.empty());
    g.player.p = at.as_vec3() + vec3(0.5, 1.001, 0.5);
    mine(&mut g, at);
    beat(&mut g, 5);
    assert_eq!((g.world.get(at), g.world.depth(at)), (Tide, 1));
    assert_eq!((g.world.get(q), g.world.depth(q)), (Tide, 0));
    assert!(!g.world.changes[0].contains_key(&q.to_array()));
}

#[test]
fn one_falling_stack_freezes_across_a_crossing_and_does_not_duplicate() {
    let (mut g, beam) = quarry(-1, false);
    mine(&mut g, beam);
    beat(&mut g, 2);
    drive(&mut g, 5);
    let before = mobile(&g);
    assert_eq!(before.len(), 3);
    g.world.cross(Realm::Hollow, glam::IVec2::ZERO);
    for _ in 0..250 {
        g.sediment_step();
    }
    assert!(g.world.bank().empty());
    assert!(mobile(&g).is_empty());
    g.world.cross(Realm::Sound, glam::IVec2::ZERO);
    assert_eq!(mobile(&g), before);
    beat(&mut g, 10);
    assert_eq!(account(&g, beam), 3);
    assert!(mobile(&g).is_empty());
}

#[test]
fn corrupt_moving_water_and_duplicate_or_unsupported_bodies_never_enter_a_live_slot()
-> anyhow::Result<()> {
    use serde_json::{Value, json};
    let (mut g, p) = flume(15, false);
    mine(&mut g, p + IVec3::X);
    beat(&mut g, 6);
    let dir = fresh("broken-wake");
    save::write(&dir, &mut g)?;
    let path = save::file(&dir, false);
    let original = std::fs::read(&path)?;
    let ok: Value = serde_json::from_slice(&original)?;
    assert!(!ok["currents"][0]["flow"].as_array().unwrap().is_empty());
    for bad in 0..9 {
        let mut v = ok.clone();
        let wake = &mut v["currents"][0];
        let first = wake["flow"][0].clone();
        match bad {
            0 => wake["flow"][0][1] = json!(0),
            1 => wake["flow"][0][1] = json!(9),
            2 => wake["phase"] = json!(BEAT),
            3 => wake["still"] = json!([[16, 39, 7]]),
            4 => wake["flow"][0][0] = json!([18, 40, 7]),
            5 => wake["sand"] = json!([[16, 39, 7], [16, 39, 7]]),
            6 => wake["flow"].as_array_mut().unwrap().push(first),
            7 => wake["sand"] = json!([[16, 39, 8]]),
            _ => wake["sand"] = json!([[16, 44, 8]]),
        }
        let bytes = serde_json::to_vec(&v)?;
        std::fs::write(&path, &bytes)?;
        let mut other = Game::new(SEED, false);
        let before = other.player.p;
        assert!(
            save::start(&dir, &mut other, false).is_err(),
            "corruption {bad}"
        );
        assert_eq!(other.player.p, before);
        assert!(other.world.swash.empty());
        assert_eq!(std::fs::read(&path)?, bytes);
    }
    assert!(!g.world.swash.valid(14, 1, &Default::default()));
    std::fs::write(&path, &original)?;
    let mut live = Game::new(SEED, false);
    save::start(&dir, &mut live, false)?;
    assert_eq!(live.world.swash, g.world.swash);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
