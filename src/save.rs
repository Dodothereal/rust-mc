//! Atomic single-player snapshots. Validate before mutating a live world.
//! Saves are separate between Expedition and Workshop; opening the main
//! menu never creates, deletes, or resets a player's data.
use crate::{
    catalogue::Kind::{self, *},
    pack::{LOCKER, Pack, Stack},
    sim::{Drop, Game, Pane, Player, Settings},
    terrain::*,
    world::World,
};
use anyhow::{Context, Result, ensure};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
fn default_volume() -> u8 {
    Settings::default().volume
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Loose {
    // v0.1.0-playtest.1 saved (position, stack) without velocity or age.
    Live {
        pos: [f32; 3],
        #[serde(default)]
        carry: [f32; 3],
        vel: [f32; 3],
        stack: Stack,
        age: f32,
    },
    Legacy([f32; 3], Stack),
}
impl Loose {
    fn gather(d: &Drop) -> Self {
        Self::Live {
            pos: d.pos.to_array(),
            carry: d.carry.to_array(),
            vel: d.vel.to_array(),
            stack: d.stack,
            age: d.age,
        }
    }
    fn restore(&self) -> Drop {
        let (p, c, v, s, t) = match self {
            Self::Live {
                pos,
                carry,
                vel,
                stack,
                age,
            } => (*pos, *carry, *vel, *stack, *age),
            Self::Legacy(pos, stack) => (*pos, [0.; 3], [0.; 3], *stack, 0.),
        };
        Drop {
            pos: Vec3::from_array(p),
            carry: Vec3::from_array(c),
            vel: Vec3::from_array(v),
            stack: s,
            age: t,
        }
    }
    fn valid(&self) -> bool {
        let d = self.restore();
        d.stack.valid()
            && !d.stack.empty()
            && crate::meridian::valid_tail(d.pos, d.carry)
            && d.vel.is_finite()
            && d.vel.abs().max_element() < 10_000.
            && (-2.0..=360.0).contains(&d.age)
    }
}
/// The first standalone release owns a new namespace. The format marker
/// disambiguates it from development charts; it is not authentication.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Format {
    #[serde(rename = "cairncurrent/voyage")]
    Voyage,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    revision: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<Format>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    edition: Option<Edition>,
    seed: u32,
    realm: Realm,
    creative: bool,
    visited: u8,
    at: [f32; 3],
    #[serde(default)]
    carry: [f32; 3],
    yaw: f32,
    pitch: f32,
    health: f32,
    food: f32,
    flying: bool,
    pack: Pack,
    clock: f32,
    played: f32,
    solved: bool,
    #[serde(default)]
    log: crate::pilotage::Logbook,
    #[serde(default)]
    bearings: crate::soundings::Bearings,
    edits: [Vec<([i32; 3], Kind)>; 3],
    #[serde(default, skip_serializing_if = "crate::world::swash::Currents::empty")]
    currents: crate::world::swash::Currents,
    coffers: Vec<([i32; 4], Vec<Stack>)>,
    #[serde(default)]
    jobs: Vec<(crate::tending::Site, crate::tending::Firing)>,
    #[serde(default)]
    garden: Vec<(crate::tending::Site, u16)>,
    #[serde(default)]
    growth_clock: f32,
    #[serde(default)]
    choir: crate::choir::Archive,
    #[serde(default)]
    recipe_pin: Option<u16>,
    #[serde(default)]
    post: Option<crate::leaf::Post>,
    #[serde(default, skip_serializing_if = "crate::wilds::Wilds::empty")]
    wilds: crate::wilds::Wilds,
    #[serde(default)]
    joinery: Vec<crate::reel::Span>,
    #[serde(default)]
    berth: Option<crate::sim::first_light::Berth>,
    loose: Vec<Loose>,
    #[serde(default)]
    away: [Vec<Loose>; 3],
    quality: u8,
    radius: i32,
    fov: i32,
    sensitivity: i32,
    weather: bool,
    #[serde(default)]
    hints: bool,
    #[serde(default = "default_volume")]
    volume: u8,
}
impl Snapshot {
    #[cfg(test)]
    fn narrow_for_legacy_test(&mut self) {
        self.format = None;
        fn shrink(slots: &mut Vec<Stack>) {
            for end in (1..=slots.len() / 9).rev() {
                assert!(slots.remove(end * 9 - 1).empty());
            }
        }
        shrink(&mut self.pack.slots);
        for (_, v) in &mut self.coffers {
            shrink(v);
        }
    }
    fn is_classic(&self) -> bool {
        self.revision == 1 || self.edition == Some(Edition::Early)
    }
    fn gather(g: &Game) -> Self {
        Self {
            revision: SCHEMA,
            format: Some(Format::Voyage),
            name: Some(g.name.clone()),
            edition: Some(g.world.edition),
            seed: g.world.seed,
            realm: g.world.realm,
            creative: g.creative,
            visited: g.visits,
            at: g.player.p.to_array(),
            carry: g.player.carry.to_array(),
            yaw: g.player.yaw,
            pitch: g.player.pitch,
            health: g.player.health,
            food: g.player.food,
            flying: g.player.flying,
            pack: g.pack.clone(),
            clock: g.clock,
            played: g.played,
            solved: g.solved,
            log: g.log.clone(),
            bearings: g.bearings,
            currents: g.world.swash.clone(),
            edits: std::array::from_fn(|i| {
                g.world.changes[i].iter().map(|(p, k)| (*p, *k)).collect()
            }),
            coffers: g
                .lockers
                .iter()
                .map(|(&key, store)| (key, store.clone()))
                .collect(),
            jobs: g.fires.iter().map(|(k, f)| (*k, *f)).collect(),
            garden: g.garden.iter().map(|(k, n)| (*k, *n)).collect(),
            growth_clock: g.growth_clock,
            choir: g.choir.archive(),
            recipe_pin: g.atlas.pin,
            post: g.post,
            wilds: g.wilds.clone(),
            joinery: g.joinery.clone(),
            berth: g.berth,
            loose: g.drops.iter().map(Loose::gather).collect(),
            away: std::array::from_fn(|i| g.away[i].iter().map(Loose::gather).collect()),
            quality: g.prefs.quality,
            radius: g.prefs.radius,
            fov: g.prefs.fov,
            sensitivity: g.prefs.sensitivity,
            weather: g.prefs.weather,
            hints: g.prefs.hints,
            volume: g.prefs.volume,
        }
    }
    fn check(&self, creative: bool) -> Result<()> {
        ensure!(
            self.format == (self.revision >= 16).then_some(Format::Voyage),
            "Unexpected voyage format"
        );
        ensure!(
            matches!(
                (self.revision, self.edition),
                (1, None) | (3, Some(Edition::Early | Edition::Survey)) | (4..=SCHEMA, Some(_))
            ),
            "Unknown save generation or missing chart"
        );
        ensure!(
            self.creative == creative
                && self.visited & 7 == self.visited
                && self.visited & (1 << self.realm as u8) != 0,
            "Mismatched play mode"
        );
        ensure!(
            if self.revision >= 8 {
                self.name
                    .as_deref()
                    .is_some_and(crate::chart_house::valid_name)
            } else {
                !matches!(self.edition, Some(Edition::Coast(_)))
            },
            "Invalid chart name or generation"
        );
        ensure!(self.pack.valid_for(self.revision), "Invalid field kit");
        ensure!(
            self.currents
                .valid(self.revision, self.visited, &self.edits),
            "Invalid sediment or current ledger"
        );
        ensure!(
            self.wilds.supports(self.revision) && self.wilds.valid(self.seed, self.visited),
            "Invalid wildlife territory or earlier chart"
        );
        ensure!(
            (self.revision >= 10 || self.joinery.is_empty())
                && crate::reel::ledger_ok(&self.joinery, self.visited, &self.edits),
            "Damaged joinery or missing timber"
        );
        if let Some(b) = self.berth {
            ensure!(
                self.revision >= 11 && b.valid(self.visited, &self.edits[b.shore as usize]),
                "Unknown berth or damaged return mark"
            );
        }
        ensure!(
            (0.0..0.25).contains(&self.growth_clock),
            "Damaged growth timer"
        );
        if self.revision < 15 {
            let original = |k: Kind| (k as u8) < Kind::Bench as u8;
            ensure!(
                self.pack
                    .slots
                    .iter()
                    .chain(&self.pack.grid)
                    .chain(std::iter::once(&self.pack.hand))
                    .all(|s| original(s.kind))
                    && self.edits.iter().flatten().all(|(_, k)| original(*k))
                    && self
                        .coffers
                        .iter()
                        .all(|(_, items)| items.iter().all(|s| original(s.kind)))
                    && self
                        .loose
                        .iter()
                        .chain(self.away.iter().flatten())
                        .all(|d| original(d.restore().stack.kind))
                    && self.jobs.iter().all(|(_, f)| original(f.stock.kind))
                    && self
                        .recipe_pin
                        .is_none_or(|id| usize::from(id) < crate::wardrobe::WORKBENCH),
                "A bench or clothing cannot belong to this edition"
            );
        }
        if self.revision < 13 {
            ensure!(
                !matches!(self.edition, Some(Edition::Districts(_))),
                "Unknown district edition"
            );
            // No borrowing district materials, kiln selections or roofs through
            // pre-district chart copies. The original seed revision is the
            // contract for all unedited voxels, even after upgrading a shelf.
            ensure!(
                self.pack
                    .slots
                    .iter()
                    .chain(std::iter::once(&self.pack.hand))
                    .all(|s| !s.kind.worked())
                    && self.edits.iter().flatten().all(|(_, k)| !k.worked())
                    && self
                        .coffers
                        .iter()
                        .all(|(_, kit)| kit.iter().all(|s| !s.kind.worked()))
                    && self
                        .loose
                        .iter()
                        .chain(self.away.iter().flatten())
                        .all(|d| !d.restore().stack.kind.worked())
                    && self.jobs.iter().all(|(_, f)| !f.stock.kind.worked())
                    && self.recipe_pin.is_none_or(|id| id < 47),
                "District data in an earlier chart"
            );
        }
        if self.revision < 12 {
            ensure!(
                self.growth_clock == 0.
                    && self.pack.count(Bellglass) == 0
                    && self.pack.hand.kind != Bellglass
                    && self.edits.iter().flatten().all(|(_, k)| *k != Bellglass)
                    && self
                        .coffers
                        .iter()
                        .all(|(_, kit)| kit.iter().all(|s| s.kind != Bellglass))
                    && self
                        .loose
                        .iter()
                        .chain(self.away.iter().flatten())
                        .all(|d| d.restore().stack.kind != Bellglass)
                    && self.jobs.iter().all(|(_, f)| f.stock.kind != Bellglass)
                    && !self.choir.includes_glass_filter()
                    && self.recipe_pin.is_none_or(|id| id < 46),
                "Rain Garden data in a previous edition"
            );
        }
        if self.revision < 11 {
            ensure!(
                self.pack.count(Bunk) == 0
                    && self.pack.hand.kind != Bunk
                    && self.edits.iter().flatten().all(|(_, k)| *k != Bunk)
                    && self
                        .coffers
                        .iter()
                        .all(|(_, kit)| kit.iter().all(|s| s.kind != Bunk))
                    && self
                        .loose
                        .iter()
                        .chain(self.away.iter().flatten())
                        .all(|d| d.restore().stack.kind != Bunk)
                    && self.recipe_pin.is_none_or(|id| usize::from(id) < 45),
                "A berth cannot belong to this edition"
            );
        }
        if self.revision < 10 {
            // A previous reader has no representation for the reel or
            // its recipe. Never turn a corrupt old copy into a new item.
            ensure!(
                self.pack.count(Reel) == 0
                    && self.pack.hand.kind != Reel
                    && self
                        .coffers
                        .iter()
                        .all(|(_, kit)| kit.iter().all(|s| s.kind != Reel))
                    && self
                        .loose
                        .iter()
                        .chain(self.away.iter().flatten())
                        .all(|d| d.restore().stack.kind != Reel)
                    && self.recipe_pin.is_none_or(|id| usize::from(id) < 44),
                "A reel cannot belong to this edition"
            );
        }
        if let Some(post) = self.post {
            ensure!(
                self.revision >= 9
                    && post.valid(
                        self.visited,
                        self.seed,
                        self.edition.unwrap_or(Edition::Early),
                        &self.edits[post.shore as usize]
                    ),
                "Malformed Leaf Post or unsafe footing"
            );
        }
        ensure!(
            self.bearings
                .valid(self.edition, self.realm, self.log.raised)
                && (self.revision >= 7 || self.edition.and_then(Edition::sector).is_none()),
            "Invalid meridian log"
        );
        if let Some(edition) = self.edition.filter(|e| e.sector().is_some()) {
            ensure!(
                self.edits[Realm::Sound as usize]
                    .iter()
                    .all(|(p, _)| !crate::soundings::fixed(
                        edition,
                        Realm::Sound,
                        glam::IVec3::from_array(*p)
                    )),
                "Invalid benchmark edit"
            );
        }
        ensure!(
            self.recipe_pin
                .is_none_or(|id| usize::from(id) < crate::catalogue::RECIPES.len()),
            "Unknown recipe pin"
        );
        ensure!(
            self.log.valid(self.realm, self.solved, creative)
                && (!self.log.aboard
                    || (self.pack.count(Skiff) > 0
                        && !self.flying
                        && (self.at[1] - crate::pilotage::LEVEL).abs() < 0.1)),
            "Invalid sailing state"
        );
        ensure!(
            crate::meridian::valid_tail(Vec3::from_array(self.at), Vec3::from_array(self.carry))
                && self.yaw.is_finite()
                && self.pitch.is_finite(),
            "Invalid placement"
        );
        ensure!(
            (0.0..=20.).contains(&self.health)
                && (0.0..=20.).contains(&self.food)
                && self.clock.is_finite()
                && self.played.is_finite(),
            "Invalid expedition state"
        );
        for (p, block) in self.edits.iter().flatten() {
            ensure!(
                p[1] > BASE && p[1] < TOP && crate::meridian::on_chart(p[0], p[2]),
                "Edit out of bounds"
            );
            ensure!(
                *block == Air || *block == Tide || block.placeable(),
                "Invalid world edit"
            );
        }
        ensure!(
            self.choir.valid(&self.edits, self.revision),
            "Damaged clock or reed voices"
        );
        for (k, v) in &self.coffers {
            ensure!(
                crate::tending::site_ok(k)
                    && v.len() == (if self.revision < 13 { 24 } else { LOCKER })
                    && v.iter().all(|s| s.valid()),
                "Invalid coffer"
            );
        }
        ensure!(
            self.jobs
                .iter()
                .all(|(k, f)| crate::tending::site_ok(k) && f.valid()),
            "Invalid kiln job"
        );
        ensure!(
            self.garden
                .iter()
                .all(|(k, n)| crate::tending::site_ok(k) && *n < crate::tending::FRUIT),
            "Invalid garden"
        );
        ensure!(
            self.away[self.realm as usize].is_empty()
                && self
                    .loose
                    .iter()
                    .chain(self.away.iter().flatten())
                    .all(Loose::valid),
            "Invalid dropped kit"
        );
        Ok(())
    }
    fn restore(self, g: &mut Game, creative: bool) -> Result<()> {
        self.check(creative)?;
        let at = Vec3::from_array(self.at);
        let prefs = Settings {
            quality: self.quality.min(3),
            radius: self.radius.clamp(6, 18),
            fov: self.fov.clamp(48, 94),
            sensitivity: self.sensitivity.clamp(25, 240),
            weather: self.weather,
            hints: self.hints,
            volume: self.volume.min(100),
        };
        let classic = self.is_classic();
        let mut world = World::charted(
            self.seed,
            self.realm,
            key_at(at.floor().as_ivec3()),
            prefs.radius,
            self.edits.map(|a| a.into_iter().collect()),
            self.edition.unwrap_or(Edition::Early),
        );
        world.adopt_currents(self.currents);
        let mut next = Game::new(self.seed, self.creative);
        next.world = world;
        if self.revision >= 8
            && let Some(n) = self.name
        {
            next.name = n;
        }
        next.world.epoch = g.world.epoch.wrapping_add(1);
        next.prefs = prefs;
        next.player = Player::default();
        next.player.p = at;
        next.player.carry = Vec3::from_array(self.carry);
        next.player.yaw = self.yaw;
        next.player.pitch = self.pitch.clamp(-1.553, 1.553);
        next.player.health = self.health;
        next.player.food = self.food;
        next.player.flying = self.flying && creative;
        next.pack = self.pack;
        if self.revision < 13 {
            crate::pack::widen(&mut next.pack.slots);
        }
        next.visits = self.visited;
        next.solved = self.solved;
        next.log = self.log;
        next.bearings = self.bearings;
        if next.log.aboard {
            if crate::pilotage::clear_channel(
                &next.world,
                crate::pilotage::planar(at),
                crate::pilotage::planar(next.player.carry),
            ) {
                next.wake.camera = next.log.camera as u8 as f32;
                next.wake.sail = 0.5;
            } else {
                next.fold();
            }
        }
        next.clock = self.clock;
        next.played = self.played;
        next.time = self.played;
        next.last_save = self.played;
        next.intro = 0.;
        next.lockers = self.coffers.into_iter().collect();
        if self.revision < 13 {
            for bin in next.lockers.values_mut() {
                crate::pack::widen(bin);
            }
        }
        next.fires = self.jobs.into_iter().collect();
        next.garden = self.garden.into_iter().collect();
        next.growth_clock = self.growth_clock;
        next.refresh_weather();
        next.choir = self.choir.restore();
        next.atlas.pin = self.recipe_pin;
        next.post = self.post;
        next.wilds = self.wilds;
        next.joinery = self.joinery;
        next.berth = self.berth;
        next.drops = self.loose.iter().map(Loose::restore).collect();
        next.away = self.away.map(|v| v.iter().map(Loose::restore).collect());
        next.available = g.available;
        next.classic_menu = classic;
        next.classic_slots = g.classic_slots;
        next.open(Pane::Play);
        next.stow_worktable();
        next.populate();
        if self.revision < 7 && self.health > 0. && at.y >= BASE as f32 - 2. {
            next.player.settle_legacy_edges(&next.world);
        }
        if self.health > 0. && at.y >= BASE as f32 - 2. && next.player.blocked(&next.world) {
            crate::sim::free_closed_lift(&mut next.world, &next.player);
        }
        if self.health <= 0. || at.y < BASE as f32 - 2. || next.player.blocked(&next.world) {
            next.open(Pane::Lost)
        }
        next.aim();
        *g = next;
        Ok(())
    }
}
#[path = "harbor.rs"]
mod harbor;
use harbor::guard_shelf;
pub use harbor::{Offer, copy_playtest, default_folder, pictures};
#[path = "register.rs"]
mod register;
pub use register::{Record, create, rename};
pub const SCHEMA: u32 = 16;
const DIRECTORY: &str = "charts-v16";
const PREVIOUS: [u32; 13] = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3];

// Production shelves never offer pre-launch loose files by directory scan.
// Keep the original synthetic shelves available for historical regressions.
fn discoverable(base: &Path) -> impl Iterator<Item = u32> + '_ {
    PREVIOUS
        .into_iter()
        .filter(move |&v| v >= 16 || !harbor::branded(base))
}

/// Original compatibility layout; only ever read. Two historical clients
/// wrote revision 1 here, with different loose-item encodings.
fn original(base: &Path, creative: bool) -> PathBuf {
    base.join(if creative {
        "workshop.json"
    } else {
        "expedition.json"
    })
}
pub fn file(base: &Path, creative: bool) -> PathBuf {
    original(&base.join(DIRECTORY), creative)
}
fn archived(base: &Path, creative: bool) -> PathBuf {
    base.join(DIRECTORY).join(if creative {
        "early-workshop.json"
    } else {
        "early-expedition.json"
    })
}
fn target(base: &Path, creative: bool, classic: bool) -> PathBuf {
    if classic {
        archived(base, creative)
    } else {
        file(base, creative)
    }
}
fn previous(base: &Path, creative: bool, classic: bool, revision: u32) -> PathBuf {
    let slot = target(base, creative, classic);
    base.join(format!("charts-v{revision}"))
        .join(slot.file_name().unwrap())
}
/// The first shelf keeps previous locations and their non-destructive imports.
/// Other shelves never inherit or replace those saves.
pub fn shelf_path(root: &Path, book: usize) -> PathBuf {
    match book {
        0 => root.to_owned(),
        1..=3 => root.join(format!("shelf-{:02}", book + 1)),
        _ => unreachable!("Only four shelf buttons exist"),
    }
}
fn plain(file: PathBuf) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|f| harbor::plain_file(&f))
}
pub fn available(base: &Path) -> [bool; 2] {
    [false, true].map(|mode| plain(file(base, mode)))
}
pub fn scan(base: &Path, g: &mut Game) {
    g.records = [None, None];
    if guard_shelf(base).is_err() {
        g.available = [false; 2];
        g.upgrade_from = [None; 2];
        g.classic_slots = [None; 2];
        return;
    }
    g.available = available(base);
    if g.during_title {
        g.records = [false, true].map(|mode| {
            if g.available[mode as usize] {
                register::record(base, mode).ok()
            } else {
                None
            }
        });
    }
    g.upgrade_from = [false, true].map(|mode| {
        if g.available[mode as usize] {
            return None;
        }
        discoverable(base).find(|&r| plain(previous(base, mode, false, r)))
    });
    // None: no historical voyage for this mode, false: can import, true:
    // already imported and kept entirely apart from new expeditions.
    g.classic_slots = [false, true].map(|mode| {
        if plain(archived(base, mode)) {
            Some(true)
        } else if discoverable(base).any(|r| plain(previous(base, mode, true, r)))
            || (!harbor::branded(base) && plain(original(base, mode)))
        {
            Some(false)
        } else {
            None
        }
    });
}
fn fingerprint(b: &[u8]) -> (usize, u64) {
    // A change detector for local concurrent copies, not authentication.
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    h.write(b);
    (b.len(), h.finish())
}
const MAX_SAVE: u64 = 128 * 1024 * 1024;
fn read(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    ensure!(
        harbor::plain_file(&std::fs::symlink_metadata(path)?),
        "Not a regular save file"
    );
    let f = std::fs::File::open(path)?;
    ensure!(f.metadata()?.len() <= MAX_SAVE, "Save file too large");
    let mut bytes = Vec::new();
    f.take(MAX_SAVE + 1).read_to_end(&mut bytes)?;
    ensure!((bytes.len() as u64) <= MAX_SAVE, "Save file too large");
    Ok(bytes)
}
#[derive(Deserialize)]
struct Header {
    revision: u32,
}

pub fn start(base: &Path, g: &mut Game, creative: bool) -> Result<()> {
    guard_shelf(base)?;
    let book = g.shelf;
    let classic = g.classic_menu;
    let path = target(base, creative, classic);
    // Never choose an earlier save when a newer slot exists; this includes
    // invalid paths and unreadable targets. All old copies remain intact for rollback.
    let present = |p: &Path| -> Result<bool> {
        match std::fs::symlink_metadata(p) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    };
    let mut source = None;
    for revision in std::iter::once(SCHEMA).chain(discoverable(base)) {
        let candidate = if revision == SCHEMA {
            path.clone()
        } else {
            previous(base, creative, classic, revision)
        };
        if present(&candidate)? {
            source = Some((candidate, revision));
            break;
        }
    }
    if g.during_title && !classic {
        let i = creative as usize;
        if g.available[i] {
            ensure!(
                source.as_ref().is_some_and(|(_, v)| *v == SCHEMA),
                "Chart was moved or removed"
            );
        } else if let Some(rev) = g.upgrade_from[i] {
            ensure!(
                source.as_ref().is_some_and(|(_, v)| *v == rev),
                "Chart selection changed"
            );
        }
    }
    if source.is_some() || classic {
        ensure!(
            source.is_some() || !harbor::branded(base),
            "Choose one legacy file to copy first"
        );
        let v1 = original(base, creative);
        let (source, expected) = source.unwrap_or((v1, 1));
        let import = expected != SCHEMA;
        let bytes = read(&source)?;
        if g.during_title
            && !classic
            && !import
            && let Some(r) = &g.records[creative as usize]
        {
            ensure!(r.stamp == fingerprint(&bytes), "Chart changed elsewhere");
        }
        let header: Header = serde_json::from_slice(&bytes).context("Unreadable voyage")?;
        ensure!(
            header.revision <= SCHEMA,
            "Newer voyage. Use its newer build. No changes made."
        );
        ensure!(
            header.revision == expected,
            "Wrong save generation. Original left untouched."
        );
        let s: Snapshot = serde_json::from_slice(&bytes).context("Unreadable voyage")?;
        ensure!(
            s.is_classic() == classic,
            "Wrong chart in this slot. File left untouched."
        );
        s.restore(g, creative)?;
        g.save_stamp = (!import).then(|| fingerprint(&bytes));
        if import {
            g.tip("Earlier voyage  ·  Progress will save to a separate copy.");
        }
    } else {
        let mut new = Game::land(
            g.world.seed,
            creative,
            crate::chart_house::generation(g.world.seed),
        );
        new.prefs = g.prefs.clone();
        new.world.set_radius(new.prefs.radius);
        new.world.epoch = g.world.epoch.wrapping_add(1);
        *g = new;
    }
    g.shelf = book;
    scan(base, g);
    Ok(())
}
/// Explain a failed save without echoing paths or guessing a storage
/// problem when in-memory validation or a conflicting writer refused it.
pub(super) fn save_problem(e: &anyhow::Error) -> &'static str {
    use std::io::ErrorKind;
    for cause in e.chain() {
        match cause.to_string().as_str() {
            "Save changed elsewhere. Nothing overwritten." => {
                return "File changed elsewhere. Nothing overwritten.";
            }
            "Voyage already being saved" => return "Shelf in use. Try saving again shortly.",
            "Malformed Leaf Post or unsafe footing" => {
                return "Not saved: Purl's footing or cargo did not validate.";
            }
            "Expedition has outgrown this save format" | "Invalid recovery length" => {
                return "Not saved: voyage exceeds the file size limit.";
            }
            "Not a regular voyage directory"
            | "Not a voyage directory"
            | "Not a plain slot lock" => return "Not saved: unsafe voyage folder or lock.",
            _ => {}
        }
        if let Some(io) = cause.downcast_ref::<std::io::Error>() {
            return match io.kind() {
                ErrorKind::StorageFull => "Not saved: storage full. Make space and retry.",
                ErrorKind::QuotaExceeded => "Not saved: storage quota exceeded.",
                ErrorKind::PermissionDenied => "Not saved: folder access denied.",
                ErrorKind::ReadOnlyFilesystem => "Not saved: the volume is read-only.",
                ErrorKind::NotFound => "Not saved: the file or folder is missing.",
                ErrorKind::AlreadyExists => "Not saved: a destination file already exists.",
                _ => "Could not write voyage data. Stay here and retry.",
            };
        }
    }
    if e.is::<Validation>() {
        "Not saved: voyage data failed its safety checks."
    } else {
        "Voyage not saved. Stay here and retry."
    }
}
#[derive(Debug)]
struct Validation;
impl std::fmt::Display for Validation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("Voyage data failed validation")
    }
}

#[cfg(test)]
#[test]
fn save_warning_reports_the_reason_not_a_guess_or_private_path() {
    for (kind, word) in [
        (std::io::ErrorKind::StorageFull, "storage full"),
        (std::io::ErrorKind::PermissionDenied, "access denied"),
        (std::io::ErrorKind::ReadOnlyFilesystem, "read-only"),
    ] {
        let cause = std::io::Error::new(kind, "not-for-display");
        let text = save_problem(&anyhow::Error::new(cause).context("writing chart"));
        assert!(text.contains(word));
        assert!(!text.contains("not-for-display"));
    }
    assert!(save_problem(&anyhow::anyhow!("Voyage already being saved")).contains("in use"));
    assert!(
        save_problem(&anyhow::anyhow!("Malformed Leaf Post or unsafe footing").context(Validation))
            .contains("Purl")
    );
    assert!(
        save_problem(&anyhow::anyhow!("bad cargo").context(Validation)).contains("safety checks")
    );
    assert!(!save_problem(&anyhow::anyhow!("unknown")).contains("space"));
}

pub fn write(base: &Path, g: &mut Game) -> Result<()> {
    save_snapshot(base, g, false)
}
fn save_snapshot(base: &Path, g: &mut Game, new_only: bool) -> Result<()> {
    guard_shelf(base)?;
    if g.during_title {
        return Ok(());
    }
    let data = Snapshot::gather(g);
    data.check(g.creative).context(Validation)?;
    let bytes = serde_json::to_vec(&data)?;
    let mut slot = Slot::lock(base, g.creative, g.world.legacy())?;
    if new_only {
        slot.verify_empty(base, g.creative, g.world.legacy())?;
    }
    slot.publish(&bytes, g.save_stamp)?;
    g.save_stamp = Some(fingerprint(&bytes));
    g.last_save = g.played;
    g.save_steps = 0;
    scan(base, g);
    Ok(())
}
/// All writers share the same OS lock, including the naming desk. A new
/// slot uses create-if-absent even on a normal first save after migration.
struct Slot {
    path: PathBuf,
    _guard: std::fs::File,
}
impl Slot {
    fn lock(base: &Path, creative: bool, classic: bool) -> Result<Self> {
        guard_shelf(base)?;
        let path = target(base, creative, classic);
        let dir = base.join(DIRECTORY);
        std::fs::create_dir_all(&dir)?;
        ensure!(
            harbor::plain_dir(&std::fs::symlink_metadata(&dir)?),
            "Not a regular voyage directory"
        );
        // Prevent simultaneous instances from racing our compare-and-replace.
        // OS locks release on crash; the lock file is inert between saves.
        let lock = path.with_extension("lock");
        if let Ok(meta) = std::fs::symlink_metadata(&lock) {
            ensure!(harbor::plain_file(&meta), "Not a plain slot lock");
        }
        let guard = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(lock)?;
        guard.try_lock().context("Voyage already being saved")?;
        Ok(Self {
            path,
            _guard: guard,
        })
    }
    fn verify_empty(&self, base: &Path, creative: bool, classic: bool) -> Result<()> {
        let absent = |p: &Path| -> Result<()> {
            match std::fs::symlink_metadata(p) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.into()),
                Ok(_) => anyhow::bail!("Destination occupied. Choose another shelf."),
            }
        };
        absent(&self.path)?;
        for rev in PREVIOUS {
            absent(&previous(base, creative, classic, rev))?;
        }
        if classic {
            absent(&original(base, creative))?;
        }
        Ok(())
    }
    fn publish(&mut self, bytes: &[u8], expected: Option<(usize, u64)>) -> Result<()> {
        let path = &self.path;
        let found = match std::fs::symlink_metadata(path) {
            Ok(_) => Some(fingerprint(&read(path)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        ensure!(
            expected == found,
            "Save changed elsewhere. Nothing overwritten."
        );
        let temp = path.with_extension(format!(
            "{}-{}.partial",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        ensure!(
            (bytes.len() as u64) <= MAX_SAVE,
            "Expedition has outgrown this save format"
        );
        {
            let stream = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp)?;
            let mut out = BufWriter::new(stream);
            out.write_all(bytes)?;
            out.flush()?;
            out.get_ref().sync_all()?;
        }
        if expected.is_none() {
            // An atomic no-replace publish, even if a different client creates
            // a slot between the empty-slot check and completion of the copy.
            let result = std::fs::hard_link(&temp, path);
            let _ = std::fs::remove_file(&temp);
            result.context("Cannot create a separate copy on this volume")?;
        } else {
            if let Err(e) = std::fs::rename(&temp, path) {
                let _ = std::fs::remove_file(temp);
                return Err(e.into());
            }
        }
        Ok(())
    }
}

/// A second open client may have saved first. Preserve the newer slot and our
/// unsaved session rather than spinning the close handler or destroying either.
/// Recovery files are not treated as an automatically selected active voyage.
pub fn rescue(base: &Path, g: &Game) -> Result<()> {
    guard_shelf(base)?;
    ensure!(!g.during_title, "Title has no session");
    let dir = base.join(DIRECTORY);
    ensure!(
        harbor::plain_dir(&std::fs::symlink_metadata(&dir)?),
        "Not a voyage directory"
    );
    let target = target(base, g.creative, g.world.legacy());
    let name = target
        .file_stem()
        .and_then(|s| s.to_str())
        .context("Unknown recovery key")?;
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let data = Snapshot::gather(g);
    data.check(g.creative).context(Validation)?;
    let bytes = serde_json::to_vec(&data)?;
    ensure!((bytes.len() as u64) <= MAX_SAVE, "Invalid recovery length");
    let mut out = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join(format!("recovered-{time}-{name}.json")))?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    Ok(())
}

// Keep parallel disk tests isolated, even on coarse clocks or when the
// build cache is outside this checkout. Only a successful create_dir proves
// ownership: a stale directory, file or link belongs to someone else.
#[cfg(test)]
pub(crate) fn fixture(family: &str) -> Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    Ok(reserve_fixture(Path::new("target"), family, stamp)?)
}

#[cfg(test)]
pub(crate) fn reserve_fixture(root: &Path, family: &str, stamp: u128) -> std::io::Result<PathBuf> {
    use std::{fs, io::ErrorKind};
    assert!(matches!(family, "watch" | "reel" | "interval" | "tips"));
    fs::create_dir_all(root)?;
    let stem = format!("{family}-{}-{stamp}", std::process::id());
    for attempt in 0..128 {
        let path = if attempt == 0 {
            root.join(&stem)
        } else {
            root.join(format!("{stem}-{attempt}"))
        };
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "No free test shelf after 128 exclusive attempts",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_world_and_inventory_roundtrip() {
        let mut g = Game::prepared(SEED);
        g.pack.hand = Stack::new(Amber, 2);
        g.lockers
            .insert([0, 5, 16, -4], vec![Stack::new(Glint, 3); LOCKER]);
        let p = glam::ivec3(-2, 17, -2);
        g.world.edit(p, Store);
        g.pack.slots[0].wear = 27;
        let s = serde_json::to_vec(&Snapshot::gather(&g)).unwrap();
        let data: Snapshot = serde_json::from_slice(&s).unwrap();
        let mut other = Game::new(1, true);
        data.restore(&mut other, false).unwrap();
        assert_eq!(other.pack.slots, g.pack.slots);
        assert_eq!(other.pack.hand, g.pack.hand);
        assert_eq!(other.lockers, g.lockers);
        assert_eq!(other.world.get(p), Store);
        assert_eq!(other.world.seed, g.world.seed);
        assert_eq!(serde_json::to_vec(&Snapshot::gather(&other)).unwrap(), s);
    }
    #[test]
    fn dropped_objects_keep_position_velocity_and_shore() {
        let mut g = Game::new(SEED, true);
        g.press(winit::keyboard::KeyCode::Digit4, true);
        g.press(winit::keyboard::KeyCode::KeyQ, true);
        let dropped = g.drops[0];
        g.press(winit::keyboard::KeyCode::KeyR, true);
        for _ in 0..40 {
            g.tick(1. / 60.);
        }
        assert!(g.drops.is_empty());
        assert_eq!(g.world.realm, Realm::Hollow);
        g.press(winit::keyboard::KeyCode::Digit5, true);
        g.press(winit::keyboard::KeyCode::KeyQ, true);
        let bytes = serde_json::to_vec(&Snapshot::gather(&g)).unwrap();
        let data: Snapshot = serde_json::from_slice(&bytes).unwrap();
        let mut other = Game::new(1, true);
        data.restore(&mut other, true).unwrap();
        assert_eq!(other.drops[0].stack.kind, Lamp);
        let v = other.away[0][0];
        assert_eq!(
            (v.pos, v.vel, v.stack, v.age),
            (dropped.pos, dropped.vel, dropped.stack, dropped.age)
        );
        assert_eq!(
            serde_json::to_vec(&Snapshot::gather(&other)).unwrap(),
            bytes
        );
        for _ in 0..2 {
            other.press(winit::keyboard::KeyCode::KeyR, true);
            for _ in 0..38 {
                other.tick(1. / 60.);
            }
        }
        assert_eq!(other.world.realm, Realm::Sound);
        assert_eq!(other.drops[0].stack.kind, Boards);
        assert!(other.away[0].is_empty());
    }
    #[test]
    fn first_crossing_attunes_even_after_a_lost_fork_and_reload() -> Result<()> {
        use winit::keyboard::KeyCode::*;
        fn ring(g: &mut Game, to: Realm) {
            g.player.p = g.world.gate().as_vec3() + Vec3::new(0.5, 0., 3.5);
            g.press(KeyF, true);
            g.press(KeyF, false);
            for _ in 0..95 {
                g.tick(1. / 60.);
            }
            assert_eq!(g.world.realm, to);
        }
        let mut g = Game::new(SEED, false);
        assert!(!g.can_ring());
        g.pack.slots[7] = Stack::new(Reed, 1);
        ring(&mut g, Realm::Hollow);
        g.press(Digit8, true);
        g.press(KeyQ, true);
        assert_eq!(g.pack.count(Reed), 0);
        // Time-shift a tossed object to the normal expiry boundary, far from pickup.
        assert_eq!(g.drops[0].stack.kind, Reed);
        g.drops[0].age = 359.996;
        g.drops[0].pos.x = 28.;
        g.tick(1. / 30.);
        assert!(g.drops.is_empty());
        assert!(g.can_ring());
        let serialized = serde_json::to_vec(&Snapshot::gather(&g))?;
        let data: Snapshot = serde_json::from_slice(&serialized)?;
        let mut next = Game::new(11, false);
        data.restore(&mut next, false)?;
        assert_eq!(next.pack.count(Reed), 0);
        assert!(next.can_ring());
        ring(&mut next, Realm::Orchard);
        next.player.p = Vec3::new(0.5, BASE as f32 - 6., 0.5);
        next.tick(1. / 30.);
        assert_eq!(next.pane, Pane::Lost);
        next.press(Space, true);
        next.press(Space, false);
        assert!(next.can_ring());
        assert_eq!(next.pack.count(Reed), 0);
        ring(&mut next, Realm::Sound);
        assert_eq!(next.visits, 7);
        assert!(!next.creative);
        Ok(())
    }
    #[test]
    fn crossing_ignores_q_one_30hz_tick_after_f_then_permits_a_free_return() -> Result<()> {
        use crate::sim::Action;
        use winit::keyboard::KeyCode::*;
        let base = PathBuf::from("target").join(format!(
            "cairncurrent-transit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&base)?;
        let mut g = Game::new(SEED, false);
        g.player.p = g.world.gate().as_vec3() + Vec3::new(0.5, 0., 3.5);
        g.pack.slots[7] = Stack::new(Reed, 1);
        g.select(7);
        g.press(KeyF, true);
        g.press(KeyF, false);
        g.tick(1. / 30.);
        g.press(KeyQ, true);
        g.press(KeyQ, false);
        for _ in 0..28 {
            g.tick(1. / 30.)
        }
        assert_eq!(g.world.realm, Realm::Hollow);
        assert_eq!(g.pack.count(Reed), 1);
        assert!(g.drops.is_empty() && g.away.iter().all(Vec::is_empty));
        // Even a deliberate loss on the new shore is not a soft-lock.
        g.press(KeyQ, true);
        g.press(KeyQ, false);
        g.drops.clear();
        assert_eq!(g.pack.count(Reed), 0);
        write(&base, &mut g)?;
        let mut next = Game::new(99, false);
        start(&base, &mut next, false)?;
        next.pause();
        next.action(Action::Recall, false);
        next.action(Action::Recall, false);
        assert_eq!(next.world.realm, Realm::Hollow);
        assert!(next.can_ring());
        assert_eq!(next.pack.count(Reed), 0);
        next.player.p = next.world.gate().as_vec3() + Vec3::new(0.5, 0., 3.5);
        next.press(KeyF, true);
        next.press(KeyF, false);
        for _ in 0..30 {
            next.tick(1. / 30.)
        }
        assert_eq!(next.world.realm, Realm::Orchard);
        std::fs::remove_dir_all(&base)?;
        Ok(())
    }
    #[test]
    fn historic_shores_keep_their_own_geometry_and_gate_locations() -> Result<()> {
        use crate::terrain::GATE;
        let mut d = Snapshot::gather(&Game::new(SEED, false));
        d.narrow_for_legacy_test();
        d.revision = 1;
        d.edition = None;
        d.realm = Realm::Hollow;
        d.visited = 3;
        let mut g = Game::new(42, false);
        d.restore(&mut g, false)?;
        assert!(g.world.legacy());
        assert_eq!(g.world.gate(), GATE);
        assert_eq!(g.world.get(GATE + glam::IVec3::Y), Beacon);
        assert_eq!(g.world.get(glam::ivec3(6, 16, -1)), Glint);
        g.world.cross(Realm::Orchard, glam::IVec2::ZERO);
        assert_eq!(g.world.gate(), GATE);
        assert_eq!(g.world.get(GATE + glam::IVec3::Y), Beacon);
        assert_eq!(Snapshot::gather(&g).revision, SCHEMA);
        assert!(Snapshot::gather(&g).is_classic());
        Ok(())
    }
    #[test]
    fn legacy_drop_reader() {
        let x = serde_json::to_value(([0., 16.8, 0.], Stack::new(Amber, 2))).unwrap();
        let s: Loose = serde_json::from_value(x).unwrap();
        assert!(s.valid());
        assert_eq!(s.restore().stack.n, 2);
    }
    #[test]
    fn real_file_commit_and_recovery() -> Result<()> {
        let base = PathBuf::from("target").join(format!(
            "cairncurrent-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&base)?;
        let mut g = Game::new(SEED, false);
        g.title();
        write(&base, &mut g)?;
        assert_eq!(available(&base), [false, false]);
        start(&base, &mut g, false)?;
        g.pack.selected = 4;
        write(&base, &mut g)?;
        g.pack.selected = 6;
        write(&base, &mut g)?;
        assert_eq!(available(&base), [true, false]);
        start(&base, &mut g, true)?;
        g.pack.selected = 2;
        write(&base, &mut g)?;
        start(&base, &mut g, false)?;
        assert_eq!(g.pack.selected, 6);
        start(&base, &mut g, true)?;
        assert_eq!(g.pack.selected, 2);
        let path = file(&base, false);
        std::fs::write(&path, b"{bad")?;
        assert!(start(&base, &mut g, false).is_err());
        assert!(g.creative);
        assert_eq!(std::fs::read(&path)?, b"{bad");
        std::fs::remove_dir_all(&base)?;
        Ok(())
    }
    #[test]
    fn both_historical_writers_can_be_imported_without_altering_an_original() -> Result<()> {
        use winit::keyboard::KeyCode::KeyL;
        for (edition, creative, bytes) in [
            (
                1,
                false,
                &include_bytes!("../tests/fixtures/p1-expedition.json")[..],
            ),
            (
                1,
                true,
                &include_bytes!("../tests/fixtures/p1-workshop.json")[..],
            ),
            (
                2,
                false,
                &include_bytes!("../tests/fixtures/p2-expedition.json")[..],
            ),
            (
                2,
                true,
                &include_bytes!("../tests/fixtures/p2-workshop.json")[..],
            ),
        ] {
            let base = PathBuf::from("target").join(format!(
                "cairncurrent-import-{}-{}-{edition}-{creative}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            std::fs::create_dir(&base)?;
            let initial = original(&base, creative);
            std::fs::write(&initial, bytes)?;
            let mut game = Game::new(SEED, false);
            game.title();
            scan(&base, &mut game);
            assert!(!game.available[creative as usize]);
            assert_eq!(game.classic_slots[creative as usize], Some(false));
            // Starting the ordinary mode must create a separate, new-world slot.
            start(&base, &mut game, creative)?;
            assert!(!game.world.legacy());
            assert_eq!(game.pack.slots[0].wear, 0);
            write(&base, &mut game)?;
            let ordinary = read(&file(&base, creative))?;
            game.title();
            game.press(KeyL, true);
            game.press(KeyL, false);
            assert!(game.classic_menu);
            start(&base, &mut game, creative)?;
            assert!(game.world.legacy());
            assert_eq!(game.pack.slots[0].wear, 27);
            assert_eq!(game.world.get(glam::ivec3(-2, 17, -2)), Store);
            assert_eq!(game.lockers[&[0, -2, 17, -2]][0], Stack::new(Glint, 3));
            assert_eq!(game.drops[0].stack, Stack::new(Amber, 2));
            if edition == 1 {
                assert_eq!(game.drops[0].vel, Vec3::ZERO);
                assert_eq!(game.drops[0].age, 0.);
                assert_eq!(game.prefs.volume, Settings::default().volume);
            } else {
                assert_eq!(game.drops[0].vel, Vec3::new(1.75, 2., -3.));
                assert_eq!(game.drops[0].age, 1.55);
                assert_eq!(game.away[2][0].stack, Stack::new(Pearl, 4));
                assert_eq!(game.prefs.volume, 47);
            }
            game.pack.slots[0].wear = 32;
            write(&base, &mut game)?;
            assert_eq!(game.classic_slots[creative as usize], Some(true));
            let migrated = read(&archived(&base, creative))?;
            let saved: Snapshot = serde_json::from_slice(&migrated)?;
            assert_eq!(saved.revision, SCHEMA);
            assert!(saved.is_classic());
            game.title();
            game.classic_menu = true;
            start(&base, &mut game, creative)?;
            assert_eq!(game.pack.slots[0].wear, 32);
            assert!(game.world.legacy());
            assert_eq!(read(&initial)?, bytes);
            assert_eq!(read(&file(&base, creative))?, ordinary);
            // Rollback: the historical reader still sees its original bytes.
            let old: Snapshot = serde_json::from_slice(&read(&initial)?)?;
            assert_eq!(old.revision, 1);
            assert_eq!(old.pack.slots[0].wear, 27);
            std::fs::remove_dir_all(base)?;
        }
        Ok(())
    }
    #[test]
    fn future_and_simultaneous_writers_never_lose_data() -> Result<()> {
        let base = PathBuf::from("target").join(format!(
            "cairncurrent-newer-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&base)?;
        let mut a = Game::new(SEED, false);
        let mut b = Game::new(21, true);
        write(&base, &mut a)?;
        start(&base, &mut b, false)?;
        a.played += 3.;
        write(&base, &mut a)?;
        let path = file(&base, false);
        let before = read(&path)?;
        assert!(write(&base, &mut b).is_err());
        assert_eq!(read(&path)?, before);
        rescue(&base, &b)?;
        let rescue_file = std::fs::read_dir(base.join(DIRECTORY))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("recovered-")
            })
            .unwrap();
        let recovered: Snapshot = serde_json::from_slice(&read(&rescue_file)?)?;
        assert_eq!(recovered.played, b.played);
        assert_eq!(read(&path)?, before);
        let newer = br#"{"revision":120,"future_data":"do not clobber"}"#;
        std::fs::write(&path, newer)?;
        assert!(
            start(&base, &mut a, false)
                .unwrap_err()
                .to_string()
                .contains("Newer voyage")
        );
        assert!(write(&base, &mut a).is_err());
        assert_eq!(read(&path)?, newer);
        std::fs::remove_dir_all(base)?;
        Ok(())
    }
    #[test]
    fn both_rails_can_release_a_persisted_latch_but_never_crush_the_player() -> Result<()> {
        let mut a = Game::new(SEED, false);
        let b = glam::ivec3(0, 16, 3);
        let t = b + glam::IVec3::Y;
        a.world.edit(b, Iris);
        a.world.edit(t, Iris);
        a.player.face(t.as_vec3() + Vec3::splat(0.5));
        a.click(false, true);
        assert!(a.focus.is_some_and(|h| h.p == t));
        assert_eq!(a.world.get(b), IrisOpen);
        assert_eq!(a.world.get(t), IrisOpen);
        assert!(!a.keys.right);
        a.click(false, false);
        a.choir_step(0.3);
        let snapshot = Snapshot::gather(&a);
        assert!(!snapshot.choir.valid(&snapshot.edits, 12));
        let source = serde_json::to_vec(&snapshot)?;
        let mut reopened = Game::new(72, false);
        serde_json::from_slice::<Snapshot>(&source)?.restore(&mut reopened, false)?;
        reopened.choir_step(0.3);
        assert_eq!(reopened.world.get(b), IrisOpen);
        assert_eq!(reopened.world.get(t), IrisOpen);
        reopened
            .player
            .face(b.as_vec3() + Vec3::new(0.034, 0.44, 0.984));
        reopened.click(false, true);
        assert!(reopened.focus.is_some_and(|h| h.p == b));
        assert_eq!(reopened.choir.unit(reopened.site(t)).dial, 0);
        reopened.click(false, false);
        let original = reopened.player.p;
        reopened.player.p = b.as_vec3() + Vec3::new(0.5, 0.001, 0.5);
        reopened.choir_step(1.);
        assert_eq!(reopened.world.get(b), IrisOpen);
        assert_eq!(reopened.world.get(t), IrisOpen);
        assert!(!reopened.player.blocked(&reopened.world));
        reopened.player.p = original;
        reopened.choir_step(0.125);
        assert_eq!(reopened.world.get(b), Iris);
        assert_eq!(reopened.world.get(t), Iris);
        assert!(
            reopened
                .choir
                .archive()
                .valid(&Snapshot::gather(&reopened).edits, 12)
        );
        Ok(())
    }
    #[test]
    fn hiding_help_and_remapping_fields_survive_a_copy_without_exposing_guides_on_older_editions()
    -> Result<()> {
        use winit::keyboard::KeyCode::F2;
        let mut g = Game::new(SEED, false);
        assert!(!g.prefs.hints);
        g.press(F2, true);
        g.press(F2, false);
        assert!(g.prefs.hints);
        let bytes = serde_json::to_vec(&Snapshot::gather(&g))?;
        let mut a = Game::new(56, false);
        serde_json::from_slice::<Snapshot>(&bytes)?.restore(&mut a, false)?;
        assert!(a.prefs.hints);
        serde_json::from_slice::<Snapshot>(include_bytes!(
            "../tests/fixtures/p12-expedition.json"
        ))?
        .restore(&mut a, false)?;
        assert!(!a.prefs.hints);
        Ok(())
    }
    #[test]
    fn copied_clock_keeps_held_edges_queued_notes_and_rejects_bad_tunings() -> Result<()> {
        use crate::sim::Cue;
        use winit::keyboard::KeyCode::ShiftLeft;
        let mut a = Game::new(SEED, false);
        let tap = glam::ivec3(1, 16, 4);
        let pipe = tap + glam::IVec3::X;
        let lens = tap - glam::IVec3::X;
        for (p, k) in [(tap, Tap), (pipe, Pipe), (lens, Lens)] {
            a.world.edit(p, k);
        }
        a.configure(pipe, Pipe);
        a.configure(pipe, Pipe);
        a.press(ShiftLeft, true);
        for _ in 0..3 {
            a.configure(pipe, Pipe);
        }
        a.press(ShiftLeft, false);
        a.configure(tap, Tap);
        a.choir_step(0.19);
        assert_eq!(a.world.get(lens), LensOn);
        let snap = Snapshot::gather(&a);
        let data = serde_json::to_vec(&snap)?;
        let mut b = Game::new(72, false);
        serde_json::from_slice::<Snapshot>(&data)?.restore(&mut b, false)?;
        assert_eq!(b.choir.archive(), a.choir.archive());
        assert_eq!(b.world.devices, a.world.devices);
        b.choir_step(0.3);
        assert_eq!(b.choir.heard, 0);
        b.choir_step(0.125);
        assert_eq!(b.choir.heard, 1);
        assert!(b.cues.contains(&Cue::Pipe(2)));
        b.choir_step(1.);
        assert_eq!(b.choir.heard, 1);
        assert_eq!(b.world.get(lens), LensOn);
        let mut bad: serde_json::Value = serde_json::from_slice(&data)?;
        bad["choir"]["units"][0][1]["dial"] = serde_json::json!(12);
        assert!(
            serde_json::from_value::<Snapshot>(bad)?
                .check(false)
                .is_err()
        );
        Ok(())
    }
    #[test]
    fn provisioner_disk_roundtrip_does_not_repeat_an_edge_or_a_firing() -> Result<()> {
        use glam::{IVec3, ivec3};
        use winit::keyboard::KeyCode::ShiftLeft;
        let base = PathBuf::from("target").join(format!(
            "cairncurrent-depot-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&base)?;
        let mut a = Game::new(SEED, false);
        let x = IVec3::X;
        let p = ivec3(1, 32, 1);
        let tap = p + IVec3::Z + x;
        let power = tap + x * 2;
        for (i, k) in [Store, Chute, Hearth, Chute, Store].into_iter().enumerate() {
            assert!(a.world.edit(p + x * i as i32, k));
        }
        for at in [tap, power] {
            assert!(a.world.edit(at, Tap));
        }
        let src = a.site(p);
        let kiln = a.site(p + x * 2);
        let dst = a.site(p + x * 4);
        let mut input = vec![Stack::default(); LOCKER];
        input[0] = Stack::new(Berry, 14);
        input[1] = Stack::new(Poppy, 2);
        a.lockers.insert(src, input);
        a.press(ShiftLeft, true);
        for _ in 0..3 {
            a.configure(p + x, Chute);
        }
        a.press(ShiftLeft, false);
        a.configure(tap, Tap);
        a.choir_step(0.16);
        a.fire_step(1.);
        assert_eq!(a.choir.shipped, 1);
        assert!(a.fires[&kiln].automated);
        a.atlas.pin = Some(43);
        write(&base, &mut a)?;
        let mut b = Game::new(72, false);
        start(&base, &mut b, false)?;
        assert_eq!(b.atlas.pin, Some(43));
        assert_eq!(a.fires, b.fires);
        assert_eq!(a.choir.archive(), b.choir.archive());
        assert_eq!(a.lockers, b.lockers);
        assert!(b.choir.parcels.is_empty());
        b.fire_step(2.);
        b.configure(power, Tap);
        b.choir_step(0.24);
        assert_eq!(b.choir.shipped, 2);
        assert!(b.fires.is_empty());
        assert_eq!(b.lockers[&dst][0], Stack::new(Meal, 3));
        write(&base, &mut b)?;
        let mut c = Game::new(17, true);
        start(&base, &mut c, false)?;
        c.choir_step(8.);
        assert_eq!(c.choir.shipped, 2);
        assert!(c.fires.is_empty());
        assert_eq!(c.lockers[&src][0], Stack::new(Berry, 9));
        assert_eq!(c.lockers[&src][1], Stack::new(Poppy, 1));
        assert_eq!(c.lockers[&dst][0], Stack::new(Meal, 3));
        c.configure(tap, Tap);
        c.choir_step(0.125);
        c.configure(tap, Tap);
        c.choir_step(0.125);
        assert_eq!(c.choir.shipped, 3);
        assert_eq!(c.lockers[&src][0], Stack::new(Berry, 4));
        let mut bad = Snapshot::gather(&c);
        bad.jobs[0].1.stock.n = 4;
        assert!(bad.check(false).is_err());
        let mut wrong = serde_json::to_value(Snapshot::gather(&c))?;
        let ctrl = wrong["choir"]["units"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r[0] == serde_json::json!([0, 2, 32, 1]))
            .unwrap();
        // The last valid filter in version 12 is Bellglass (8). That
        // same value must still fail closed when reading earlier copies.
        ctrl[1]["delay"] = serde_json::json!(8);
        let mut current = serde_json::from_value::<Snapshot>(wrong.clone())?;
        current.check(false)?;
        current.narrow_for_legacy_test();
        current.revision = 11;
        assert!(current.check(false).is_err());
        for r in wrong["choir"]["units"].as_array_mut().unwrap() {
            if r[0] == serde_json::json!([0, 2, 32, 1]) {
                r[1]["delay"] = serde_json::json!(crate::supply::FILTERS);
            }
        }
        assert!(
            serde_json::from_value::<Snapshot>(wrong)?
                .check(false)
                .is_err()
        );
        std::fs::remove_dir_all(base)?;
        Ok(())
    }
    #[test]
    fn firing_and_seedlings_keep_their_stage_across_reload() -> Result<()> {
        use crate::sim::Action;
        let mut a = Game::new(SEED, false);
        let kiln = glam::ivec3(1, 16, 4);
        let bed = glam::ivec3(1, 16, 1);
        assert!(a.world.edit(kiln, Hearth));
        a.pack.add(Stack::new(Vein, 1));
        a.action(Action::Craft(15), false);
        a.fire_step(1.);
        assert!(a.world.edit(bed, Seedling));
        a.garden.insert(a.site(bed), 38);
        let mut b = Game::new(72, false);
        let data = serde_json::to_vec(&Snapshot::gather(&a))?;
        let deserialized: Snapshot = serde_json::from_slice(&data)?;
        deserialized.restore(&mut b, false)?;
        assert_eq!(a.fires, b.fires);
        assert_eq!(a.garden, b.garden);
        assert_eq!(b.pack.count(Bar), 0);
        b.fire_step(4.);
        assert_eq!(b.pack.count(Bar), 3);
        assert!(b.fires.is_empty());
        Ok(())
    }
    #[test]
    fn shelves_keep_the_last_chart_and_new_channels_independent() -> Result<()> {
        let base = PathBuf::from("target").join(format!(
            "cairncurrent-shelves-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let prior = previous(&base, false, false, 3);
        let specimen = include_bytes!("../tests/fixtures/p3-expedition.json");
        std::fs::create_dir_all(prior.parent().unwrap())?;
        std::fs::write(&prior, specimen)?;
        let mut g = Game::new(SEED, false);
        for pass in 0..2 {
            for book in [1, 3, 2, 0] {
                g.title();
                g.action(crate::sim::Action::Shelf(book), false);
                let path = shelf_path(&base, g.shelf);
                scan(&path, &mut g);
                assert_eq!(
                    g.upgrade_from,
                    [(pass == 0 && book == 0).then_some(3), None]
                );
                assert_eq!(g.available, [pass != 0, false]);
                start(&path, &mut g, false)?;
                assert_eq!(g.shelf, book);
                assert_eq!(
                    g.world.edition,
                    if book == 0 {
                        Edition::Survey
                    } else {
                        crate::chart_house::generation(SEED)
                    }
                );
                if pass == 0 {
                    g.prefs.volume = 31 + book as u8;
                    write(&path, &mut g)?;
                } else {
                    assert_eq!(g.prefs.volume, 31 + book as u8);
                }
                g.action(crate::sim::Action::Shelf((book + 1) % 4), false);
                assert_eq!(g.shelf, book, "Cannot redirect an open session");
                assert_eq!(std::fs::read(&prior)?, specimen);
            }
        }
        Ok(())
    }
    #[test]
    fn third_survey_writer_is_copy_only_and_preserves_a_working_kiln() -> Result<()> {
        for (creative, bytes) in [
            (
                false,
                &include_bytes!("../tests/fixtures/p3-expedition.json")[..],
            ),
            (
                true,
                &include_bytes!("../tests/fixtures/p3-workshop.json")[..],
            ),
        ] {
            let base = PathBuf::from("target").join(format!(
                "cairncurrent-third-{}-{}-{creative}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            let prior = previous(&base, creative, false, 3);
            std::fs::create_dir_all(prior.parent().unwrap())?;
            std::fs::write(&prior, bytes)?;
            let mut g = Game::new(SEED, !creative);
            g.title();
            scan(&base, &mut g);
            assert!(
                g.upgrade_from[creative as usize] == Some(3) && !g.available[creative as usize]
            );
            assert_eq!(g.classic_slots, [None, None]);
            start(&base, &mut g, creative)?;
            assert_eq!(g.world.edition, Edition::Survey);
            assert_eq!(g.pack.slots[0].wear, 27);
            assert_eq!(g.prefs.volume, 47);
            assert_eq!(g.drops[0].stack, Stack::new(Amber, 2));
            assert_eq!(g.away[2][0].stack, Stack::new(Pearl, 4));
            assert_eq!(g.lockers[&[0, -2, 17, -2]][0], Stack::new(Glint, 3));
            assert_eq!(g.garden[&[0, 1, 16, 1]], 38);
            assert_eq!(g.fires.is_empty(), creative);
            if !creative {
                g.fire_step(4.0);
                assert_eq!(g.pack.count(Bar), 3);
            }
            g.pack.slots[0].wear = 51;
            write(&base, &mut g)?;
            assert!(g.upgrade_from[creative as usize].is_none() && g.available[creative as usize]);
            let current = file(&base, creative);
            let fresh: Snapshot = serde_json::from_slice(&read(&current)?)?;
            assert_eq!(fresh.revision, SCHEMA);
            assert!(fresh.jobs.is_empty());
            start(&base, &mut g, creative)?;
            assert_eq!(g.pack.slots[0].wear, 51);
            assert_eq!(g.world.edition, Edition::Survey);
            let future = br#"{"revision":120}"#;
            std::fs::write(&current, future)?;
            assert!(
                start(&base, &mut g, creative)
                    .unwrap_err()
                    .to_string()
                    .contains("Newer voyage")
            );
            assert!(write(&base, &mut g).is_err());
            assert_eq!(read(&current)?, future);
            assert_eq!(read(&prior)?, bytes);
            std::fs::remove_dir_all(&base)?;
        }
        Ok(())
    }
    #[test]
    fn fourth_chart_at_sea_takes_priority_and_never_mutates_a_prior_shelf() -> Result<()> {
        for (creative, v3, v4) in [
            (
                false,
                &include_bytes!("../tests/fixtures/p3-expedition.json")[..],
                &include_bytes!("../tests/fixtures/p4-expedition.json")[..],
            ),
            (
                true,
                &include_bytes!("../tests/fixtures/p3-workshop.json")[..],
                &include_bytes!("../tests/fixtures/p4-workshop.json")[..],
            ),
        ] {
            let outer = PathBuf::from("target").join(format!(
                "cairncurrent-fourth-{}-{}-{creative}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            let base = shelf_path(&outer, 3);
            let earlier = previous(&base, creative, false, 3);
            let latest = previous(&base, creative, false, 4);
            for (p, bytes) in [(&earlier, v3), (&latest, v4)] {
                std::fs::create_dir_all(p.parent().unwrap())?;
                std::fs::write(p, bytes)?;
            }
            let mut g = Game::new(SEED, !creative);
            g.shelf = 3;
            g.title();
            scan(&base, &mut g);
            assert_eq!(g.upgrade_from[creative as usize], Some(4));
            assert!(!g.available[creative as usize]);
            // Never silently fall back to older progress if the latest
            // copy exists but cannot be read or belongs to a newer build.
            std::fs::write(&latest, br#"{"revision":120}"#)?;
            assert!(
                start(&base, &mut g, creative)
                    .unwrap_err()
                    .to_string()
                    .contains("Newer voyage")
            );
            assert_eq!(g.shelf, 3);
            assert_eq!(g.pane, Pane::Title);
            assert!(!file(&base, creative).exists());
            std::fs::write(&latest, v4)?;
            start(&base, &mut g, creative)?;
            assert_eq!(g.world.edition, Edition::Channel);
            assert_eq!(g.shelf, 3);
            assert_eq!(g.pane, Pane::Play);
            assert!(g.log.aboard && g.log.reefed && !g.log.camera);
            assert_eq!(g.log.marks, 3);
            assert_eq!(g.log.sailed, 48.5);
            assert_eq!(g.log.pin, Some([-34, -42]));
            assert_eq!(g.pack.count(Skiff), 1);
            assert_eq!(g.fires.is_empty(), creative);
            assert_eq!(g.lockers[&[0, -2, 17, -2]][0], Stack::new(Glint, 3));
            assert_eq!(g.away[2][0].stack, Stack::new(Pearl, 4));
            assert_eq!(g.garden[&[0, 1, 16, 1]], 38);
            g.log.pin = Some([22, -76]);
            write(&base, &mut g)?;
            assert!(g.available[creative as usize] && g.upgrade_from[creative as usize].is_none());
            let snap: Snapshot = serde_json::from_slice(&read(&file(&base, creative))?)?;
            assert_eq!(snap.revision, SCHEMA);
            start(&base, &mut g, creative)?;
            assert_eq!(g.log.pin, Some([22, -76]));
            assert_eq!(g.pack.count(Skiff), 1);
            assert!(g.log.aboard);
            assert_eq!(read(&earlier)?, v3);
            assert_eq!(read(&latest)?, v4);
            assert!(!file(&outer, creative).exists());
        }
        Ok(())
    }
    #[test]
    fn fifth_writer_preserves_a_pending_reed_from_an_older_sailing_chart() -> Result<()> {
        for (creative, v4, v5) in [
            (
                false,
                &include_bytes!("../tests/fixtures/p4-expedition.json")[..],
                &include_bytes!("../tests/fixtures/p5-expedition.json")[..],
            ),
            (
                true,
                &include_bytes!("../tests/fixtures/p4-workshop.json")[..],
                &include_bytes!("../tests/fixtures/p5-workshop.json")[..],
            ),
        ] {
            let outer = PathBuf::from("target").join(format!(
                "cairncurrent-fifth-{}-{}-{creative}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            let base = shelf_path(&outer, 1);
            let earlier = previous(&base, creative, false, 4);
            let latest = previous(&base, creative, false, 5);
            for (p, bytes) in [(&earlier, v4), (&latest, v5)] {
                std::fs::create_dir_all(p.parent().unwrap())?;
                std::fs::write(p, bytes)?;
            }
            let mut g = Game::new(SEED, !creative);
            g.shelf = 1;
            g.title();
            scan(&base, &mut g);
            assert_eq!(g.upgrade_from[creative as usize], Some(5));
            std::fs::write(&latest, br#"{"revision":120}"#)?;
            assert!(
                start(&base, &mut g, creative)
                    .unwrap_err()
                    .to_string()
                    .contains("Newer voyage")
            );
            assert_eq!(g.pane, Pane::Title);
            assert!(!file(&base, creative).exists());
            std::fs::write(&latest, v5)?;
            start(&base, &mut g, creative)?;
            assert_eq!(g.shelf, 1);
            assert!(g.log.aboard && g.log.reefed && !g.log.camera);
            assert_eq!(g.log.marks, 3);
            assert_eq!(g.pack.count(Grips), 1);
            assert_eq!(g.pack.count(Skiff), 1);
            assert_eq!(g.fires.is_empty(), creative);
            assert_eq!(g.garden[&[0, 1, 16, 1]], 38);
            assert_eq!(g.lockers[&[0, -2, 17, -2]][0], Stack::new(Glint, 3));
            let pipe = [0, 2, 16, 5];
            let reed = g.choir.unit(pipe);
            assert_eq!(
                (reed.dial, reed.delay, reed.held, reed.wait),
                (2, 3, true, 4)
            );
            assert_eq!(g.choir.heard, 0);
            write(&base, &mut g)?;
            start(&base, &mut g, creative)?;
            assert_eq!(g.choir.unit(pipe), reed);
            assert_eq!(g.atlas.pin, None);
            g.atlas.pin = Some(42);
            g.world.fill(7);
            assert_eq!(g.world.get(glam::ivec3(0, 16, 5)), LensOn);
            g.choir_step(0.30);
            assert_eq!(g.choir.heard, 0);
            g.choir_step(0.125);
            assert_eq!(g.choir.heard, 1);
            g.choir_step(1.);
            assert_eq!(g.choir.heard, 1);
            write(&base, &mut g)?;
            let snap: Snapshot = serde_json::from_slice(&read(&file(&base, creative))?)?;
            assert_eq!(snap.revision, SCHEMA);
            assert_eq!(snap.recipe_pin, Some(42));
            start(&base, &mut g, creative)?;
            assert_eq!(g.atlas.pin, Some(42));
            let mut bad = Snapshot::gather(&g);
            bad.recipe_pin = Some(u16::MAX);
            assert!(bad.restore(&mut g, creative).is_err());
            assert_eq!(g.atlas.pin, Some(42));
            assert_eq!(read(&latest)?, v5);
            assert_eq!(read(&earlier)?, v4);
            assert!(!file(&outer, creative).exists());
            std::fs::remove_dir_all(outer)?;
        }
        Ok(())
    }
    #[test]
    fn v3_legacy_copy_takes_priority_over_pre_migration_original() -> Result<()> {
        let base = PathBuf::from("target").join(format!(
            "cairncurrent-early3-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let prior = previous(&base, false, true, 3);
        std::fs::create_dir_all(prior.parent().unwrap())?;
        let original_file = original(&base, false);
        let old = include_bytes!("../tests/fixtures/p2-expedition.json");
        std::fs::write(&original_file, old)?;
        let mut v3: Snapshot = serde_json::from_slice(old)?;
        v3.revision = 3;
        v3.edition = Some(Edition::Early);
        v3.pack.slots[0].wear = 48;
        let rolled = serde_json::to_vec(&v3)?;
        std::fs::write(&prior, &rolled)?;
        let mut g = Game::new(SEED, false);
        g.title();
        scan(&base, &mut g);
        assert_eq!(g.classic_slots, [Some(false), None]);
        g.classic_menu = true;
        start(&base, &mut g, false)?;
        assert_eq!(g.pack.slots[0].wear, 48);
        assert!(g.world.legacy());
        g.pack.slots[0].wear = 58;
        write(&base, &mut g)?;
        assert_eq!(g.classic_slots, [Some(true), None]);
        start(&base, &mut g, false)?;
        assert_eq!(g.pack.slots[0].wear, 58);
        assert_eq!(read(&prior)?, rolled);
        assert_eq!(read(&original_file)?, old);
        std::fs::remove_dir_all(&base)?;
        Ok(())
    }
    #[test]
    fn provisioner_at_both_poles_can_walk_and_finish_a_single_batch_in_a_new_slot() -> Result<()> {
        use winit::keyboard::KeyCode::KeyS;
        for (mode, bytes) in [
            (
                false,
                include_bytes!("../tests/fixtures/p6-expedition.json").as_slice(),
            ),
            (
                true,
                include_bytes!("../tests/fixtures/p6-workshop.json").as_slice(),
            ),
        ] {
            let base = PathBuf::from("target").join(format!(
                "cairncurrent-sixth-{}-{}-{mode}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            let older = previous(&base, mode, false, 5);
            let latest = previous(&base, mode, false, 6);
            std::fs::create_dir_all(older.parent().unwrap())?;
            std::fs::create_dir_all(latest.parent().unwrap())?;
            std::fs::write(&older, b"not a fallback")?;
            std::fs::write(&latest, bytes)?;
            let q = if mode { -1_999_936i32 } else { 1_999_936 };
            let mut g = Game::new(SEED, !mode);
            scan(&base, &mut g);
            assert_eq!(g.upgrade_from[mode as usize], Some(6));
            start(&base, &mut g, mode)?;
            assert_eq!(g.player.p, Vec3::new(q as f32, 92.001, q as f32));
            assert_eq!(g.player.carry, Vec3::ZERO);
            assert_eq!(g.pane, Pane::Play);
            assert_eq!(g.atlas.pin, Some(43));
            assert_eq!(g.choir.shipped, 1);
            let kiln = [0, q + 3, 92, q + 1];
            let end = [0, q + 5, 92, q + 1];
            assert!(g.fires[&kiln].automated);
            assert_eq!(g.away[2][0].stack, Stack::new(Pearl, 4));
            g.press(KeyS, true);
            for _ in 0..79 {
                g.tick(crate::sim::STEP);
            }
            g.press(KeyS, false);
            assert!(g.player.p.z - q as f32 > 2.);
            let first = g.player.carry;
            assert!(first.z.abs() > 0.0001 && first.z.abs() <= 0.0625);
            write(&base, &mut g)?;
            let file7 = file(&base, mode);
            assert!(file7.is_file());
            start(&base, &mut g, mode)?;
            assert_eq!(g.player.carry, first);
            g.fire_step(1.);
            g.configure(glam::ivec3(q + 4, 92, q + 2), Tap);
            g.choir_step(0.25);
            assert_eq!(g.choir.shipped, 2);
            assert_eq!(g.lockers[&end][0], Stack::new(Meal, 3));
            write(&base, &mut g)?;
            start(&base, &mut g, mode)?;
            g.choir_step(3.);
            assert_eq!(g.choir.shipped, 2);
            assert!(g.fires.is_empty());
            assert_eq!(g.lockers[&end][0], Stack::new(Meal, 3));
            assert_eq!(g.atlas.pin, Some(43));
            assert_eq!(read(&latest)?, bytes);
            assert_eq!(read(&older)?, b"not a fallback");
            let mut invalid = Snapshot::gather(&g);
            invalid.carry[2] = 0.51;
            assert!(invalid.check(mode).is_err());
            invalid.carry = [0., 0.00002, 0.];
            assert!(invalid.check(mode).is_err());
            std::fs::remove_dir_all(&base)?;
        }
        Ok(())
    }
    #[test]
    fn underway_and_finished_songs_round_trip_without_a_second_hull() -> Result<()> {
        let mut g = Game::new(SEED, false);
        g.pack.add(Stack::new(Skiff, 1));
        g.player.p = Vec3::new(0.5, 4., -25.5);
        g.launch();
        assert!(g.log.aboard);
        g.log.pin = Some([4, -17]);
        g.log.sailed = 3.25;
        g.solved = true;
        g.log.marks = 7;
        g.log.raised = true;
        let mut other = Game::new(SEED, true);
        let snap = Snapshot::gather(&g);
        let copy: Snapshot = serde_json::from_slice(&serde_json::to_vec(&snap)?)?;
        copy.restore(&mut other, false)?;
        assert_eq!(other.log, g.log);
        assert!(other.log.aboard);
        assert_eq!(other.pack.count(Skiff), 1);
        assert!(!crate::sim::blocked(&other.world, other.player.p));
        let mut snap = snap;
        snap.log.marks = 5;
        assert!(snap.check(false).is_err());
        snap.log.raised = false;
        snap.pack = Pack::blank();
        assert!(snap.check(false).is_err());
        Ok(())
    }
    #[test]
    fn loading_a_p6_rounded_edge_is_not_a_death_or_an_escape() -> Result<()> {
        for q in [-1_999_872, 1_999_872] {
            for axis in [0, 2] {
                let mut g = Game::new(SEED, false);
                g.world.cross(Realm::Sound, key(q, q));
                let mut wall = glam::ivec3(q, 92, q);
                wall[axis] -= 1;
                g.player.p = Vec3::new(q as f32 + 0.5, 92.001, q as f32 + 0.5);
                g.player.p[axis] -= 0.25;
                assert!(g.world.edit(wall, Boards));
                // Edition 6 rounded .25 - .294 up to the face, so this was
                // a legal save. A modern solver sees the extra 44 mm.
                assert!(g.player.blocked(&g.world));
                let mut snap = Snapshot::gather(&g);
                snap.narrow_for_legacy_test();
                snap.revision = 6;
                let mut out = Game::new(SEED, false);
                snap.restore(&mut out, false)?;
                assert_eq!(out.pane, Pane::Play);
                assert_eq!(out.world.get(wall), Boards);
                assert!(!out.player.blocked(&out.world));
                assert!((out.player.carry[axis] - 0.0442).abs() < 0.0001);
                let carry = out.player.carry;
                Snapshot::gather(&out).restore(&mut out, false)?;
                assert_eq!(out.player.carry, carry);
                assert_eq!(out.pane, Pane::Play);
                // Current data is never granted a free move through a wall.
                Snapshot::gather(&g).restore(&mut out, false)?;
                assert_eq!(out.pane, Pane::Lost);
                let mut bad = Snapshot::gather(&g);
                bad.narrow_for_legacy_test();
                bad.revision = 6;
                bad.health = 0.;
                bad.restore(&mut out, false)?;
                assert_eq!(out.pane, Pane::Lost);
            }
        }
        Ok(())
    }
    #[test]
    fn open_worktable_reloads_the_reserved_slots_once_and_once_only() -> Result<()> {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.pack.grid[8] = Stack::new(Amber, 3);
        g.pack.hand = Stack::new(Cedar, 2);
        let mut snap = Snapshot::gather(&g);
        let bytes = serde_json::to_vec(&snap)?;
        snap.revision = 12;
        snap.narrow_for_legacy_test();
        assert!(snap.check(false).is_err());
        let next: Snapshot = serde_json::from_slice(&bytes)?;
        next.restore(&mut g, false)?;
        assert_eq!(g.pack.count(Amber), 3);
        assert!(g.pack.grid.iter().all(|s| s.empty()));
        assert_eq!(g.pack.hand.n, 2);
        g.open(Pane::Pack);
        g.open(Pane::Play);
        assert!(g.pack.hand.empty());
        assert_eq!(g.pack.count(Cedar), 2);
        for _ in 0..2 {
            Snapshot::gather(&g).restore(&mut g, false)?;
            assert_eq!(g.pack.count(Cedar), 2);
            assert_eq!(g.pack.count(Amber), 3);
        }
        Ok(())
    }
    #[test]
    fn backdated_district_exports_and_dials_are_not_old_charts() -> Result<()> {
        let mut g = Game::new(SEED, false);
        let p = glam::ivec3(5, 16, -4);
        g.world.edit(p, Chute);
        g.choir.units.entry(g.site(p)).or_default().delay = 8;
        let old = |g: &Game| {
            let mut s = Snapshot::gather(g);
            s.narrow_for_legacy_test();
            s.revision = 12;
            s
        };
        old(&g).check(false)?;
        for (i, &item) in crate::catalogue::ALL.iter().enumerate().take(109).skip(81) {
            assert!(item.worked());
            let mut snapshot = old(&g);
            snapshot.pack.slots[i % 8] = Stack::new(item, 1);
            assert!(snapshot.check(false).is_err());
            let mut snapshot = old(&g);
            snapshot.edits[0].push(([0, 16, 5], item));
            assert!(snapshot.check(false).is_err());
        }
        let mut snap = old(&g);
        snap.edition = Some(Edition::Districts(None));
        assert!(snap.check(false).is_err());
        let mut snap = old(&g);
        snap.recipe_pin = Some(47);
        assert!(snap.check(false).is_err());
        for v in 9..crate::supply::FILTERS {
            g.choir.units.entry(g.site(p)).or_default().delay = v;
            assert!(old(&g).check(false).is_err());
            let full = Snapshot::gather(&g);
            full.check(false)?;
            let bytes = serde_json::to_vec(&full)?;
            let mut copy = Game::new(SEED, false);
            serde_json::from_slice::<Snapshot>(&bytes)?.restore(&mut copy, false)?;
            assert_eq!(copy.choir.unit(copy.site(p)).delay, v);
        }
        Ok(())
    }
    #[test]
    fn old_full_coffers_get_empty_last_columns_and_no_truncation() -> Result<()> {
        let mut g = Game::new(SEED, false);
        let mut snap = Snapshot::gather(&g);
        snap.narrow_for_legacy_test();
        snap.revision = 12;
        let key = [0, 5, 16, -4];
        let old: Vec<_> = (1..=24).map(|n| Stack::new(Boards, n)).collect();
        snap.coffers.push((key, old.clone()));
        snap.restore(&mut g, false)?;
        for (i, &item) in old.iter().enumerate() {
            assert_eq!(g.lockers[&key][i + i / 8], item)
        }
        for i in [8, 17, 26] {
            assert!(g.lockers[&key][i].empty())
        }
        let mut bad = Snapshot::gather(&g);
        bad.revision = 12;
        bad.format = None;
        assert!(bad.check(false).is_err());
        Ok(())
    }
    #[test]
    fn invalid_save_never_overwrites_current_world() {
        let mut g = Game::new(SEED, false);
        let mut data = Snapshot::gather(&g);
        data.seed = 127;
        data.pack.selected = 999;
        assert!(data.restore(&mut g, false).is_err());
        assert_eq!(g.world.seed, SEED);
    }
}
