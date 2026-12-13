//! A display name is never a filename. Occupied charts are renamed by
//! replacing exactly one JSON string, not by resimulating or reformatting
//! a voyage. Missing, older, damaged and future versions fail closed.
use super::*;
use crate::chart_house::{Survey, generation, valid_name};
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub name: String,
    pub seed: u32,
    pub edition: Edition,
    pub stamp: (usize, u64),
}
fn inspect(bytes: &[u8], creative: bool) -> Result<Record> {
    let s: Snapshot = serde_json::from_slice(bytes).context("Unreadable chart")?;
    ensure!(
        s.revision == SCHEMA && !s.is_classic(),
        "Open a current voyage first"
    );
    s.check(creative)?;
    Ok(Record {
        name: s.name.context("No chart title")?,
        seed: s.seed,
        edition: s.edition.context("No map")?,
        stamp: fingerprint(bytes),
    })
}
pub(super) fn record(base: &Path, creative: bool) -> Result<Record> {
    guard_shelf(base)?;
    inspect(&read(&file(base, creative))?, creative)
}
/// The parser has already validated a complete Snapshot with no duplicate
/// fields. Scan only top-level string tokens; nested object keys, escapes,
/// indentation and exponential spellings of numbers remain byte-for-byte.
fn replace_name(bytes: &[u8], name: &str) -> Result<Vec<u8>> {
    let mut i = 0;
    let mut depth = 0;
    let mut field = false;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' => {
                let mut stream =
                    serde_json::Deserializer::from_slice(&bytes[i..]).into_iter::<String>();
                let value = stream.next().context("Missing string")??;
                let end = i + stream.byte_offset();
                if field {
                    let mut out = Vec::with_capacity(bytes.len() + name.len());
                    out.extend_from_slice(&bytes[..i]);
                    serde_json::to_writer(&mut out, name)?;
                    out.extend_from_slice(&bytes[end..]);
                    return Ok(out);
                }
                field = depth == 1
                    && value == "name"
                    && bytes[end..].iter().find(|c| !c.is_ascii_whitespace()) == Some(&b':');
                i = end;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    anyhow::bail!("Missing chart name")
}
pub fn rename(base: &Path, creative: bool, expected: &Record, name: &str) -> Result<Record> {
    ensure!(valid_name(name), "Invalid chart name");
    guard_shelf(base)?;
    let path = file(base, creative);
    // Avoid creating data directories for invalid or stale rename requests.
    ensure!(plain(path.clone()), "Chart missing");
    let mut slot = Slot::lock(base, creative, false)?;
    let old = read(&path)?;
    ensure!(
        fingerprint(&old) == expected.stamp,
        "Chart changed elsewhere"
    );
    let record = inspect(&old, creative)?;
    ensure!(record == *expected, "Chart selection changed");
    if name == record.name {
        return Ok(record);
    }
    let new = replace_name(&old, name)?;
    let next = inspect(&new, creative)?;
    ensure!(
        next.name == name && next.seed == record.seed && next.edition == record.edition,
        "Name check failed"
    );
    slot.publish(&new, Some(record.stamp))?;
    Ok(next)
}
/// Build off to the side. Only swap the player's live session after the
/// full survey agrees and the new slot has been durably claimed.
pub fn create(
    base: Option<&Path>,
    g: &mut Game,
    creative: bool,
    name: &str,
    survey: &Survey,
) -> Result<()> {
    ensure!(
        g.during_title && !g.classic_menu && !g.shelf_dirty && g.shelf < 4,
        "Choose a new shelf"
    );
    ensure!(
        valid_name(name) && generation(survey.seed) == survey.edition,
        "Check the name and seed"
    );
    let shadow = g.world.opening_shadow(survey.seed, survey.edition);
    let aligned = shadow.is_some();
    let mut next = match shadow {
        Some(plate) => Game::embark(plate, creative),
        None => Game::land(survey.seed, creative, survey.edition),
    };
    ensure!(
        survey.matches(&next.world),
        "Landing differs from preview. Review chart again."
    );
    next.name = name.to_owned();
    next.shelf = g.shelf;
    next.prefs = g.prefs.clone();
    next.world.set_radius(next.prefs.radius);
    next.world.epoch = g.world.epoch.wrapping_add(1);
    if let Some(base) = base {
        save_snapshot(base, &mut next, true)?;
    }
    if aligned {
        // Only the pristine, identical world itself (not a copy) survives.
        // This keeps its live mesh jobs, installed GPU buffers and epoch.
        // Failed validation or a racing file creation has changed nothing.
        std::mem::swap(&mut next.world, &mut g.world);
        if next.world.radius != next.prefs.radius {
            next.world.set_radius(next.prefs.radius);
        }
    }
    next.aim();
    *g = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::{Arc, Barrier},
    };
    struct Family(PathBuf);
    impl std::ops::Drop for Family {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture(name: &str) -> Result<Family> {
        let folder = PathBuf::from("target").join(format!(
            "chart-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir_all(&folder)?;
        Ok(Family(folder))
    }
    fn title() -> Game {
        let mut g = Game::new(SEED, false);
        g.title();
        g
    }
    fn survey(seed: u32) -> Survey {
        Survey::measure(seed, generation(seed))
    }

    fn warm_home() -> Game {
        let mut g = Game::land(SEED, false, generation(SEED));
        g.title();
        g.world.epoch = 19;
        g.tick(1. / 60.);
        g
    }
    #[test]
    fn opening_reuses_exact_terrain_not_players_or_dirty_worlds() -> Result<()> {
        let sheet = survey(SEED);
        for free in [false, true] {
            let mut g = warm_home();
            let origin = g.world.chunks[&glam::IVec2::ZERO].clone();
            let touched = g.world.dirty.clone();
            g.player.health = 7.;
            g.played = 4.25;
            g.pack.slots[0] = Stack::new(Amber, 30);
            g.prefs.sensitivity = 83;
            create(None, &mut g, free, "Arrival", &sheet)?;
            assert!(!g.during_title && g.pane == Pane::Play);
            assert!(Arc::ptr_eq(&origin, &g.world.chunks[&glam::IVec2::ZERO]));
            assert_eq!(g.world.epoch, 19);
            assert_eq!(g.world.dirty, touched);
            assert_eq!(g.played, 0.);
            assert_eq!(g.player.health, 20.);
            assert_eq!(g.prefs.sensitivity, 83);
            assert_eq!(g.creative, free);
            assert_ne!(g.pack.slots[0].kind, Amber);
            assert!(sheet.matches(&g.world));
        }
        let mut changed = warm_home();
        let loc = glam::ivec3(0, 79, 0);
        assert!(changed.world.edit(loc, Lamp));
        create(None, &mut changed, false, "Safe", &sheet)?;
        assert_eq!(changed.world.epoch, 20);
        assert_eq!(changed.world.get(loc), Air);
        assert!(changed.world.changes.iter().all(|v| v.is_empty()));
        for (mut c, s) in [(title(), SEED), (warm_home(), 130)] {
            let before = c.world.epoch;
            let block = c.world.chunks[&glam::IVec2::ZERO].clone();
            create(None, &mut c, false, "Different", &survey(s))?;
            assert_eq!(c.world.epoch, before.wrapping_add(1));
            assert!(!Arc::ptr_eq(&block, &c.world.chunks[&glam::IVec2::ZERO]));
            assert_eq!(c.world.seed, s);
        }
        Ok(())
    }
    #[test]
    fn failed_pristine_title_claim_keeps_residency_and_shelf_intact() -> Result<()> {
        let f = fixture("title-shadow")?;
        let root = &f.0;
        let mut g = warm_home();
        let key = glam::IVec2::ZERO;
        let first = g.world.chunks[&key].clone();
        let mut bad = survey(SEED);
        bad.cells[0].h += 1;
        assert!(create(Some(root), &mut g, false, "Miss", &bad).is_err());
        assert!(!file(root, false).exists());
        let next = survey(SEED);
        let mut winner = warm_home();
        create(Some(root), &mut winner, false, "First", &next)?;
        let prior = read(&file(root, false))?;
        assert!(create(Some(root), &mut g, false, "Second", &next).is_err());
        assert_eq!(read(&file(root, false))?, prior);
        assert_eq!(g.world.epoch, 19);
        assert!(
            g.during_title && g.pane == Pane::Title && Arc::ptr_eq(&first, &g.world.chunks[&key])
        );
        create(Some(root), &mut g, true, "New", &next)?;
        assert!(Arc::ptr_eq(&first, &g.world.chunks[&key]));
        assert_eq!(read(&file(root, false))?, prior);
        Ok(())
    }
    #[test]
    fn v13_mill_expedition_reopens_off_title_after_two_new_saves() -> Result<()> {
        let f = fixture("tideworks")?;
        let base = &f.0;
        let bytes = include_bytes!("../tests/fixtures/p13-expedition.json");
        let p = previous(base, false, false, 13);
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(&p, bytes)?;
        let mut last = None;
        for i in 0..3 {
            let mut g = warm_home();
            let first = g.world.chunks[&glam::IVec2::ZERO].clone();
            scan(base, &mut g);
            assert_eq!(g.upgrade_from[0], (i == 0).then_some(13));
            start(base, &mut g, false)?;
            assert!(
                g.world
                    .chunks
                    .get(&glam::IVec2::ZERO)
                    .is_none_or(|a| !Arc::ptr_eq(a, &first))
            );
            assert_eq!(g.world.epoch, 20);
            assert!(g.player.p.x > 145. && g.pane == Pane::Play && !g.creative);
            assert_eq!(g.pack.slots[2], Stack::new(Boards, 4));
            assert_eq!(g.pack.slots[0], Stack::new(Berry, 2));
            assert_eq!(g.world.edition, generation(SEED));
            assert!(g.world.center.x >= 9);
            assert_eq!(read(&p)?, bytes);
            write(base, &mut g)?;
            let current = read(&file(base, false))?;
            let s: Snapshot = serde_json::from_slice(&current)?;
            assert_eq!(s.revision, SCHEMA);
            if let Some(previous) = &last {
                assert_eq!(previous, &current);
            }
            last = Some(current);
        }
        assert_eq!(read(&p)?, bytes);
        Ok(())
    }

    #[test]
    fn title_paints_each_actual_slot_source_inside_its_own_hit_box() -> Result<()> {
        use crate::{sim::Action, ui::Journal};
        let temp = fixture("painted-origins")?;
        let mut g = title();
        let ctx = egui::Context::default();
        let mut j = Journal::default();
        let mut preview = |base: &Path, source: [Option<u32>; 2], active: [bool; 2]| {
            scan(base, &mut g);
            assert_eq!(g.available, active);
            assert_eq!(g.upgrade_from, source);
            for size in [
                [600, 350],
                [1024, 640],
                [1280, 720],
                [1920, 1080],
                [5120, 1440],
            ] {
                let out = j.draw(&ctx, &mut g, size);
                let labels: Vec<_> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some((
                            t.galley.text().to_owned(),
                            egui::Rect::from_min_size(t.pos, t.galley.size()),
                        )),
                        _ => None,
                    })
                    .collect();
                out.drop_without_applying_deltas();
                assert_eq!(
                    labels
                        .iter()
                        .filter(|(s, _)| s.starts_with("Copy "))
                        .count(),
                    source.iter().flatten().count()
                );
                for (i, mode) in ["expedition", "workshop"].into_iter().enumerate() {
                    let expected = match source[i] {
                        Some(n) => format!("Copy {mode} from {n}"),
                        None if active[i] => format!("Continue {mode}"),
                        None if i == 0 => "Begin expedition".to_owned(),
                        None => "Open workshop".to_owned(),
                    };
                    let action = Action::Start(i == 1);
                    let block = j.hits.iter().find(|h| h.1 == action).unwrap().0;
                    let lookup = |name: &str| {
                        labels
                            .iter()
                            .find(|(text, rect)| text == name && block.contains(rect.center()))
                            .unwrap_or_else(|| {
                                panic!("{size:?} missing {name} in {block:?}; rendered {labels:?}")
                            })
                            .1
                    };
                    let label = lookup(&expected);
                    let key = lookup(if i == 0 { "ENTER" } else { "B" });
                    assert!(block.contains_rect(label) && block.contains_rect(key));
                    assert!(
                        label.right() + 8.0 <= key.left(),
                        "{size:?} {expected}: {label:?} vs {key:?}"
                    );
                    for at in [label.center(), key.center()] {
                        j.pointer = [at.x * j.scale, at.y * j.scale];
                        assert_eq!(j.hit(), action);
                    }
                }
            }
        };
        // One journal lives through every shelf change; stale rows cannot
        // hide behind independent, freshly made UI state.
        for (index, versions) in [
            [None, None],
            [Some(12), Some(12)],
            [Some(11), Some(12)],
            [Some(12), Some(11)],
            [None, Some(12)],
            [Some(12), None],
            [Some(11), Some(11)],
            [Some(10), Some(11)],
            [Some(11), Some(9)],
            [None, Some(11)],
            [Some(11), None],
            [Some(10), Some(10)],
            [Some(9), Some(10)],
            [Some(10), Some(9)],
            [None, Some(10)],
            [Some(10), None],
            [Some(3), Some(4)],
            [Some(5), Some(6)],
            [Some(7), Some(8)],
            [Some(4), Some(3)],
            [Some(6), Some(5)],
            [Some(8), Some(7)],
        ]
        .into_iter()
        .enumerate()
        {
            let base = temp.0.join(format!("offer-{index}"));
            fs::create_dir(&base)?;
            for (i, source) in versions.into_iter().enumerate() {
                let Some(v) = source else { continue };
                // Keep any supported 9 and 10 neighbours behind the latest offers.
                for revision in v.min(9)..=v {
                    let path = previous(&base, i == 1, false, revision);
                    let mode = if i == 0 { "expedition" } else { "workshop" };
                    fs::create_dir_all(path.parent().unwrap())?;
                    fs::copy(format!("tests/fixtures/p{revision}-{mode}.json"), path)?;
                }
            }
            preview(&base, versions, [false; 2]);
            if let [Some(a), Some(b)] = versions
                && a == b
            {
                for mode in [false, true] {
                    let mut loaded = title();
                    scan(&base, &mut loaded);
                    start(&base, &mut loaded, mode)?;
                    assert_eq!(loaded.creative, mode);
                    write(&base, &mut loaded)?;
                    preview(&base, [None, (!mode).then_some(b)], [true, mode]);
                }
            }
        }
        Ok(())
    }
    #[test]
    fn changed_copy_offer_never_opens_a_different_generation() -> Result<()> {
        for workshop in [false, true] {
            let mode = if workshop { "workshop" } else { "expedition" };
            let base = fixture("changed-source")?;
            let copy = |n| -> Result<_> {
                let path = previous(&base.0, workshop, false, n);
                fs::create_dir_all(path.parent().unwrap())?;
                let bytes = fs::read(format!("tests/fixtures/p{n}-{mode}.json"))?;
                fs::write(&path, &bytes)?;
                Ok((path, bytes))
            };
            let (nine, a) = copy(9)?;
            let mut g = title();
            scan(&base.0, &mut g);
            assert_eq!(g.upgrade_from[workshop as usize], Some(9));
            let (ten, b) = copy(10)?;
            let error = start(&base.0, &mut g, workshop).expect_err("displayed offer was stale");
            assert!(error.to_string().contains("Chart selection changed"));
            assert!(g.during_title && !file(&base.0, workshop).exists());
            assert_eq!(read(&nine)?, a);
            assert_eq!(read(&ten)?, b);
            scan(&base.0, &mut g);
            assert_eq!(g.upgrade_from[workshop as usize], Some(10));
            start(&base.0, &mut g, workshop)?;
            assert!(!g.during_title && g.creative == workshop);
        }
        Ok(())
    }
    #[test]
    fn ninth_pockets_copy_the_same_rows_without_creating_materials() -> Result<()> {
        for (stem, creative) in [
            ("expedition", false),
            ("workshop", true),
            ("shutters", false),
        ] {
            let f = fixture("wide-kit")?;
            let old = previous(&f.0, creative, false, 12);
            let before = fs::read(format!("tests/fixtures/p12-{stem}.json"))?;
            fs::create_dir_all(old.parent().unwrap())?;
            fs::write(&old, &before)?;
            let previous: Snapshot = serde_json::from_slice(&before)?;
            for pass in 0..3 {
                let mut g = title();
                scan(&f.0, &mut g);
                assert_eq!(g.upgrade_from[creative as usize], (pass == 0).then_some(12));
                start(&f.0, &mut g, creative)?;
                assert_eq!(g.pane, Pane::Play);
                assert_eq!(g.growth_clock, previous.growth_clock);
                assert_eq!(g.pack.selected, previous.pack.selected);
                assert_eq!(g.pack.slots.len(), 45);
                for i in 0..5 {
                    assert_eq!(
                        &g.pack.slots[i * 9..i * 9 + 8],
                        &previous.pack.slots[i * 8..i * 8 + 8]
                    );
                    assert!(g.pack.slots[i * 9 + 8].empty());
                }
                assert_eq!(file(&f.0, creative).exists(), pass > 0);
                write(&f.0, &mut g)?;
                assert_eq!(read(&old)?, before);
            }
        }
        Ok(())
    }
    #[test]
    fn p11_charts_keep_marked_and_lost_berths_and_workshop_in_separate_copies() -> Result<()> {
        for (stem, creative, expected) in [
            ("expedition", false, Pane::Play),
            ("lost", false, Pane::Lost),
            ("workshop", true, Pane::Play),
        ] {
            let f = fixture("first-light")?;
            let old = previous(&f.0, creative, false, 11);
            let before = fs::read(format!("tests/fixtures/p11-{stem}.json"))?;
            fs::create_dir_all(old.parent().unwrap())?;
            fs::write(&old, &before)?;
            let s: Snapshot = serde_json::from_slice(&before)?;
            assert_eq!(s.revision, 11);
            for pass in 0..3 {
                let mut g = title();
                scan(&f.0, &mut g);
                assert_eq!(g.upgrade_from[creative as usize], (pass == 0).then_some(11));
                start(&f.0, &mut g, creative)?;
                assert_eq!(g.pane, expected);
                assert_eq!(g.berth, s.berth);
                let mut wide = s.pack.slots.clone();
                crate::pack::widen(&mut wide);
                assert_eq!(g.pack.slots, wide);
                assert_eq!(g.player.health, s.health);
                assert_eq!(g.played, s.played);
                assert_eq!(g.growth_clock, 0.);
                assert_eq!(file(&f.0, creative).exists(), pass > 0);
                write(&f.0, &mut g)?;
                assert_eq!(read(&old)?, before);
            }
        }
        Ok(())
    }
    #[test]
    fn rain_and_partial_plant_pulses_reopen_without_an_extra_degree_of_growth() -> Result<()> {
        let f = fixture("garden")?;
        let root = &f.0;
        let mut g = Game::new(SEED, false);
        let at = glam::ivec3(1, 32, 1);
        let roof = at + glam::IVec3::Y * 3;
        let site = g.site(at);
        assert!(g.world.edit(at - glam::IVec3::Y, Loam));
        assert!(g.world.edit(at, Seedling));
        assert!(g.world.edit(roof, Bellglass));
        g.garden.insert(site, 32);
        g.growth_clock = 0.234375;
        g.played = 215.;
        g.refresh_weather();
        write(root, &mut g)?;
        for _ in 0..4 {
            g = title();
            scan(root, &mut g);
            start(root, &mut g, false)?;
            assert_eq!(g.growth_clock, 0.234375);
            assert_eq!(g.garden[&site], 32);
            assert_eq!(g.world.get(roof), Bellglass);
            assert!(!g.world.receives_rain(at));
            assert!(g.storm > 0.99);
            write(root, &mut g)?;
        }
        g.garden_step(0.015625);
        assert_eq!(g.garden[&site], 33);
        assert_eq!(g.growth_clock, 0.);
        let mut earlier = Snapshot::gather(&g);
        earlier.narrow_for_legacy_test();
        earlier.revision = 11;
        assert!(earlier.check(false).is_err());
        assert!(g.world.edit(roof, Air));
        write(root, &mut g)?;
        g = title();
        scan(root, &mut g);
        start(root, &mut g, false)?;
        assert!(g.world.receives_rain(at));
        g.garden_step(0.25);
        assert_eq!(g.garden[&site], 35);
        let mut bad = Snapshot::gather(&g);
        for clock in [-0.001, 0.25, f32::NAN] {
            bad.growth_clock = clock;
            assert!(bad.check(false).is_err());
        }
        bad.growth_clock = 0.;
        bad.narrow_for_legacy_test();
        bad.revision = 11;
        bad.check(false)?;
        bad.recipe_pin = Some(46);
        assert!(bad.check(false).is_err());
        bad.recipe_pin = None;
        bad.pack.hand = Stack::new(Bellglass, 1);
        assert!(bad.check(false).is_err());
        Ok(())
    }
    #[test]
    fn p10_charts_keep_paid_and_recovered_timber_after_two_more_opens() -> Result<()> {
        for (stem, count, stock) in [("expedition", 2, 1), ("retracted", 0, 10)] {
            let f = fixture("p10-shelves")?;
            let root = &f.0;
            let source = previous(root, false, false, 10);
            let before = read(&PathBuf::from(format!("tests/fixtures/p10-{stem}.json")))?;
            fs::create_dir_all(source.parent().unwrap())?;
            fs::write(&source, &before)?;
            let previous: Snapshot = serde_json::from_slice(&before)?;
            for pass in 0..3 {
                let mut g = title();
                scan(root, &mut g);
                assert_eq!(g.upgrade_from[0], (pass == 0).then_some(10));
                start(root, &mut g, false)?;
                assert_eq!(g.pane, Pane::Play);
                assert_eq!(g.post, previous.post);
                let mut wide = previous.pack.slots.clone();
                crate::pack::widen(&mut wide);
                assert_eq!(g.pack.slots, wide);
                assert_eq!(g.pack.count(Boards), stock);
                assert_eq!(g.joinery, previous.joinery);
                assert_eq!(g.joinery.len(), count);
                for span in &g.joinery {
                    assert!(span.cells().all(|p| g.world.get(p) == span.material));
                }
                assert_eq!(file(root, false).exists(), pass > 0);
                write(root, &mut g)?;
                assert_eq!(read(&source)?, before);
            }
        }
        Ok(())
    }
    #[test]
    fn p9_skippers_keep_their_cargo_footstep_and_order_across_a_separate_copy() -> Result<()> {
        use crate::leaf::{Order, Sling};
        for (stem, order, sling) in [
            ("expedition", Order::Heel, Sling::Full),
            ("wait", Order::Stay, Sling::Woven),
        ] {
            let f = fixture("p9-skippers")?;
            let root = &f.0;
            let from = previous(root, false, false, 9);
            let before = read(&PathBuf::from(format!("tests/fixtures/p9-{stem}.json")))?;
            fs::create_dir_all(from.parent().unwrap())?;
            fs::write(&from, &before)?;
            let previous: Snapshot = serde_json::from_slice(&before)?;
            let mut g = title();
            scan(root, &mut g);
            assert_eq!(g.upgrade_from[0], Some(9));
            start(root, &mut g, false)?;
            assert_eq!(g.post, previous.post);
            let s = g.post.unwrap();
            assert_eq!((s.order, s.sling), (order, sling));
            assert!(!file(root, false).exists());
            write(root, &mut g)?;
            let mut reopened = title();
            scan(root, &mut reopened);
            assert!(reopened.available[0]);
            start(root, &mut reopened, false)?;
            assert_eq!(reopened.post, previous.post);
            reopened.world.fill(2);
            for _ in 0..96 {
                reopened.tick(1. / 120.);
            }
            let next = reopened.post.unwrap();
            assert_eq!(next.sling, sling);
            assert_eq!(next.feet == s.feet, order == Order::Stay);
            write(root, &mut reopened)?;
            assert_eq!(read(&from)?, before);
        }
        Ok(())
    }
    #[test]
    fn both_renamed_coasts_from_p8_are_non_destructive_copies() -> Result<()> {
        let f = fixture("p8-titles")?;
        let root = &f.0;
        for (mode, stem, seed, title_text) in [
            (false, "expedition", 2873, "Wind & Water"),
            (true, "workshop", 5194, "Linden’s Cut"),
        ] {
            let from = previous(root, mode, false, 8);
            let before = read(&PathBuf::from(format!("tests/fixtures/p8-{stem}.json")))?;
            fs::create_dir_all(from.parent().unwrap())?;
            fs::write(&from, &before)?;
            let mut g = title();
            scan(root, &mut g);
            assert_eq!(g.upgrade_from[mode as usize], Some(8));
            start(root, &mut g, mode)?;
            assert_eq!(g.world.seed, seed);
            assert_eq!(g.name, title_text);
            assert_eq!(g.world.edition, Edition::Coast(None));
            assert_eq!(g.world.get(glam::ivec3(3, 16, 6)), Lamp);
            assert_eq!(g.pack.count(Ribbon), 2);
            assert_eq!(g.atlas.pin, Some(19));
            assert_eq!(g.prefs.volume, 47);
            assert!(g.post.is_none());
            write(root, &mut g)?;
            let copy = record(root, mode)?;
            assert_eq!(copy.name, title_text);
            rename(root, mode, &copy, "Tide chart")?;
            assert_eq!(record(root, mode)?.name, "Tide chart");
            assert_eq!(read(&from)?, before);
        }
        Ok(())
    }
    #[test]
    fn exact_survey_name_and_empty_kit_survive_reload_and_rename() -> Result<()> {
        let f = fixture("landing")?;
        let root = &f.0;
        for (i, seed) in [0, SEED, u32::MAX, 3606].into_iter().enumerate() {
            let sheet = survey(seed);
            assert_eq!(survey(seed), sheet);
            let dir = shelf_path(root, i);
            for mode in [false, true] {
                let mut g = title();
                g.shelf = i;
                create(Some(&dir), &mut g, mode, "Möwe’s Pier", &sheet)?;
                assert_eq!(g.name, "Möwe’s Pier");
                assert_eq!(g.creative, mode);
                assert!(sheet.matches(&g.world));
                if !mode {
                    assert!(g.pack.slots.iter().all(|v| v.n == 0))
                }
                g.played = 4.25;
                write(&dir, &mut g)?;
                let saved = file(&dir, mode);
                let bytes = read(&saved)?;
                let mut g = title();
                g.shelf = i;
                scan(&dir, &mut g);
                let entry = g.records[mode as usize].as_ref().unwrap();
                assert_eq!(entry.seed, seed);
                assert_eq!(entry.name, "Möwe’s Pier");
                let edited = rename(&dir, mode, entry, "Wind & Water")?;
                assert_eq!(replace_name(&read(&saved)?, &entry.name)?, bytes);
                assert!(start(&dir, &mut g, mode).is_err());
                scan(&dir, &mut g);
                assert_eq!(g.records[mode as usize], Some(edited));
                start(&dir, &mut g, mode)?;
                assert!(sheet.matches(&g.world));
                assert_eq!(g.played, 4.25);
                assert_eq!(g.name, "Wind & Water");
                assert_eq!(g.shelf, i);
            }
        }
        Ok(())
    }
    #[test]
    fn failed_preview_foreign_slot_and_interleaved_edits_never_overwrite() -> Result<()> {
        let f = fixture("stale")?;
        let dir = &f.0.join("test");
        let p = file(dir, false);
        let mut g = title();
        let mut bad = survey(36);
        bad.cells[0].h += 1;
        assert!(create(Some(dir), &mut g, false, "Sound", &bad).is_err());
        let ok = survey(36);
        for n in [
            "",
            "..",
            "  ",
            "../Voyage",
            " name",
            "name ",
            "Ab\ncd",
            "A\\B",
            "abcde012345678901234567890",
        ] {
            assert!(create(Some(dir), &mut g, false, n, &ok).is_err());
        }
        assert!(!dir.exists() && g.during_title);
        create(Some(dir), &mut g, false, "Cliffs", &ok)?;
        let original = read(&p)?;
        let expected = record(dir, false)?;
        let mut other = title();
        for n in ["New chart", "Other chart"] {
            assert!(create(Some(dir), &mut other, false, n, &ok).is_err());
            assert!(other.during_title);
            assert_eq!(read(&p)?, original);
        }
        let lock = Slot::lock(dir, false, false)?;
        assert!(rename(dir, false, &expected, "Held").is_err());
        drop(lock);
        g.played = 357.;
        write(dir, &mut g)?;
        let saved = read(&p)?;
        assert!(rename(dir, false, &expected, "Late").is_err());
        assert_eq!(read(&p)?, saved);
        let latest = record(dir, false)?;
        let updated = rename(dir, false, &latest, "After")?;
        assert!(write(dir, &mut g).is_err());
        assert_eq!(record(dir, false)?, updated);
        for invalid in [
            br#"{"revision":120,"name":"Foreign"}"#.as_slice(),
            b"not a chart",
            b"",
        ] {
            fs::write(&p, invalid)?;
            scan(dir, &mut other);
            assert!(other.records[0].is_none() && other.available[0]);
            assert!(rename(dir, false, &updated, "Never").is_err());
            assert!(create(Some(dir), &mut other, false, "Never", &ok).is_err());
            assert!(start(dir, &mut other, false).is_err());
            assert_eq!(read(&p)?, invalid);
        }
        fs::remove_file(&p)?;
        assert!(start(dir, &mut other, false).is_err());
        assert!(other.during_title && !p.exists());
        Ok(())
    }
    #[test]
    fn two_contenders_only_one_slot_and_one_rename() -> Result<()> {
        let f = fixture("race")?;
        let dir = &f.0;
        for round in 0..2 {
            let ready = Arc::new(Barrier::new(2));
            let threads = ["East", "West"].map(|name| {
                let dir = dir.clone();
                let ready = ready.clone();
                std::thread::spawn(move || {
                    let before = record(&dir, false).ok();
                    let mut g = title();
                    let sheet = survey(746);
                    ready.wait();
                    if round == 0 {
                        create(Some(&dir), &mut g, false, name, &sheet).is_ok()
                    } else {
                        rename(&dir, false, &before.unwrap(), &format!("Second {name}")).is_ok()
                    }
                })
            });
            assert_eq!(
                threads
                    .into_iter()
                    .filter_map(|t| t.join().ok())
                    .filter(|x| *x)
                    .count(),
                1
            );
            let chart = record(dir, false)?;
            assert_eq!(chart.name.starts_with("Second"), round == 1);
        }
        Ok(())
    }
    #[test]
    fn seventh_chart_exact_carry_and_copy_only_rename() -> Result<()> {
        let f = fixture("seventh")?;
        let dir = &f.0;
        for mode in [false, true] {
            let tag = if mode { "workshop" } else { "expedition" };
            let orig = read(Path::new(&format!("tests/fixtures/p7-{tag}.json")))?;
            let previous = previous(dir, mode, false, 7);
            fs::create_dir_all(previous.parent().unwrap())?;
            fs::write(&previous, &orig)?;
            let mut g = title();
            scan(dir, &mut g);
            assert_eq!(g.upgrade_from[mode as usize], Some(7));
            assert!(create(Some(dir), &mut g, mode, "No", &survey(8)).is_err());
            assert!(!file(dir, mode).exists());
            start(dir, &mut g, mode)?;
            assert_eq!(g.world.edition, Edition::Meridian(0));
            assert_eq!(g.player.carry, glam::vec3(0.023, 0., -0.007));
            let fix = g.bearings;
            assert_eq!(fix.fixes, if mode { 7 } else { 3 });
            write(dir, &mut g)?;
            let entry = record(dir, mode)?;
            rename(dir, mode, &entry, "Twin Arches")?;
            let mut g = title();
            scan(dir, &mut g);
            start(dir, &mut g, mode)?;
            assert_eq!(g.bearings, fix);
            assert_eq!(g.name, "Twin Arches");
            assert_eq!(g.player.carry, glam::vec3(0.023, 0., -0.007));
            assert_eq!(read(&previous)?, orig);
        }
        Ok(())
    }
    #[test]
    fn name_patch_is_one_escaped_token_and_preserves_every_other_byte() -> Result<()> {
        let data=br#"{  "extra": {"name": "nested"}, "value" : ["name",2e3],"n\u0061me"  :  "tw\u006f", "v":-0.0 }"#;
        let expected=br#"{  "extra": {"name": "nested"}, "value" : ["name",2e3],"n\u0061me"  :  "one", "v":-0.0 }"#;
        assert_eq!(replace_name(data, "one")?, expected);
        Ok(())
    }
}
