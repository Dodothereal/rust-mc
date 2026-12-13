//! Repeatable runs use the same scene, controls, presentation and GPU as the
//! interactive window. They deliberately have no player-save destination.
use crate::{
    client::Client,
    render::Renderer,
    sim::{Action, Pane},
    terrain::Realm,
};
use anyhow::{Context, Result, ensure};
use std::path::Path;
use std::time::Instant;
use winit::{
    event::MouseButton,
    keyboard::KeyCode::{self, *},
};

pub(super) fn memory(width: u32, height: u32) -> Result<Client> {
    memory_at(width, height, None)
}
pub(super) fn memory_at(
    width: u32,
    height: u32,
    folder: Option<std::path::PathBuf>,
) -> Result<Client> {
    let instance = wgpu::Instance::default();
    let (render, _) = Renderer::new(&instance, None, width, height)?;
    eprintln!(
        "Rust MC {} · {} · {width} × {height}",
        env!("CARGO_PKG_VERSION"),
        render.gpu_name
    );
    Ok(Client::new(render, folder))
}
pub(super) fn prewarm(c: &mut Client) {
    c.g.world.fill(c.g.prefs.radius);
    c.r.synchronize(&mut c.g.world, true);
}
fn tap(c: &mut Client, key: KeyCode) {
    c.physical_key(key, true);
    c.physical_key(key, false);
    c.update(1. / 60.);
}
fn click(c: &mut Client, a: Action, right: bool) -> Result<()> {
    let r = c
        .journal
        .hits
        .iter()
        .find(|h| h.1 == a)
        .with_context(|| format!("Missing action {a:?} in {:?}", c.g.pane))?
        .0;
    let scale = c.journal.scale;
    c.pointer(r.center().x * scale, r.center().y * scale);
    ensure!(c.g.hover == a, "Hit mismatch for {a:?}: {:?}", c.g.hover);
    let button = if right {
        MouseButton::Right
    } else {
        MouseButton::Left
    };
    c.button(button, true);
    c.button(button, false);
    c.update(1. / 60.);
    Ok(())
}
/// A synthetic regression, not part of the unassisted survival film.
/// An old chart can already be above the inaccessible Glassdeep cap when
/// opened. Exercise the actual pause buttons and recovery from disk.
pub fn quay(dir: &Path) -> Result<()> {
    use crate::{
        catalogue::Kind::Boards,
        pack::Stack,
        save,
        sim::{Game, HOME},
        terrain::TOP,
    };
    use glam::{IVec2, Vec3, vec3};
    use std::{fmt::Write as _, fs};
    fs::create_dir(dir)?;
    let mut c = memory(1280, 720)?;
    let mut report = String::from(
        "Synthetic pier test; one supplied board paid by a real right-click. Old roof position and later loss are deliberate fixtures.\n",
    );
    for seed in [64010, 2873, 5194, 3606] {
        let yard = dir.join(seed.to_string());
        fs::create_dir(&yard)?;
        c.g = Game::new(seed, false);
        c.g.world.cross(Realm::Hollow, IVec2::ZERO);
        c.g.visits = 3;
        c.g.intro = 0.;
        let pier = HOME.floor().as_ivec3();
        c.g.player.p = HOME + 2. * Vec3::X;
        c.g.pack.slots[0] = Stack::new(Boards, 1);
        c.g.select(0);
        c.g.player.face(pier.as_vec3() + vec3(0.5, -0.01, 0.5));
        c.g.aim();
        ensure!(c.g.focus.map(|h| h.p + h.normal) == Some(pier));
        prewarm(&mut c);
        c.still(&yard.join("1-before.png"))?;
        c.button(MouseButton::Right, true);
        c.button(MouseButton::Right, false);
        ensure!(c.g.world.get(pier) == Boards && c.g.pack.slots[0].empty());
        let edits = c.g.world.changes.clone();
        let kit = c.g.pack.slots.clone();
        prewarm(&mut c);
        c.still(&yard.join("2-paid.png"))?;
        c.g.player.p = vec3(0.5, TOP as f32 + 0.001, 5.5);
        c.g.player.face(HOME + 5. * Vec3::NEG_Z);
        save::write(&yard, &mut c.g)?;
        save::start(&yard, &mut c.g, false)?;
        ensure!(c.g.pane == Pane::Play && c.g.player.p.y >= TOP as f32);
        prewarm(&mut c);
        c.still(&yard.join("3-old-cap.png"))?;
        tap(&mut c, Escape);
        ensure!(c.g.pane == Pane::Pause);
        c.still(&yard.join("4-pause.png"))?;
        click(&mut c, Action::Recall, false)?;
        ensure!(c.g.pane == Pane::Pause);
        c.still(&yard.join("5-confirm.png"))?;
        click(&mut c, Action::Recall, false)?;
        let tile = (c.g.player.p + Vec3::Y * 0.004).floor().as_ivec3();
        let delta = tile - pier;
        ensure!(c.g.pane == Pane::Play && delta.y == 0 && delta.abs().element_sum() == 1);
        ensure!(
            !c.g.player.blocked(&c.g.world) && c.g.pack.slots == kit && c.g.world.changes == edits
        );
        c.g.player.face(pier.as_vec3() + Vec3::splat(0.5));
        c.g.aim();
        prewarm(&mut c);
        c.still(&yard.join("6-recalled.png"))?;
        c.g.player.health = 0.;
        c.g.open(Pane::Lost);
        save::write(&yard, &mut c.g)?;
        save::start(&yard, &mut c.g, false)?;
        ensure!(c.g.pane == Pane::Lost);
        prewarm(&mut c);
        c.still(&yard.join("7-lost.png"))?;
        tap(&mut c, Enter);
        let back = (c.g.player.p + Vec3::Y * 0.004).floor().as_ivec3();
        ensure!(c.g.pane == Pane::Play && c.g.player.health == 20. && tile == back);
        ensure!(
            !c.g.player.blocked(&c.g.world) && c.g.pack.slots == kit && c.g.world.changes == edits
        );
        prewarm(&mut c);
        c.still(&yard.join("8-resumed.png"))?;
        writeln!(
            report,
            "Seed {seed}: paid at {pier:?}; reopened above cap; Recall to {tile:?}; reloaded Lost; recovered at {back:?}. Board retained in world; none in kit."
        )?;
    }
    fs::write(dir.join("controls.txt"), &report)?;
    eprint!("{report}");
    Ok(())
}

/// Real file offers and pointer actions over a disposable root. The four
/// charts are synthetic, versioned test fixtures, not a user's saved games.
pub fn shelves(dir: &Path) -> Result<()> {
    use crate::save;
    use std::{fmt::Write as _, fs};
    fs::create_dir(dir)?;
    let mut report = String::new();
    for (width, height) in [(1024, 640), (1280, 720)] {
        let yard = dir.join(format!("{width}x{height}"));
        let base = yard.join("charts");
        fs::create_dir(&yard)?;
        fs::create_dir(&base)?;
        let mut sources = Vec::new();
        for (slot, name, bytes) in [
            (
                0,
                "charts-v9/expedition.json",
                include_bytes!("../tests/fixtures/p9-expedition.json").as_slice(),
            ),
            (
                0,
                "charts-v9/workshop.json",
                include_bytes!("../tests/fixtures/p9-workshop.json").as_slice(),
            ),
            (
                0,
                "charts-v10/expedition.json",
                include_bytes!("../tests/fixtures/p10-expedition.json").as_slice(),
            ),
            (
                0,
                "charts-v10/workshop.json",
                include_bytes!("../tests/fixtures/p10-workshop.json").as_slice(),
            ),
            (
                1,
                "charts-v9/expedition.json",
                include_bytes!("../tests/fixtures/p9-expedition.json").as_slice(),
            ),
            (
                1,
                "charts-v10/workshop.json",
                include_bytes!("../tests/fixtures/p10-workshop.json").as_slice(),
            ),
            (
                2,
                "charts-v10/expedition.json",
                include_bytes!("../tests/fixtures/p10-expedition.json").as_slice(),
            ),
        ] {
            let path = save::shelf_path(&base, slot).join(name);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(&path, bytes)?;
            sources.push((path, bytes));
        }
        let mut c = Client::new(memory(width, height)?.r, Some(base.clone()));
        let mut show = |c: &mut Client, name: &str, shelf, offered, current| -> Result<()> {
            ensure!(c.g.pane == Pane::Title && c.g.shelf == shelf);
            ensure!(c.g.upgrade_from == offered && c.g.available == current);
            prewarm(c);
            c.still(&yard.join(format!("{name}.png")))?;
            writeln!(
                report,
                "{width}x{height} {name} shelf={} sources={offered:?} current={current:?}",
                shelf + 1
            )?;
            Ok(())
        };
        let both = [Some(10); 2];
        let none = [false; 2];
        show(&mut c, "1-both", 0, both, none)?;
        click(&mut c, Action::Shelf(1), false)?;
        show(&mut c, "2-mixed", 1, [Some(9), Some(10)], none)?;
        click(&mut c, Action::Shelf(2), false)?;
        show(&mut c, "3-one", 2, [Some(10), None], none)?;
        click(&mut c, Action::Shelf(3), false)?;
        show(&mut c, "4-empty", 3, [None; 2], none)?;
        click(&mut c, Action::Shelf(0), false)?;
        show(&mut c, "5-again", 0, both, none)?;
        for (mode, expected) in [(false, "Tender Marsh"), (true, "Linden’s Cut")] {
            let target = save::file(&base, mode);
            click(&mut c, Action::Start(mode), false)?;
            ensure!(c.g.pane == Pane::Play && c.g.creative == mode && c.g.name == expected);
            ensure!(!target.exists());
            tap(&mut c, Escape);
            c.advance_hits();
            click(&mut c, Action::Return, false)?;
            ensure!(target.is_file());
            if !mode {
                show(
                    &mut c,
                    "6-expedition-saved",
                    0,
                    [None, Some(10)],
                    [true, false],
                )?;
            } else {
                show(&mut c, "7-both-saved", 0, [None; 2], [true; 2])?;
            }
        }
        for (source, original) in sources {
            ensure!(fs::read(source)? == original);
        }
        writeln!(
            report,
            "Both copies created on first save, all seven original files unchanged."
        )?;
    }
    fs::write(dir.join("offers.txt"), &report)?;
    eprint!("{report}");
    Ok(())
}

pub fn surveys(dir: &Path) -> Result<()> {
    use crate::chart_house::{Cmd, SEEDS};
    std::fs::create_dir_all(dir)?;
    let mut c = memory(1280, 720)?;
    for (i, seed) in SEEDS.into_iter().enumerate() {
        prewarm(&mut c);
        c.still(&dir.join(format!("{i}-title.png")))?;
        if i > 0 {
            click(&mut c, Action::Shelf(i), false)?;
            c.advance_hits();
        }
        click(&mut c, Action::Desk(Cmd::Begin(false)), false)?;
        c.settle_chart()?;
        c.still(&dir.join(format!("{i}-survey.png")))?;
        let sheet = c.g.desk.as_ref().unwrap().sheet.clone().unwrap();
        ensure!(sheet.seed == seed);
        click(&mut c, Action::Desk(Cmd::Rotate(1)), false)?;
        c.advance_hits();
        if sheet.landmarks()[3].is_some() {
            click(&mut c, Action::Desk(Cmd::Target(3)), false)?;
        }
        c.advance_hits();
        click(&mut c, Action::Desk(Cmd::Zoom(1)), false)?;
        c.still(&dir.join(format!("{i}-detail.png")))?;
        click(&mut c, Action::Desk(Cmd::Name), false)?;
        c.g.chart_text("Windward Cove");
        c.still(&dir.join(format!("{i}-name.png")))?;
        click(&mut c, Action::Desk(Cmd::Confirm), false)?;
        ensure!(c.g.pane == Pane::Play && sheet.matches(&c.g.world));
        ensure!(c.g.name == "Windward Cove");
        println!(
            "Seed {seed} · {} · 4096/4096 columns match · {:?}",
            sheet.district(),
            sheet.landmarks()
        );
        prewarm(&mut c);
        c.still(&dir.join(format!("{i}-landing.png")))?;
        tap(&mut c, Escape);
        c.advance_hits();
        click(&mut c, Action::Return, false)?;
        ensure!(c.g.pane == Pane::Title);
    }
    Ok(())
}
pub fn capture(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (width, height) in [(1024, 640), (1280, 720)] {
        let mut sample = memory(width, height)?;
        tap(&mut sample, KeyCode::Enter);
        tap(&mut sample, KeyCode::KeyG);
        ensure!(sample.g.pane == Pane::Journal && sample.g.page == 0);
        prewarm(&mut sample);
        sample.still(&dir.join(format!("field-notes-{width}x{height}.png")))?;
        println!("Field notes alongside Almanac · {width} x {height}");
    }
    let mut c = memory(1920, 1080)?;
    let shot = |c: &mut Client, label: &str| -> Result<()> {
        prewarm(c);
        c.still(&dir.join(format!("{label}.png")))?;
        println!(
            "{label}: {:?} / {} / {} triangles",
            c.g.pane,
            c.g.world.realm.name(),
            c.r.triangles
        );
        Ok(())
    };
    prewarm(&mut c);
    shot(&mut c, "00-title")?;
    // Label preview only. Historical file I/O is covered by isolated fixtures.
    c.g.upgrade_from = [Some(3), Some(4)];
    c.still(&dir.join("00-title-copy-3-and-4.png"))?;
    c.g.upgrade_from = [None; 2];
    c.g.classic_slots = [Some(false), Some(true)];
    tap(&mut c, KeyL);
    ensure!(c.g.classic_menu);
    shot(&mut c, "00b-synthetic-import-preview")?;
    tap(&mut c, KeyL);
    c.g.classic_slots = [None; 2];
    click(&mut c, Action::Shelf(1), false)?;
    ensure!(c.g.shelf == 1 && !c.g.classic_menu);
    shot(&mut c, "00c-second-shelf")?;
    tap(&mut c, ArrowLeft);
    ensure!(c.g.shelf == 0);
    click(&mut c, Action::Start(false), false)?;
    ensure!(
        c.g.pane == Pane::Play && !c.g.creative,
        "Cannot enter expedition"
    );
    shot(&mut c, "01-expedition")?;
    tap(&mut c, KeyE);
    shot(&mut c, "01a-empty-kit")?;
    use crate::recipes::Command as Book;
    click(&mut c, Action::Atlas(Book::Open), false)?;
    shot(&mut c, "01a1-atlas")?;
    click(&mut c, Action::Atlas(Book::Search), false)?;
    c.g.type_query("coil");
    shot(&mut c, "01a2-search")?;
    tap(&mut c, Enter);
    click(&mut c, Action::Atlas(Book::Alternate(33)), false)?;
    shot(&mut c, "01a3-salvage")?;
    click(&mut c, Action::Atlas(Book::Pin(42)), false)?;
    shot(&mut c, "01a4-pinned")?;
    click(
        &mut c,
        Action::Atlas(Book::Follow(crate::catalogue::Kind::Green)),
        false,
    )?;
    shot(&mut c, "01a5-source")?;
    tap(&mut c, Backspace);
    tap(&mut c, KeyL);
    ensure!(c.g.pane == Pane::Pack && c.g.nav == Some(Action::Craft(42)));
    tap(&mut c, KeyE);
    shot(&mut c, "01a6-hud")?;
    tap(&mut c, KeyL);
    tap(&mut c, KeyP);
    tap(&mut c, KeyL);
    tap(&mut c, KeyE);
    ensure!(
        c.g.pack.slots.iter().all(|slot| slot.empty()),
        "Expedition should start empty"
    );
    tap(&mut c, Escape);
    tap(&mut c, Escape);
    shot(&mut c, "01b-pause")?;
    click(&mut c, Action::Return, false)?;
    tap(&mut c, KeyB);
    tap(&mut c, KeyE);
    shot(&mut c, "02-kit")?;
    click(&mut c, Action::Slot(3), true)?;
    ensure!(c.g.pack.hand.n == 6, "Split stack should hold six boards");
    click(&mut c, Action::Slot(9), false)?;
    ensure!(
        c.g.pack.slots[9].n == 6 && c.g.pack.hand.empty(),
        "Stack transfer failed"
    );
    shot(&mut c, "03-split")?;
    for k in [Tab, Enter, ArrowRight, Space] {
        tap(&mut c, k);
    }
    ensure!(
        c.g.pack.hand.n == 5 && c.g.pack.slots[10].n == 1,
        "Keyboard deposit failed"
    );
    shot(&mut c, "03a-focus")?;
    tap(&mut c, Enter);
    tap(&mut c, Tab);
    tap(&mut c, Tab);
    ensure!(
        c.g.nav == Some(Action::Craft(0)),
        "Keyboard recipe focus failed"
    );
    tap(&mut c, BracketRight);
    tap(&mut c, End);
    shot(&mut c, "03b-recipes")?;
    click(&mut c, Action::Slot(10), false)?;
    ensure!(
        c.g.nav.is_none() && c.g.pack.hand.n == 6,
        "Pointer did not regain control"
    );
    tap(&mut c, Escape);
    tap(&mut c, KeyG);
    shot(&mut c, "04-guide")?;
    tap(&mut c, Escape);
    tap(&mut c, Escape);
    shot(&mut c, "05-pause")?;
    click(&mut c, Action::Settings, false)?;
    shot(&mut c, "06-settings")?;
    tap(&mut c, Escape);
    shot(&mut c, "07-back")?;
    click(&mut c, Action::Return, false)?;
    ensure!(c.g.during_title, "Title transition failed");
    tap(&mut c, KeyB);
    tap(&mut c, KeyB);
    shot(&mut c, "08-materials")?;
    tap(&mut c, Escape);
    for (realm, name) in [
        (Realm::Hollow, "09-deep"),
        (Realm::Orchard, "10-orchard"),
        (Realm::Sound, "11-return"),
    ] {
        tap(&mut c, KeyR);
        for _ in 0..96 {
            c.update(1. / 60.);
        }
        ensure!(c.g.world.realm == realm, "Workshop travel failed");
        shot(&mut c, name)?;
    }
    ensure!(c.g.visits == 7, "Some shores were never visited");
    // All pickups below use workshop controls. The empty-pack proof instead
    // uses the separate expedition route, never the material library.
    use crate::catalogue::Kind::{Bar, Berry, Fibre, Flute, Meal, Prism, Ribbon};
    for k in [Berry, Fibre, Meal, Bar, Ribbon, Prism, Flute] {
        tap(&mut c, KeyB);
        let action = Action::Get(k);
        for _ in 0..4 {
            c.advance_hits();
            if c.journal.hits.iter().any(|h| h.1 == action) {
                break;
            }
            tap(&mut c, PageDown);
        }
        click(&mut c, action, false)?;
        ensure!(
            c.g.pack.active().kind == k && c.g.pack.valid(),
            "Workshop selection failed for {k:?}"
        );
        for _ in 0..31 {
            c.update(1. / 60.);
        }
        shot(&mut c, &format!("12-workshop-{k:?}"))?;
    }
    c.button(MouseButton::Right, true);
    c.update(1. / 60.);
    c.button(MouseButton::Right, false);
    for _ in 0..35 {
        c.update(1. / 60.);
    }
    ensure!(c.g.whistle > 12., "Song was not triggered");
    shot(&mut c, "13-workshop-note")?;
    Ok(())
}

/// Catalogue audit, intentionally separate from the empty-belt expedition.
/// Each item is found by paging through the workshop library, then selected
/// with an ordinary pointer click. Placeable entries must also survive a
/// place, re-aim, draw, and remove cycle on a single plot of land.
pub fn folio(dir: &Path) -> Result<()> {
    use crate::{
        catalogue::{Kind::Air, RECIPES},
        sim::Game,
        terrain::focus_box,
    };
    use glam::{Vec3, ivec3};
    use std::fmt::Write;
    use winit::event::MouseButton::{Left, Right};
    let mut c = memory(960, 540)?;
    std::fs::create_dir_all(dir)?;
    tap(&mut c, KeyB);
    prewarm(&mut c);
    ensure!(
        c.g.creative && c.g.pane == Pane::Play,
        "Workshop didn't start"
    );
    let plot = ivec3(0, 16, 2);
    let floor = plot - glam::IVec3::Y;
    ensure!(
        c.g.world.get(plot) == Air && c.g.world.get(floor).solid(),
        "No empty test plinth"
    );
    let mut report = String::from("index\tstack\tname\toperation\timage\n");
    let palette = Game::palette();
    let mut placed = 0;
    for (i, &k) in palette.iter().enumerate() {
        tap(&mut c, KeyB);
        for _ in 0..i / 28 {
            tap(&mut c, PageDown);
        }
        c.advance_hits();
        click(&mut c, Action::Get(k), false)?;
        c.advance_hits();
        ensure!(
            c.g.pack.valid() && c.g.pack.active().kind == k,
            "Workshop: failed to equip {k:?}"
        );
        if k.placeable() {
            c.g.player.face(floor.as_vec3() + Vec3::new(0.5, 1., 0.5));
            c.g.aim();
            ensure!(
                c.g.focus
                    .is_some_and(|h| h.p == floor && h.normal == glam::IVec3::Y),
                "Test floor not targeted"
            );
            c.button(Right, true);
            c.update(1. / 60.);
            c.button(Right, false);
            ensure!(c.g.world.get(plot) == k, "Failed to place {k:?}");
            c.g.player.face(focus_box(plot, k).0);
            c.g.aim();
            ensure!(
                c.g.focus.is_some_and(|h| h.p == plot && h.k == k),
                "Cannot retarget {k:?}"
            );
            placed += 1;
        } else {
            c.g.player.face(plot.as_vec3() + Vec3::new(0.5, 1.8, 0.5));
            c.g.aim();
        }
        for _ in 0..23 {
            c.update(1. / 60.);
        }
        let filename = format!("{:03}-{k:?}.png", i + 1);
        prewarm(&mut c);
        c.still(&dir.join(&filename))?;
        if k.placeable() {
            c.button(Left, true);
            for _ in 0..14 {
                c.update(crate::sim::STEP);
            }
            c.button(Left, false);
            ensure!(
                c.g.world.get(plot) == Air && c.g.world.get(floor).solid(),
                "Failed to remove {k:?}"
            );
        }
        writeln!(
            report,
            "{}\t{}\t{}\t{}\t{}",
            i + 1,
            c.g.pack.active().n,
            k.name(),
            if k.placeable() {
                "equip-place-focus-draw-remove"
            } else {
                "equip-draw"
            },
            filename
        )?;
    }
    std::fs::write(dir.join("workshop.tsv"), report)?;
    println!(
        "Workshop: {} entries selected and rendered; {} placement cycles, {} non-placeable items. {} recipes audited separately.",
        palette.len(),
        placed,
        palette.len() - placed,
        RECIPES.len()
    );
    drop(c);
    patterns(dir)
}
/// Every pattern uses an isolated ingredient fixture and the real inventory
/// screen. These are integration tests, not evidence that all materials were
/// gathered on the film route. No creative bypass is used in this audit.
fn patterns(dir: &Path) -> Result<()> {
    use crate::{
        catalogue::{
            Kind::{Air, Hearth, Loom},
            RECIPES,
        },
        pack::{Pack, Stack},
    };
    use glam::{Vec3, ivec3};
    use std::fmt::Write;
    let mut c = memory(1080, 620)?;
    tap(&mut c, Enter);
    prewarm(&mut c);
    ensure!(!c.g.creative && c.g.pane == Pane::Play);
    let funded = |i: usize| {
        let mut p = Pack::blank();
        for &(kind, count) in RECIPES[i].parts {
            assert!(p.add(Stack::new(kind, count)).empty());
        }
        p
    };
    let turn_to = |c: &mut Client, i: usize| -> Result<()> {
        tap(c, KeyE);
        tap(c, KeyT);
        for _ in 0..i / 6 {
            tap(c, PageDown);
        }
        c.advance_hits();
        ensure!(
            c.g.pane == Pane::Pack && c.g.page == i / 6,
            "Wrong pattern page for {i}"
        );
        Ok(())
    };
    let mut absent = 0;
    for (i, p) in RECIPES.iter().enumerate() {
        if p.near == Air {
            continue;
        }
        c.g.pack = funded(i);
        let before = c.g.pack.slots.clone();
        turn_to(&mut c, i)?;
        ensure!(!c.g.station(p.near) && !c.g.pattern_label(i).0);
        click(&mut c, Action::Craft(i), false)?;
        ensure!(
            c.g.pack.slots == before && c.g.fires.is_empty(),
            "Missing station charged pattern {i}"
        );
        tap(&mut c, KeyE);
        absent += 1;
    }
    // Place both fixtures by targeting their physical supports.
    for (k, x) in [(Hearth, 0), (Loom, 1)] {
        let at = ivec3(x, 16, 2);
        ensure!(c.g.world.get(at) == Air, "Occupied station site {at:?}");
        c.g.pack = Pack::blank();
        c.g.pack.add(Stack::new(k, 1));
        c.g.player.face(at.as_vec3() + Vec3::new(0.5, -0.005, 0.5));
        c.g.aim();
        c.advance_hits();
        c.button(MouseButton::Right, true);
        c.update(1. / 60.);
        c.button(MouseButton::Right, false);
        ensure!(
            c.g.world.get(at) == k && c.g.station(k),
            "Could not place {k:?}"
        );
    }
    prewarm(&mut c);
    let mut firing = 0;
    let mut log="pattern\tproduct\tunits\tstation\tinputs\tunfunded_rejected\tmissing_station_rejected\tdelivery\timage\n".to_owned();
    for (i, p) in RECIPES.iter().enumerate() {
        c.g.pack = Pack::blank();
        turn_to(&mut c, i)?;
        click(&mut c, Action::Craft(i), false)?;
        ensure!(
            c.g.fires.is_empty() && c.g.pack.slots.iter().all(|s| s.empty()),
            "Unfunded pattern {i}"
        );
        c.g.pack = funded(i);
        c.advance_hits();
        ensure!(c.g.pattern_label(i).0, "Not offered funded pattern {i}");
        click(&mut c, Action::Craft(i), false)?;
        ensure!(
            p.parts.iter().all(|&(k, _)| c.g.pack.count(k) == 0),
            "Input residue {i}"
        );
        let mode = if p.near == Hearth {
            let (_, fire) = c.g.local_firing().context("No batch")?;
            ensure!(fire.recipe == Some(i as u16) && fire.stock == Stack::new(p.product, p.count));
            ensure!(c.g.pack.count(p.product) == 0, "Immediate grant for {i}");
            for _ in 0..10 {
                c.update(1. / 30.);
            }
            ensure!(
                fire.left == c.g.local_firing().context("Batch ran in menu")?.1.left,
                "Paused kiln advanced"
            );
            firing += 1;
            "fired"
        } else {
            "instant"
        };
        let filename = format!("pattern-{:02}-{:?}.png", i + 1, p.product);
        c.still(&dir.join(&filename))?;
        tap(&mut c, KeyE);
        for _ in 0..230 {
            if c.g.fires.is_empty() {
                break;
            }
            c.update(1. / 30.);
        }
        ensure!(
            c.g.fires.is_empty()
                && c.g.pack.count(p.product) == p.count
                && c.g.pack.valid()
                && c.g.pack.hand.empty(),
            "Bad result {i}"
        );
        let inputs = p
            .parts
            .iter()
            .map(|(k, n)| format!("{n} {}", k.name()))
            .collect::<Vec<_>>()
            .join("; ");
        writeln!(
            log,
            "{}\t{}\t{}\t{}\t{}\tyes\t{}\t{}\t{}",
            i + 1,
            p.product.name(),
            p.count,
            if p.near == Air { "-" } else { p.near.name() },
            inputs,
            if p.near == Air { "n/a" } else { "yes" },
            mode,
            filename
        )?;
    }
    std::fs::write(dir.join("patterns.tsv"), log)?;
    println!(
        "Ingredient fixtures: {} patterns via pointer, {} unfunded rejections, {absent} missing-station rejections, {firing} timed firings. No workshop bypass.",
        RECIPES.len(),
        RECIPES.len()
    );
    Ok(())
}

/// Shared input for the live traverse and the two fixed-camera handoff controls.
pub(super) fn traverse_step(c: &mut Client, tick: usize) -> Result<()> {
    match tick {
        0 => tap(c, KeyB),
        1 => {
            if !c.g.player.flying {
                tap(c, KeyV);
            }
            c.physical_key(Space, true);
        }
        360 => {
            c.physical_key(Space, false);
            c.physical_key(ControlLeft, true);
            c.physical_key(KeyW, true);
            c.g.look(0., 260.);
            ensure!(
                c.g.player.p.y > 63.,
                "Insufficient clearance: {:?}",
                c.g.player.p
            );
        }
        780..=879 => c.g.look(5.5, 0.),
        1280..=1379 => c.g.look(-4.75, 0.),
        1560 => {
            c.physical_key(KeyW, false);
            c.physical_key(ControlLeft, false);
        }
        _ => {}
    }
    c.update(1. / 60.);
    Ok(())
}

/// A traversal benchmark for actual live terrain work. No end-to-end loader
/// wait, camera reposition or prewarm. The GPU fence separates this from the
/// foreground display, and the controlled 60 Hz simulation is not an FPS claim.
pub fn traverse(dir: &Path) -> Result<()> {
    use std::fmt::Write as _;
    let mut c = memory(1920, 1080)?;
    let t = c.r.picture();
    let view = t.create_view(&Default::default());
    std::fs::create_dir_all(dir)?;
    let mut report = String::from(
        "tick\tupdate_ms\tencode_ms\twait_ms\ttotal_ms\tx\ty\tz\tresident\tdirty\tseams\n",
    );
    let mut totals: Vec<[f64; 4]> = Vec::new();
    let mut walked = 0.0;
    let mut seams = 0;
    let mut peak = 0;
    let mut committed = 0usize;
    let mut last = c.g.world.center;
    let mut previous = c.g.player.p;
    let limit = (c.g.prefs.radius + 2).pow(2);
    let count = (0..=2 * limit.isqrt())
        .flat_map(|x| (0..=2 * limit.isqrt()).map(move |z| (x - limit.isqrt(), z - limit.isqrt())))
        .filter(|(x, z)| x * x + z * z <= limit)
        .count();
    for tick in 0..1710 {
        let start = Instant::now();
        traverse_step(&mut c, tick)?;
        let updated = Instant::now();
        c.draw(&view);
        let sent = Instant::now();
        c.r.wait()?;
        let done = Instant::now();
        let ms = [updated - start, sent - updated, done - sent, done - start]
            .map(|d| d.as_secs_f64() * 1000.);
        let w = &c.g.world;
        let pos = c.g.player.p;
        walked += crate::pilotage::planar(pos - previous).length();
        previous = pos;
        if w.center != last {
            seams += 1;
            last = w.center
        }
        let resident = w.chunks.len();
        ensure!(
            resident <= count && w.chunks.contains_key(&w.center),
            "Outside residency budget at {tick}: {resident}/{count}"
        );
        peak = peak.max(resident);
        committed = committed.max(w.changes[0].len());
        writeln!(
            report,
            "{tick}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.3}\t{:.3}\t{:.3}\t{resident}\t{}\t{seams}",
            ms[0],
            ms[1],
            ms[2],
            ms[3],
            pos.x,
            pos.y,
            pos.z,
            w.dirty.len() + c.r.pending_meshes()
        )?;
        totals.push(ms);
        if matches!(tick, 0 | 41 | 548 | 1427 | 1709) {
            let frame = c.r.pixels(&t)?;
            crate::render::png(
                &dir.join(format!("flight-{tick:04}.png")),
                1920,
                1080,
                &frame,
            )?;
        }
    }
    let mut summary = String::from(
        "1920x1080, workshop flight, no prewarming, GPU fenced, 60 Hz simulated ticks. No vsync, presentation or real mouse.\n",
    );
    writeln!(
        summary,
        "Distance {:.1} m; {seams} chunk transitions; peak {peak}/{count} loaded; final resident {} dirty {}; committed edits {committed}.",
        walked,
        c.g.world.chunks.len(),
        c.g.world.dirty.len() + c.r.pending_meshes()
    )?;
    for (name, range) in [
        ("First frame", 0..1),
        ("Ascent", 1..360),
        ("Cross-country", 360..1560),
        ("Settle", 1560..1710),
    ] {
        let sampled = &totals[range.clone()];
        let percentile = |col: usize, q: f64| {
            let mut rows: Vec<_> = sampled.iter().map(|s| s[col]).collect();
            rows.sort_by(f64::total_cmp);
            rows[(q * rows.len() as f64).ceil() as usize - 1]
        };
        let misses = sampled.iter().filter(|s| s[3] > 1000. / 60.).count();
        writeln!(
            summary,
            "{name}: {} samples; total median {:.2} ms / p95 {:.2} / p99 {:.2} / worst {:.2}; update+input p95 {:.2}, draw/submit p95 {:.2}, wait p95 {:.2}; {misses} above 16.67 ms.",
            sampled.len(),
            percentile(3, 0.5),
            percentile(3, 0.95),
            percentile(3, 0.99),
            percentile(3, 1.),
            percentile(0, 0.95),
            percentile(1, 0.95),
            percentile(2, 0.95)
        )?;
    }
    print!("{summary}");
    std::fs::write(dir.join("frames.tsv"), report)?;
    std::fs::write(dir.join("summary.txt"), summary)?;
    ensure!(
        walked > 420.
            && seams >= 25
            && committed == 0
            && c.g.world.dirty.is_empty()
            && c.r.pending_meshes() == 0,
        "Flight or settlement did not complete"
    );
    Ok(())
}

pub fn bench() -> Result<()> {
    let mut c = memory(1920, 1080)?;
    let begin = Instant::now();
    tap(&mut c, Enter);
    prewarm(&mut c);
    let t = c.r.picture();
    let view = t.create_view(&Default::default());
    c.draw(&view);
    c.r.wait()?;
    println!(
        "Cold expedition + full world + GPU mesh + first draw {:.2} ms; {} chunks",
        begin.elapsed().as_secs_f64() * 1000.,
        c.g.world.chunks.len()
    );
    println!(
        "Offscreen, present and vsync excluded; 24 warm-up and 180 measured frames per preset. Device idle fence after each draw."
    );
    for quality in [2, 0, 1, 3] {
        c.g.prefs.quality = quality;
        let mut ms = vec![];
        let mut tris = 0usize;
        for i in 0..204 {
            let started = Instant::now();
            let phase = (i as f32 - 24.) / 180. * std::f32::consts::TAU;
            c.g.player.yaw = phase.sin() * 0.43 - 0.108;
            c.update(1. / 60.);
            c.draw(&view);
            c.r.wait()?;
            if i >= 24 {
                ms.push(started.elapsed().as_secs_f64() * 1000.);
                tris += c.r.triangles;
            }
        }
        ms.sort_by(f64::total_cmp);
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        println!(
            "Preset {quality}: mean {mean:.2} ms / median {:.2} / p95 {:.2} / p99 {:.2} / {:.1} frame-equivalents per second / {} terrain triangles avg",
            ms[89],
            ms[170],
            ms[178],
            1000. / mean,
            tris / ms.len()
        );
    }
    Ok(())
}
