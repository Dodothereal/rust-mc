//! All placement and book tests use real generated chunks. Studio plates
//! move a spectator camera; they are not proofs of unaided travel.
use super::*;
use crate::{
    chart_house::{SEEDS, generation},
    proof,
    sim::Game,
    world::World,
};
use glam::{ivec3, vec3};
use std::collections::{HashSet, VecDeque};

const LANDINGS: [(Port, Realm, i32, i32); 6] = [
    (Mill, Realm::Sound, CROSSING, TRACK),
    (Row, Realm::Sound, -CROSSING, TRACK),
    (Foundry, Realm::Sound, 0, 162),
    (Baths, Realm::Sound, 0, -183),
    (Archive, Realm::Hollow, CROSSING, TRACK),
    (Loft, Realm::Orchard, CROSSING, TRACK),
];
impl Site {
    fn at(self, u: i32, h: i32, v: i32) -> IVec3 {
        let q = self.centre + self.right * u + self.front * v;
        ivec3(q.x, self.level() + h, q.y)
    }
}
fn district_game(s: Site) -> Game {
    let mut g = Game::land(s.seed, false, generation(s.seed));
    g.world.radius = 5;
    g.prefs.radius = 5;
    g.world.cross(s.realm, key(s.centre.x, s.centre.y));
    g.visits |= 1 << (s.realm as u8);
    g.intro = 0.;
    g.arrivals = 0.;
    g.notice = 0.;
    g.prefs.weather = false;
    g.fauna.clear();
    g
}

#[test]
#[ignore = "writes local GPU plates from synthetic spectator positions"]
fn port_plates() -> anyhow::Result<()> {
    let out = std::path::Path::new("captures/districts");
    std::fs::create_dir_all(out)?;
    let mut c = proof::memory(1280, 720)?;
    for (port, realm, x, z) in LANDINGS {
        let s = site(x, z, realm, SEED).unwrap();
        assert_eq!(port, s.port);
        c.g = district_game(s);
        c.g.clock = 0.335;
        c.g.time = 21.5;
        c.g.prefs.fov = 65;
        c.g.player.flying = true;
        c.g.map_off = true;
        let inside = match port {
            Mill => ((3, 3, 12), (8, 5, 4)),
            Row => ((0, 1, 7), (0, 3, -4)),
            Foundry => ((0, 1, 13), (0, 6, 3)),
            Baths => ((1, 1, 5), (0, 4, -3)),
            Archive => ((0, 8, 8), (0, 10, -9)),
            Loft => ((0, 1, 7), (0, 4, -2)),
        };
        let outer = match port {
            Mill => ((13, 16, 29), (0, 11, 0)),
            Row => ((4, 12, 26), (0, 7, 1)),
            Foundry => ((-8, 13, 24), (0, 8, 0)),
            Baths => ((13, 13, 26), (0, 7, 0)),
            Archive => ((0, 7, 29), (0, 9, 0)),
            Loft => ((13, 13, 30), (0, 10, 0)),
        };
        for (i, (from, to)) in [outer, inside, outer].into_iter().enumerate() {
            if i == 2 {
                c.g.clock = 0.795;
            }
            let at = s.at(from.0, from.1, from.2);
            c.g.player.p = at.as_vec3() + vec3(0.5, 0.01, 0.5);
            c.g.player
                .face(s.at(to.0, to.1, to.2).as_vec3() + Vec3::splat(0.5));
            c.g.aim();
            proof::prewarm(&mut c);
            let name = format!("{port:?}-{i}.png");
            c.still(&out.join(&name))?;
            assert!(!c.g.player.blocked(&c.g.world), "{name}: {at:?}");
        }
    }
    Ok(())
}

#[test]
fn all_24_plans_reuse_the_same_compact_art_for_near_and_far_views() {
    let mut goods = HashSet::new();
    let mut signatures = HashSet::new();
    for port in PORTS {
        for style in 0..STYLES {
            let p = Draft::build(port, style);
            assert!(p.ink.len() > 500);
            let mut checksum = 1_u64;
            for x in -EXTENT..=EXTENT {
                for z in -EXTENT..=EXTENT {
                    let col = p.column(x, z);
                    let mut y0 = LOW - 1;
                    for row in col {
                        let y = i32::from(row.y);
                        assert!(y > y0);
                        y0 = y;
                        let k = row.kind;
                        assert!(k == Air || k == Tide || k.placeable());
                        assert!(!k.device() && !k.needs_pick() && k != Bunk);
                        if k.worked() {
                            goods.insert(k);
                        }
                        let n = bits(x, z, (y + 4) as u32 * 128 + k as u32);
                        checksum = checksum.wrapping_mul(0x100000001b3) ^ u64::from(n);
                    }
                }
            }
            assert!(
                signatures.insert(checksum),
                "{port:?}/{style} repeated an existing plan"
            );
        }
    }
    for &k in &crate::catalogue::ALL[81..109] {
        assert!(goods.contains(&k), "{k:?} was not used");
    }
}

fn dry(w: &World, p: IVec3) -> bool {
    w.get(p - IVec3::Y).solid()
        && (0..=1).all(|dy| {
            let k = w.get(p + dy * IVec3::Y);
            k == Air || k.sprig()
        })
}
fn flood(w: &World, start: IVec3, s: Site) -> HashSet<IVec3> {
    assert!(dry(w, start), "{s:?}: blocked threshold {start:?}");
    let mut seen = HashSet::from([start]);
    let mut todo = VecDeque::from([start]);
    while let Some(p) = todo.pop_front() {
        for dir in [IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z] {
            for dy in [0, -1, 1] {
                let q = p + dir + IVec3::Y * dy;
                let (u, v) = s.local(q.x, q.z);
                if u.abs().max(v.abs()) > EXTENT || seen.contains(&q) || !dry(w, q) {
                    continue;
                }
                let crown = if dy > 0 { p } else { q };
                if dy != 0 && w.get(crown + IVec3::Y * 2).solid() {
                    continue;
                }
                seen.insert(q);
                todo.push_back(q);
            }
        }
    }
    seen
}

#[test]
fn public_ways_reach_working_rooms_and_upper_galleries_across_seams() {
    let mut checked = HashSet::new();
    for seed in SEEDS.into_iter().chain([0, u32::MAX]).chain(1..=64) {
        for (port, r, x, z) in LANDINGS {
            let s = site(x, z, r, seed).unwrap();
            assert_eq!(port, s.port);
            if !checked.insert((port as u8, s.style, s.right)) {
                continue;
            }
            let w = World::charted(seed, r, key(x, z), 3, Default::default(), generation(seed));
            w.chunks.iter().for_each(|(k, c)| assert_eq!(*k, c.key));
            let dry_tiles = flood(&w, s.at(0, 1, 20), s);
            let (work, kind, gallery) = match port {
                Mill => ((2, -1), Hearth, (-6, -6, 5)),
                Row => ((3, 3), Loom, (7, -3, 5)),
                Foundry => ((3, 1), Hearth, (0, -3, 6)),
                Baths => ((3, 5), Store, (0, -10, 0)),
                Archive => ((3, 4), Loom, (0, 8, 7)),
                Loft => ((6, 8), Loom, (0, -10, 5)),
            };
            let (u, v, h) = gallery;
            let at = s.at(work.0, 1, work.1);
            assert_eq!(w.get(at), kind, "{s:?}: station absent");
            assert!(
                [IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z]
                    .into_iter()
                    .any(|d| dry_tiles.contains(&(at + d))),
                "{s:?}: station"
            );
            assert!(
                dry_tiles.contains(&s.at(u, h + 1, v)),
                "{s:?}: no gallery route from public way to {gallery:?}"
            );
            if port == Mill {
                assert!(
                    dry_tiles.contains(&s.at(-10, 15 + s.style as i32, -5)),
                    "{s:?}: watch room unreachable"
                );
            }
            if port == Row {
                for side in [-1, 1] {
                    let end = if side < 0 { 8 } else { 6 + s.style as i32 };
                    assert!(
                        dry_tiles.contains(&s.at(7 * side, 6, end + 1)),
                        "{s:?}: balcony {side} unreachable"
                    );
                }
            }
            let mut towers = 0;
            let mut cuts = 0;
            for du in -EXTENT..=EXTENT {
                for dv in -EXTENT..=EXTENT {
                    let p = s.at(du, 0, dv);
                    if let Some((high, k)) = skyline(p.x, p.z, r, seed, w.edition) {
                        cuts += 1;
                        assert_eq!(w.get(p.with_y(high)), k, "{s:?} {du},{dv}");
                        if high > p.y + 10 {
                            towers += 1;
                        }
                    }
                }
            }
            assert!(cuts > 300 && towers > 10);
        }
        if checked.len() == 48 {
            break;
        }
    }
    assert_eq!(checked.len(), 48);
}

#[test]
fn legacy_shelves_keep_every_launch_tile_and_the_distinct_approaches() {
    for seed in SEEDS.into_iter().chain([0, 1, u32::MAX]) {
        let then = if seed == SEED {
            Edition::Channel
        } else {
            Edition::Coast(None)
        };
        let now = generation(seed);
        assert!(matches!(now, Edition::Districts(None)));
        for realm in Realm::all() {
            for z in -6..=4 {
                for x in -2..=1 {
                    let k = ivec2(x, z);
                    let a = Chunk::for_chart(k, realm, seed, then);
                    let b = Chunk::for_chart(k, realm, seed, now);
                    assert!(
                        a.cells == b.cells && a.eaves == b.eaves && a.roof == b.roof,
                        "legacy landing {seed} {realm:?} {k:?}"
                    );
                }
            }
        }
        let p = site(CROSSING, TRACK, Realm::Sound, seed)
            .unwrap()
            .at(0, 0, 13);
        for old in [
            Edition::Early,
            Edition::Survey,
            Edition::Channel,
            Edition::Coast(None),
            Edition::Meridian(0),
            Edition::Coast(Some(7)),
        ] {
            let c = Chunk::for_chart(key_at(p), Realm::Sound, seed, old);
            assert!(!c.cells.iter().any(|k| k.worked()));
            assert!(skyline(p.x, p.z, Realm::Sound, seed, old).is_none());
        }
        let new = Chunk::for_chart(key_at(p), Realm::Sound, seed, now);
        assert_eq!(new.at(p.x, p.y, p.z), CompassInlay);
        for sector in 0..crate::soundings::CHARTS {
            let ed = now.with_sector(sector);
            assert_eq!(ed.sector(), Some(sector));
            assert_eq!(ed.southern(seed), then.southern(seed));
            assert_eq!(ed.observatory(), then.with_sector(sector).observatory());
            assert!(ed.repaired());
            let k = key_at(ed.observatory().unwrap());
            let a = Chunk::for_chart(k, Realm::Sound, seed, then.with_sector(sector));
            let b = Chunk::for_chart(k, Realm::Sound, seed, ed);
            assert!(a.cells == b.cells);
            let restored = Chunk::for_chart(key_at(p), Realm::Sound, seed, ed);
            assert_eq!(restored.at(p.x, p.y, p.z), CompassInlay);
        }
    }
}

#[test]
fn both_sides_of_every_marked_lane_have_a_walkable_grade() {
    for seed in SEEDS.into_iter().chain([0, u32::MAX]).chain(1..=12) {
        for realm in Realm::all() {
            for sign in [-1, 1] {
                let w = World::charted(
                    seed,
                    realm,
                    key(sign * 84, TRACK),
                    4,
                    Default::default(),
                    generation(seed),
                );
                let first = match realm {
                    Realm::Sound => 40,
                    Realm::Hollow => 51,
                    Realm::Orchard => 73,
                };
                let mut last = None::<IVec3>;
                for d in first..=CROSSING - EXTENT {
                    let x = sign * d;
                    let p = if d == CROSSING - EXTENT {
                        site(x, TRACK, realm, seed).unwrap().at(0, 1, EXTENT)
                    } else {
                        let z = (-5..=9)
                            .find(|&z| Lane::at(x, z, realm, seed).is_some_and(|l| l.lateral == 0))
                            .unwrap();
                        let lane = Lane::at(x, z, realm, seed).unwrap();
                        ivec3(x, lane.floor(x, realm, seed) + 1, z)
                    };
                    assert!(dry(&w, p), "{seed} {realm:?} blocked at {p:?}");
                    if let Some(q) = last {
                        assert!(
                            (p - q).abs().max_element() <= 1,
                            "steep road {realm:?} {seed} {q:?} {p:?}"
                        );
                        assert!(
                            dry(&w, p.with_z(q.z)) || dry(&w, q.with_z(p.z)),
                            "diagonal obstruction"
                        );
                    }
                    last = Some(p);
                }
            }
        }
    }
}

#[test]
fn outer_lodges_repeat_exactly_in_both_grid_signs_and_stay_clear_of_far_buoys() {
    let mut stamps = 0;
    for realm in Realm::all() {
        for seed in [SEED, 0, u32::MAX] {
            for gx in -6..=6_i32 {
                for gz in -4..=4_i32 {
                    if gx.abs() + gz.abs() <= 1 {
                        continue;
                    }
                    let Some(s) = site(gx * X_PITCH, gz * Z_PITCH, realm, seed) else {
                        continue;
                    };
                    let threshold = s.at(0, 0, 20);
                    let k = key_at(threshold);
                    let first = Chunk::for_chart(k, realm, seed, generation(seed));
                    let second = Chunk::for_chart(k, realm, seed, generation(seed));
                    assert!(first.cells == second.cells);
                    assert_eq!(
                        first.at(threshold.x, threshold.y, threshold.z),
                        CompassInlay
                    );
                    assert_eq!(first.at(threshold.x, threshold.y + 1, threshold.z), Air);
                    stamps += 1;
                }
            }
        }
    }
    assert!(stamps > 300);
    for id in 0..crate::soundings::CHARTS {
        let p = crate::soundings::anchor(id);
        for dx in (-130..=130).step_by(13) {
            for dz in (-130..=130).step_by(13) {
                let q = p + ivec3(dx, 0, dz);
                let Some(s) = site(q.x, q.z, Realm::Sound, SEED) else {
                    continue;
                };
                let (u, v) = s.local(q.x, q.z);
                assert!(u.abs().max(v.abs()) > 40);
            }
        }
    }
}

/// Start at Home with an empty belt. Use time, keys, collisions, ray tests,
/// tool costs, loose drops, shelf writes and ordinary placements.
#[test]
fn walk_the_signal_road_use_the_kiln_and_restore_an_earned_floor() -> anyhow::Result<()> {
    signal_road(|_, _| Ok(()))
}

/// Same input loop, observed by the shipping renderer. Do not mark the
/// gallery cameras as earned: only these frames use the real walking route.
#[test]
#[ignore = "writes local GPU plates during a real empty-belt expedition"]
fn signal_road_plates() -> anyhow::Result<()> {
    let out = std::path::Path::new("captures/districts");
    std::fs::create_dir_all(out)?;
    let mut c = proof::memory(1280, 720)?;
    signal_road(|g, name| {
        std::mem::swap(g, &mut c.g);
        // Prewarm meshes, never position the player or grant supplies.
        // Six live rings suffice for this close-range sequence.
        c.g.world.fill(6);
        c.r.synchronize(&mut c.g.world, true);
        let result = c.still(&out.join(format!("Road-{name}.png")));
        println!(
            "{name}: {:.2}s at {:?}, {} floor tiles",
            c.g.played,
            c.g.player.p,
            c.g.pack.count(Herringbone)
        );
        std::mem::swap(g, &mut c.g);
        result
    })
}

fn signal_road(mut frame: impl FnMut(&mut Game, &str) -> anyhow::Result<()>) -> anyhow::Result<()> {
    use crate::{
        save,
        sim::{Pane, blocked},
    };
    use winit::keyboard::KeyCode::{KeyW, Space};
    let s = site(CROSSING, TRACK, Realm::Sound, SEED).unwrap();

    let mut g = Game::land(s.seed, false, generation(s.seed));
    assert!(g.pack.slots.iter().all(|slot| slot.empty()));
    let first = g.player.p.floor().as_ivec3();
    assert!(!g.player.blocked(&g.world));
    let end = s.at(0, 1, -1).as_vec3() + vec3(0.5, 0., 0.5);
    let mut centre = key_at(first);
    let plates = [
        (25., "01-loggia"),
        (34.5, "02-crossing"),
        (74., "03-wayside"),
        (105., "04-sighting"),
        (121., "05-forecourt"),
        (134., "06-awning"),
    ];
    let mut next = 0;
    g.press(KeyW, true);
    for _ in 0..2400 {
        let p = g.player.p;
        if p.x >= end.x - 0.31 {
            break;
        }
        let ahead = (p.x.floor() as i32 + 2).min(CROSSING);
        let z = (-5..=9)
            .find(|&q| Lane::at(ahead, q, s.realm, s.seed).is_some_and(|l| l.lateral == 0))
            .unwrap_or(TRACK);
        let to = vec3(
            (ahead as f32 + 0.5).max(p.x + 1.),
            g.player.eye().y,
            z as f32 + 0.5,
        );
        let dir = (to - g.player.eye()).normalize();
        g.player.face(to);
        if let Some(&(x, name)) = plates.get(next)
            && p.x >= x
        {
            if x > 100. {
                g.player.pitch = 0.25;
            }
            frame(&mut g, name)?;
            next += 1;
        }
        if g.player.floor && blocked(&g.world, p + dir * 0.65) {
            g.press(Space, true);
            g.press(Space, false);
        }
        g.tick(1. / 60.);
        let at = key_at(g.player.p.floor().as_ivec3());
        if at != centre {
            centre = at;
            g.world.fill(2);
        }
        assert!(!g.player.blocked(&g.world), "blocked at {:?}", g.player.p);
    }
    g.press(KeyW, false);
    for _ in 0..42 {
        g.tick(1. / 60.)
    }
    assert!(
        g.player.p.distance(end) < 0.5,
        "stuck at {:?}, expected {end:?}",
        g.player.p
    );
    assert!(!g.player.flying && !g.creative && g.player.floor);
    let kiln = s.at(2, 1, -1);
    g.player.face(kiln.as_vec3() + Vec3::splat(0.5));
    g.aim();
    assert_eq!(g.focus.map(|h| (h.p, h.k)), Some((kiln, Hearth)));
    g.click(false, true);
    g.click(false, false);
    assert_eq!(g.pane, Pane::Pack);
    assert!(g.station(Hearth));
    frame(&mut g, "07-kiln")?;
    g.open(Pane::Play);
    let tile = s.at(0, 0, 1);
    g.player.face(tile.as_vec3() + vec3(0.5, 0.94, 0.5));
    g.aim();
    assert_eq!(g.focus.map(|h| (h.p, h.k)), Some((tile, Herringbone)));
    g.click(true, true);
    for _ in 0..100 {
        g.tick(1. / 60.);
        if g.world.get(tile) == Air {
            break;
        }
    }
    g.click(true, false);
    for _ in 0..30 {
        g.tick(1. / 60.);
    }
    assert_eq!(g.world.get(tile), Air);
    assert_eq!(g.pack.count(Herringbone), 1);
    frame(&mut g, "08-lift")?;
    let scratch = mill_shelf()?;
    save::write(&scratch, &mut g)?;
    let mut other = Game::new(SEED, false);
    save::start(&scratch, &mut other, false)?;
    assert_eq!(other.world.edition, g.world.edition);
    assert_eq!(other.world.get(tile), Air);
    assert_eq!(other.pack.count(Herringbone), 1);
    assert_eq!(other.pack.active().kind, Herringbone);
    assert!(other.player.p.distance(g.player.p) < 0.005);
    other.player.face(tile.as_vec3() + vec3(0.5, 0.69, 0.5));
    other.aim();
    assert_eq!(other.focus.map(|h| h.p + h.normal), Some(tile));
    other.click(false, true);
    other.click(false, false);
    assert_eq!(other.world.get(tile), Herringbone);
    assert_eq!(other.pack.count(Herringbone), 0);
    save::write(&scratch, &mut other)?;
    save::start(&scratch, &mut g, false)?;
    assert_eq!(g.world.get(tile), Herringbone);
    assert_eq!(g.pack.count(Herringbone), 0);
    frame(&mut g, "09-repaired")?;
    std::fs::remove_dir_all(scratch)?;
    Ok(())
}

fn mill_shelf() -> anyhow::Result<std::path::PathBuf> {
    std::fs::create_dir_all("target")?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let scratch =
        std::path::Path::new("target").join(format!("mill-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&scratch)?;
    Ok(scratch)
}

/// Controlled recipe matrix: stock is a fixture, not an earned run. The two
/// stations, range checks, reserve, heating, collection and shelf are real.
#[test]
fn port_work_orders_debit_once_and_preserve_a_hot_celadon_batch() -> anyhow::Result<()> {
    use crate::{
        catalogue::RECIPES,
        pack::{Pack, Stack},
        save,
        sim::{Action, Pane},
    };
    let mut attempted = HashSet::new();
    for (x, work, feet) in [(CROSSING, (2, -1), -1), (-CROSSING, (3, 3), 3)] {
        let s = site(x, TRACK, Realm::Sound, SEED).unwrap();
        let mut g = district_game(s);
        g.player.p = s.at(0, 1, feet).as_vec3() + vec3(0.5, 0.001, 0.5);
        let bench = s.at(work.0, 1, work.1);
        let station = if x > 0 { Hearth } else { Loom };
        let at = g.site(bench);
        g.player.face(bench.as_vec3() + Vec3::splat(0.5));
        g.aim();
        assert_eq!(g.focus.map(|h| (h.p, h.k)), Some((bench, station)));
        assert!(g.station(station));
        for (i, p) in RECIPES.iter().enumerate().filter(|(_, r)| {
            r.product.worked() && (r.near == station || (station == Hearth && r.near == Air))
        }) {
            assert!(attempted.insert(p.product));
            g.open(Pane::Play);
            g.pack = Pack::blank();
            g.click(false, true);
            g.click(false, false);
            assert_eq!(g.pane, Pane::Pack);
            let short = p.parts.last().unwrap().0;
            for &(k, n) in p.parts {
                let quantity = n - u16::from(k == short);
                if quantity != 0 {
                    assert!(g.pack.add(Stack::new(k, quantity)).empty());
                }
            }
            let before = g.pack.slots.clone();
            assert!(!g.can_make(i));
            g.action(Action::Craft(i), false);
            assert!(g.fires.is_empty());
            assert_eq!(g.pack.slots, before);
            assert!(g.pack.add(Stack::new(short, 1)).empty());
            assert!(
                g.can_make(i),
                "{:?} can't be made at {:?}",
                p.product,
                station
            );
            g.action(Action::Craft(i), false);
            g.action(Action::Craft(i), false);
            for &(k, _) in p.parts {
                assert_eq!(g.pack.count(k), 0);
            }
            let output = Stack::new(p.product, p.count);
            if p.near == Hearth {
                assert_eq!(g.fires.len(), 1);
                let job = g.fires[&at];
                assert_eq!(job.stock, output);
                assert!(job.valid() && job.matches(i) && !job.automated);
                assert_eq!(g.pack.count(p.product), 0);
                g.tick(0.1);
                assert_eq!(g.fires[&at], job, "an open kit must pause heat");
                g.open(Pane::Play);
                for _ in 0..88 {
                    g.tick(1. / 60.);
                }
                let interim = g.fires[&at];
                assert!(interim.left > 0. && interim.left < job.left);
                if p.product == Celadon {
                    let scratch = mill_shelf()?;
                    save::write(&scratch, &mut g)?;
                    let mut other = Game::new(SEED, false);
                    save::start(&scratch, &mut other, false)?;
                    assert_eq!(other.fires[&at], interim);
                    assert_eq!(other.pack.count(p.product), 0);
                    assert_eq!(other.world.get(bench), Hearth);
                    assert_eq!(other.world.edition, g.world.edition);
                    g = other;
                    std::fs::remove_dir_all(scratch)?;
                }
                for _ in 0..168 {
                    g.tick(1. / 60.);
                }
                assert!(g.fires.is_empty());
                assert_eq!(g.pack.count(p.product), p.count);
                g.fire_step(12.);
            }
            assert_eq!(g.pack.count(p.product), p.count);
            assert_eq!(g.pack.slots.iter().filter(|a| !a.empty()).count(), 1);
        }
    }
    assert_eq!(attempted.len(), 28);
    Ok(())
}

#[test]
fn arcade_and_observatory_marks_match_the_real_masonry() {
    for seed in SEEDS.into_iter().chain([0, u32::MAX, 6_145_182]) {
        let ed = generation(seed);
        let r = Realm::Sound;
        for sign in [-1, 1] {
            let at = headland(sign);
            let floor = sample(at, TRACK, r, seed).h.max(WATER + 1);
            let lane = Lane::at(ROAD_START * sign, TRACK, r, seed).unwrap();
            assert_eq!(floor, lane.floor(ROAD_START * sign, r, seed));
            let w = World::charted(
                seed,
                r,
                key(ROAD_START * sign, TRACK),
                1,
                Default::default(),
                ed,
            );
            for d in at.abs() + 1..ROAD_START {
                let x = d * sign;
                for z in TRACK - GATE_WIDTH..=TRACK + GATE_WIDTH {
                    if (z - TRACK).abs() <= 1 {
                        assert!(dry(&w, ivec3(x, floor + 1, z)));
                    }
                    if let Some((h, k)) = skyline(x, z, r, seed, ed) {
                        assert_eq!(w.get(ivec3(x, h, z)), k);
                    }
                }
            }
        }
        let area = ed.with_sector((seed % 16) as u8);
        let origin = area.observatory().unwrap();
        for p in crate::soundings::LENSES {
            let p = p + origin;
            let c = Chunk::for_chart(key_at(p), r, seed, area);
            assert_eq!(
                skyline(p.x, p.z, r, seed, area),
                Some((p.y, c.at(p.x, p.y, p.z)))
            );
        }
    }
}
