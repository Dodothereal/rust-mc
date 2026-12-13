//! Repeatable anti-crush incident. The platform and timer are deliberately a
//! fixture; movement, collisions, both saves, camera and draw are the real game.
//! This is separate from the no-grant continuous expedition.
use crate::{
    audio::Track,
    catalogue::Kind::*,
    proof::{memory, prewarm},
    render, save,
    sim::{Game, Pane, STEP, blocked},
    terrain::SEED,
};
use anyhow::{Result, ensure};
use glam::{IVec3, Vec3, ivec3, vec3};
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use winit::keyboard::KeyCode::{KeyS, KeyW};

const LOW: IVec3 = ivec3(5, 43, 27);
const HIGH: IVec3 = ivec3(5, 44, 27);
const END: Vec3 = vec3(5.714438, 42.9999, 26.706);
fn setup() -> Game {
    let mut g = Game::new(SEED, false);
    g.world.fill(5);
    for x in -2..=10 {
        for z in 14..=32 {
            g.world.edit(ivec3(x, 42, z), Boards);
        }
    }
    let rotor = ivec3(6, 42, 27);
    for (p, k) in [
        (LOW - IVec3::Y, Coil),
        (rotor, Rotor),
        (LOW, Iris),
        (HIGH, Iris),
    ] {
        g.world.edit(p, k);
    }
    g.configure(rotor, Rotor);
    g.configure(rotor, Rotor);
    g.player.p = vec3(0.5, 43.001, 16.5);
    g.look(1207.5, 0.);
    g.press(KeyW, true);
    g.intro = 0.;
    g.arrivals = 0.;
    g.tip("Lift trial   /   Walk forward");
    g
}
fn check(g: &Game, step: u32) -> Result<()> {
    ensure!(
        g.pane == Pane::Play && g.player.health == 20. && !blocked(&g.world, g.player.p),
        "Blocked or lost at tick {step}: {:?} / {:?} / {}",
        g.player.p,
        g.pane,
        g.player.health
    );
    if (479..=510).contains(&step) {
        ensure!(
            (g.player.p - END).abs().max_element() < 0.00001
                && g.player.touches(LOW)
                && g.player.touches(HIGH)
                && g.world.get(LOW) == IrisOpen
                && g.world.get(HIGH) == IrisOpen,
            "Reached a different edge or lift shut through body at {step}: {:?}",
            g.player.p
        );
    }
    if step == 720 {
        ensure!(
            g.player.p.z < 24.0
                && !g.player.touches(LOW)
                && !g.player.touches(HIGH)
                && g.world.get(LOW) == Iris
                && g.world.get(HIGH) == Iris,
            "Did not leave and reseal"
        );
    }
    Ok(())
}
fn after_tick(g: &mut Game, step: u32, folder: &Path) -> Result<()> {
    match step {
        314 => {
            g.press(KeyW, false);
            g.tip("W released   /   Wait for the clock to switch off");
        }
        480 => {
            ensure!(
                !g.choir.live.contains_key(&[5, 42, 27]),
                "The clock is still on"
            );
            save::write(folder, g)?;
            save::start(folder, g, false)?;
            check(g, step)?;
            g.tip("Reloaded at the edge   /   20 health");
        }
        510 => g.press(KeyS, true),
        620 => {
            g.press(KeyS, false);
            g.tip("Clear of the lift   /   Both leaves closed");
        }
        720 => {
            save::write(folder, g)?;
            save::start(folder, g, false)?;
            check(g, step)?;
        }
        _ => {}
    }
    Ok(())
}
fn log(g: &Game, step: u32, when: &str, out: &mut String) {
    let p = g.player.p;
    let msg = format!(
        "{step:03} {when:8}  {:?}  sole {:?}   leaves {:?} / {:?}   touches {} / {}   blocked {}   health {}",
        g.pane,
        p,
        g.world.get(LOW),
        g.world.get(HIGH),
        g.player.touches(LOW),
        g.player.touches(HIGH),
        blocked(&g.world, p),
        g.player.health
    );
    eprintln!("{msg}");
    out.push_str(&msg);
    out.push('\n');
}
pub fn proof(folder: &Path, film: bool) -> Result<()> {
    ensure!(
        !film || !io::stdout().is_terminal(),
        "Pipe raw frames to the film encoder"
    );
    std::fs::create_dir_all(folder)?;
    let disk = folder.join("sample");
    std::fs::create_dir(&disk)?;
    let mut c = memory(1280, 720)?;
    c.g = setup();
    prewarm(&mut c);
    let mut soundtrack = Track::default();
    let mut receipt = String::new();
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    let mut pipe = io::stdout().lock();
    for t in 1..=720 {
        c.update(STEP);
        check(&c.g, t)?;
        if matches!(t, 314 | 479 | 480 | 510 | 540 | 620 | 720) {
            log(&c.g, t, "tick", &mut receipt);
        }
        after_tick(&mut c.g, t, &disk)?;
        if matches!(t, 480 | 720) {
            prewarm(&mut c);
            log(&c.g, t, "reloaded", &mut receipt);
        }
        if t % 4 == 0 {
            soundtrack.frame(&c.g, 30);
            c.draw(&view);
            let still = matches!(
                t,
                12 | 68 | 220 | 316 | 476 | 480 | 496 | 520 | 568 | 620 | 704 | 720
            );
            if film || still {
                let rgba = c.r.pixels(&target)?;
                if film {
                    pipe.write_all(&rgba)?;
                }
                if still {
                    render::png(&folder.join(format!("{t:03}.png")), 1280, 720, &rgba)?;
                }
            }
        }
    }
    pipe.flush()?;
    c.r.wait()?;
    std::fs::write(folder.join("controls.txt"), receipt)?;
    soundtrack.write(&folder.join("score.wav"))?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fifth_writer_head_contact_survives_both_sides_of_the_falling_edge() -> Result<()> {
        // A hovering workshop makes the Y rounding case reproducible over a
        // real power cycle. Only the LOWER leaf touches the avatar's head.
        let low = ivec3(-31, 43, -31);
        let high = low + IVec3::Y;
        let pos = vec3(-30.5, 41.2301, -30.5);
        let before: &[u8] = include_bytes!("../tests/fixtures/p5-ceiling-before.json");
        let after: &[u8] = include_bytes!("../tests/fixtures/p5-ceiling-after.json");
        for (name, data) in [("before", before), ("after", after)] {
            let dir = Path::new("target").join(format!("lift-y-{name}-{}", std::process::id()));
            let saved = dir.join("charts-v5/workshop.json");
            std::fs::create_dir_all(saved.parent().unwrap())?;
            std::fs::write(&saved, data)?;
            let mut g = Game::new(SEED, true);
            save::start(&dir, &mut g, true)?;
            let cargo = g.pack.slots.clone();
            for _ in 0..60 {
                assert_eq!(g.pane, Pane::Play);
                assert_eq!(g.player.p, pos);
                assert_eq!(g.player.health, 20.);
                assert!(g.player.touches(low) && !g.player.touches(high));
                assert_eq!((g.world.get(low), g.world.get(high)), (IrisOpen, IrisOpen));
                assert!(!blocked(&g.world, g.player.p));
                g.tick(STEP);
            }
            assert_eq!(std::fs::read(&saved)?, data);
            // Descend under control. The timer is still in its off half, so
            // the two linked leaves must close together once the head clears.
            use winit::keyboard::KeyCode::ShiftLeft;
            g.press(ShiftLeft, true);
            for _ in 0..24 {
                g.tick(STEP);
                assert!(!blocked(&g.world, g.player.p));
            }
            g.press(ShiftLeft, false);
            assert!(g.player.p.y < pos.y - 0.3);
            assert_eq!((g.world.get(low), g.world.get(high)), (Iris, Iris));
            let out = g.player.p;
            save::write(&dir, &mut g)?;
            let mut again = Game::new(0, true);
            save::start(&dir, &mut again, true)?;
            assert_eq!(again.pane, Pane::Play);
            assert_eq!(again.player.p, out);
            assert_eq!(again.pack.slots, cargo);
            assert_eq!(again.player.health, 20.);
            assert_eq!((again.world.get(low), again.world.get(high)), (Iris, Iris));
            std::fs::remove_dir_all(dir)?;
        }
        Ok(())
    }
    #[test]
    fn genuine_obstructions_and_no_health_are_not_recovered() -> Result<()> {
        for (name, low, high, hp) in [
            ("timber", Boards, Boards, 20.),
            ("mixed", Iris, Boards, 20.),
            ("lost-open", IrisOpen, IrisOpen, 0.),
            ("lost-shut", Iris, Iris, 0.),
        ] {
            let dir = Path::new("target").join(format!("lift-no-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir)?;
            let mut g = Game::new(SEED, false);
            g.player.p = vec3(5.5, 43.001, 27.5);
            g.player.health = hp;
            g.world.edit(LOW, low);
            g.world.edit(HIGH, high);
            save::write(&dir, &mut g)?;
            let mut loaded = Game::new(0, false);
            save::start(&dir, &mut loaded, false)?;
            assert_eq!(loaded.pane, Pane::Lost);
            assert_eq!(loaded.player.health, hp);
            assert_eq!(loaded.player.p, g.player.p);
            assert_eq!((loaded.world.get(LOW), loaded.world.get(HIGH)), (low, high));
            std::fs::remove_dir_all(dir)?;
        }
        Ok(())
    }
    #[test]
    fn real_approach_to_the_f32_edge_wait_disk_continue_and_leave() -> Result<()> {
        let dir = Path::new("target").join(format!("lift-release-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let mut g = setup();
        for t in 1..=720 {
            g.tick(STEP);
            check(&g, t)?;
            after_tick(&mut g, t, &dir)?;
        }
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn stranded_fifth_writer_lands_in_play_and_exits_at_full_health() -> Result<()> {
        let data = include_bytes!("../tests/fixtures/p5-doorway.json");
        let dir = Path::new("target").join(format!("lift-fifth-{}", std::process::id()));
        let slot = dir.join("charts-v5/expedition.json");
        std::fs::create_dir_all(slot.parent().unwrap())?;
        std::fs::write(&slot, data)?;
        let mut g = Game::new(SEED, false);
        save::start(&dir, &mut g, false)?;
        check(&g, 480)?;
        assert_eq!(std::fs::read(&slot)?, data);
        for t in 481..=720 {
            g.tick(STEP);
            check(&g, t)?;
            after_tick(&mut g, t, &dir)?;
        }
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
