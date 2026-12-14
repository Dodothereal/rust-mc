//! Synthetic old charts exercise the real writer. No host's gameplay shelf is
//! discovered or modified. The legacy f32 field remains part of the v16 record.
use super::*;
use crate::{proof, sim::STEP};
use std::fs;
use winit::keyboard::KeyCode::*;

struct Desk(PathBuf);
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn setup(age: f32) -> Result<(Desk, PathBuf)> {
    let owned = Desk(save::fixture("interval")?);
    let home = owned.0.join("Cairncurrent");
    fs::create_dir(&home)?;
    let mut g = Game::new(SEED, false);
    g.played = age;
    g.time = age;
    g.prefs.radius = 6;
    save::write(&home, &mut g)?;
    Ok((owned, home))
}
fn reopen(home: &Path) -> Result<Game> {
    let mut g = Game::new(SEED, false);
    save::start(home, &mut g, false)?;
    assert_eq!(g.pane, Pane::Play);
    assert_eq!(g.save_steps, 0);
    Ok(g)
}

#[test]
fn active_interval_is_independent_of_absolute_chart_age() -> Result<()> {
    for age in [0., 32768.25, 131072., 262143.75, 262144.] {
        let (_desk, home) = setup(age)?;
        let mut g = reopen(&home)?;
        assert_eq!((g.played, g.time, g.last_save), (age, age, age));
        let before = fs::read(save::file(&home, false))?;
        g.press(Digit3, true);
        g.press(Digit3, false);
        for _ in 1..4200 {
            g.tick(STEP);
            assert!(!g.pending_save);
        }
        g.open(Pane::Pause);
        for _ in 0..600 {
            g.tick(0.125);
        }
        assert_eq!(g.save_steps, 4199);
        assert!(!g.pending_save);
        g.open(Pane::Play);
        g.tick(STEP);
        assert!(g.pending_save, "age {age}");
        assert_eq!(g.save_steps, 4200);
        g.pending_save = false;
        save::write(&home, &mut g)?;
        assert_ne!(before, fs::read(save::file(&home, false))?);
        assert_eq!(g.save_steps, 0);
        let h = reopen(&home)?;
        assert_eq!(h.pack.selected, 2);
        assert_eq!(h.played, g.played);
        for _ in 0..840 {
            g.tick(STEP);
        }
        assert_eq!(g.save_steps, 840);
        assert!((g.played - age - 42.).abs() < 0.018, "{age}: {}", g.played);
        assert_eq!(g.time, g.played);
        assert!(!g.pending_save);
    }
    Ok(())
}

fn tap(c: &mut Client, k: KeyCode) {
    c.physical_key(k, true);
    c.physical_key(k, false);
}
fn advance(c: &mut Client, n: usize) {
    for _ in 0..n {
        c.update(STEP);
    }
}

#[test]
#[ignore = "real hidden journal, synthetic shelves, no player files or window"]
fn old_chart_autosave_manual_and_close_use_one_active_interval() -> Result<()> {
    for age in [0., 262143.75, 262144.] {
        let (_desk, home) = setup(age)?;
        let path = save::file(&home, false);
        let before = fs::read(&path)?;
        let c = &mut proof::memory_at(600, 350, Some(home.clone()))?;
        c.advance_hits();
        tap(c, Enter);
        advance(c, 4);
        assert_eq!(c.g.pane, Pane::Play);
        assert_eq!(before, fs::read(&path)?);
        let initial = c.g.clock;
        tap(c, Digit3);
        advance(c, 5040);
        let periodic = fs::read(&path)?;
        assert_ne!(before, periodic);
        let reloaded = reopen(&home)?;
        assert_eq!(reloaded.pack.selected, 2);
        assert!(c.g.clock > initial + 0.03);
        assert!((c.g.played - age - 42.).abs() < 0.06);
        assert!((reloaded.played - age - 35.).abs() < 0.02);
        assert!((840..=844).contains(&c.g.save_steps));
        eprintln!(
            "age={age} slot=3 old={age} now={} periodic={} next_elapsed={}",
            c.g.played, reloaded.played, c.g.save_steps
        );
        let remaining = 4199 - usize::from(c.g.save_steps);
        advance(c, remaining);
        assert_eq!(periodic, fs::read(&path)?);
        tap(c, Digit4);
        tap(c, F5);
        advance(c, 1);
        assert_eq!(c.g.save_steps, 0);
        let manual = fs::read(&path)?;
        assert_ne!(manual, periodic);
        assert_eq!(reopen(&home)?.pack.selected, 3);
        tap(c, Digit5);
        advance(c, 8);
        assert_eq!(manual, fs::read(&path)?, "duplicate post-F5 write");
        assert_eq!(c.g.save_steps, 8);
        assert!(c.finish());
        assert_eq!(reopen(&home)?.pack.selected, 4);
        let closed = fs::read(&path)?;
        assert!(c.finish());
        assert_eq!(closed, fs::read(&path)?);
    }
    Ok(())
}
