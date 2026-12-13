//! A level, marked track, photographed without cuts. Species, camera and the
//! scheduled edge changes are fixed here; the actual joints, light, terrain,
//! support interval and centre travel are all derived by the game. This is
//! not a gameplay replay or a simulation/graphics throughput measurement.
use super::{Crossing, Flagbuck, Game, Resident, STEP, Wilds};
use crate::{
    catalogue::Kind::{Air, Boards, Limestone, Slate},
    mesh::Geometry,
    proof::{memory, prewarm},
    puppet, render,
    terrain::SEED,
};
use anyhow::Result;
use glam::{IVec3, Vec3, ivec3, vec3};
use std::{io::Write, path::PathBuf};
const FRAMES: usize = 240;
const LIP: f32 = 38.;
const TOL: f32 = 0.00002;

fn lane() -> Game {
    let mut g = Game::new(SEED, false);
    g.intro = 0.;
    g.world.epoch = 211;
    g.arrivals = 0.;
    g.prefs.radius = 6;
    g.world.set_radius(6);
    g.prefs.quality = 2;
    g.prefs.fov = 36;
    g.map_off = true;
    g.fauna.clear();
    g.drops.clear();
    g.wilds = Wilds::default();
    g.clock = 0.56;
    g.time = 0.;
    for x in -7..=13 {
        for z in -2..=10 {
            let k = match z {
                4 => Limestone,
                3 | 5 if x % 2 == 0 => Boards,
                _ => Slate,
            };
            g.world.edit(ivec3(x, 37, z), k);
            for y in 38..=42 {
                g.world.edit(ivec3(x, y, z), Air);
            }
        }
    }
    // The test camera sits in a one-step recess, just above the runway.
    g.world.edit(ivec3(3, 37, 8), Air);
    g.player.p = vec3(3., 37.001, 8.52);
    g.world.stream(g.player.p);
    g.player.face(vec3(3., 38.573, 4.5));
    g.aim();
    let mut r = Resident::start(ivec3(1, 38, 4), Flagbuck, 69);
    r.yaw = std::f32::consts::FRAC_PI_2;
    r.pause = 0;
    r.tick = 0;
    g.wilds.shores[g.world.realm as usize] = vec![r];
    g
}
fn tick(g: &mut Game, i: usize) -> Vec3 {
    let r = &mut g.wilds.shores[g.world.realm as usize][0];
    if (12..228).contains(&i) {
        if r.edge.is_none() {
            r.pause = 0;
            r.edge = Some(Crossing {
                to: (r.tile() + IVec3::X).to_array(),
                tick: 0,
                haste: false,
            });
        }
        r.step_edge()
    }
    r.tick += 1;
    g.time += STEP;
    r.at(Vec3::ZERO)
}
#[derive(Default)]
struct Contact {
    prev: [Option<Vec3>; 4],
    rests: usize,
    longest: f32,
    miss: usize,
    low: f32,
    high: f32,
}
impl Contact {
    fn sample(&mut self, g: &Game, at: Vec3, out: &mut Geometry) -> (f32, [Option<Vec3>; 4]) {
        puppet::world(out, g);
        let mut min_y = f32::INFINITY;
        let mut feet = [None; 4];
        let origin = g.view().origin;
        for face in out.vertices.as_chunks::<4>().0 {
            let mut center = Vec3::ZERO;
            let mut full = true;
            for v in face {
                let p = Vec3::from(v.coordinates()) + origin;
                if (p.z - 4.5).abs() > 0.51 || (p.x - at.x).abs() > 0.79 || p.y < LIP - 0.42 {
                    full = false;
                    continue;
                }
                let y = p.y - LIP;
                // Exclude the material-matched shadow at +.0025.
                if (y - 0.0025).abs() > TOL {
                    min_y = min_y.min(y);
                }
                full &= y.abs() <= TOL;
                center += p * 0.25;
            }
            if full {
                let index = usize::from(center.x > at.x) * 2 + usize::from(center.z > at.z);
                assert!(feet[index].replace(center).is_none());
                if let Some(last) = self.prev[index] {
                    self.longest = self.longest.max(last.distance(center));
                    self.rests += 1;
                }
            }
        }
        assert!(min_y.is_finite());
        self.low = self.low.min(min_y);
        self.high = self.high.max(min_y);
        self.miss += usize::from(feet.iter().flatten().count() < 2);
        self.prev = feet;
        (min_y, feet)
    }
    fn check(&self) {
        eprintln!(
            "{} ticks: {} without two grounded feet, {} stance pairs, max shift {:.9}m, lowest sole range {:.9}..{:.9}m",
            FRAMES, self.miss, self.rests, self.longest, self.low, self.high
        );
        assert!(self.rests >= 440 && self.longest < TOL && self.miss == 0);
        assert!(self.low >= -TOL && self.high <= TOL)
    }
}
#[test]
fn planted_mesh_reaches_the_floor_without_skating() {
    let mut track = lane();
    let mut out = Geometry::default();
    let mut study = Contact::default();
    for i in 0..FRAMES {
        let at = tick(&mut track, i);
        study.sample(&track, at, &mut out);
    }
    study.check();
}
#[test]
#[ignore = "offscreen 60Hz side profile from the real rig"]
fn straight_walk() -> Result<()> {
    let Some(destination) = std::env::var_os("CAIRNCURRENT_GAIT") else {
        return Ok(());
    };
    let dir = PathBuf::from(destination);
    std::fs::create_dir(&dir)?;
    let mut c = memory(1280, 720)?;
    c.g = lane();
    prewarm(&mut c);
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    let mut poses = std::fs::File::create_new(dir.join("poses.tsv"))?;
    let mut support = std::fs::File::create_new(dir.join("contact.tsv"))?;
    let mut raw = std::io::BufWriter::new(std::fs::File::create_new(dir.join("gait.rgba"))?);
    let mut study = Contact::default();
    let mut out = Geometry::default();
    writeln!(poses, "tick\tcamera\tcenter\ttime")?;
    writeln!(support, "tick\tlowest_sole\tgrounded\tfeet")?;
    for i in 0..FRAMES {
        let current = tick(&mut c.g, i);
        writeln!(
            poses,
            "{i}\t{:?}\t{current:?}\t{}",
            c.g.player.eye(),
            c.g.time
        )?;
        let (lowest, feet) = study.sample(&c.g, current, &mut out);
        writeln!(
            support,
            "{i}\t{lowest}\t{}\t{feet:?}",
            feet.iter().flatten().count()
        )?;
        if i % 2 == 0 {
            c.draw(&view);
            let pixels = c.r.pixels(&target)?;
            raw.write_all(&pixels)?;
            if i % 8 == 0 || i == FRAMES - 2 {
                render::png(&dir.join(format!("step-{i:03}.png")), 1280, 720, &pixels)?;
            }
        }
    }
    raw.flush()?;
    if std::env::var_os("CAIRNCURRENT_COMPARE_REF").is_none() {
        study.check();
    }
    Ok(())
}
