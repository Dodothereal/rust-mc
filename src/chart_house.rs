//! The Chart House. A survey is a measured slice of a generated world,
//! not independent illustrative noise. Its origin is the landing; the
//! uncut 64 × 64 square includes the south approach beyond the old pier.
use crate::{
    catalogue::Kind::{self, *},
    terrain::{BASE, Chunk, Edition, Realm, SEED, SIDE, TOP, hash},
    world::World,
};
use glam::ivec2;
use rayon::prelude::*;
pub const N: i32 = 64;
pub const X: i32 = -32;
pub const Z: i32 = -16;
pub const LIMIT: usize = 24;
pub const SEEDS: [u32; 4] = [SEED, 2873, 5194, 3606];
pub fn generation(_seed: u32) -> Edition {
    Edition::Districts(None)
}
pub fn default_name(seed: u32) -> String {
    if seed == SEED {
        return "Lantern Sound".to_owned();
    }
    let a = [
        "Pale", "Hushed", "White", "Old", "Copper", "Silver", "Bright", "Quiet", "Tender", "Last",
        "Long", "Windward", "Green", "Soft", "Distant", "Golden",
    ];
    let b = [
        "Reach", "Cairn", "Bay", "Point", "Haven", "Water", "Marsh", "Cut", "Grove", "Sound",
        "Bend", "Tarn", "Bar", "Bank", "Crossing", "Narrows",
    ];
    let n = hash(seed ^ 0x7d1c);
    format!("{} {}", a[(n & 15) as usize], b[((n >> 8) & 15) as usize])
}
pub fn letter(c: char) -> bool {
    c.is_alphanumeric() && (c as u32) <= 0x24f
        || matches!(c, ' ' | '-' | '’' | '\'' | '&' | '(' | ')' | '.' | '_')
}
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= LIMIT
        && s.chars().all(letter)
        && s.chars().any(|c| c.is_alphanumeric())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub h: i16,
    pub k: Kind,
    pub below: Kind,
}
impl Cell {
    fn measure(chunk: &Chunk, x: i32, z: i32) -> Self {
        let col = chunk.column(x, z);
        let Some(i) = col.iter().rposition(|&k| k != Air) else {
            return Self {
                h: BASE as i16,
                ..Default::default()
            };
        };
        Self {
            h: (BASE + i as i32) as i16,
            k: col[i],
            below: i.checked_sub(1).map_or(Air, |j| col[j]),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Survey {
    pub seed: u32,
    pub edition: Edition,
    pub cells: Vec<Cell>,
    pub(crate) voxels: Vec<Kind>,
}
impl Survey {
    pub fn column(&self, x: i32, z: i32) -> &[Kind] {
        let n = (TOP - BASE) as usize;
        let i = ((z - Z) * N + x - X) as usize * n;
        &self.voxels[i..i + n]
    }
    pub fn measure(seed: u32, edition: Edition) -> Self {
        let span = N / SIDE;
        let blocks: Vec<Chunk> = (0..span * span)
            .into_par_iter()
            .map(|i| {
                Chunk::for_chart(
                    ivec2(i % span + X / SIDE, i / span + Z / SIDE),
                    Realm::Sound,
                    seed,
                    edition,
                )
            })
            .collect();
        let mut cells = Vec::with_capacity((N * N) as usize);
        let mut voxels = Vec::with_capacity((N * N * (TOP - BASE)) as usize);
        for z in Z..Z + N {
            for x in X..X + N {
                let index = ((z - Z) / SIDE * span + (x - X) / SIDE) as usize;
                cells.push(Cell::measure(&blocks[index], x, z));
                voxels.extend_from_slice(blocks[index].column(x, z));
            }
        }
        Self {
            seed,
            edition,
            cells,
            voxels,
        }
    }
    pub fn at(&self, x: i32, z: i32) -> Cell {
        self.cells[((z - Z) * N + x - X) as usize]
    }
    /// The full sheet, including every tile hidden by the current zoom, must
    /// agree with the in-memory landing before we may persist a new chart.
    pub fn matches(&self, w: &World) -> bool {
        w.seed == self.seed
            && w.edition == self.edition
            && w.realm == Realm::Sound
            && self.cells.len() == (N * N) as usize
            && self.voxels.len() == (N * N * (TOP - BASE)) as usize
            && (Z..Z + N).all(|z| {
                (X..X + N).all(|x| {
                    w.chunks
                        .get(&crate::terrain::key(x, z))
                        .is_some_and(|chunk| {
                            Cell::measure(chunk, x, z) == self.at(x, z)
                                && chunk.column(x, z) == self.column(x, z)
                        })
                })
            })
    }
}

// The draft and the selector have no filesystem side effects. Drawing a sheet
// is a separate, positive acknowledgement: a result waiting in the worker
// queue cannot enable a blind create on the very next key stroke.
use crate::{
    save::{self, Record},
    sim::{Cue, Game, Pane},
};
use std::{
    path::Path,
    sync::mpsc::{Receiver, TryRecvError, channel},
};
use winit::keyboard::KeyCode::{self, *};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Begin(bool),
    Name,
    Seed,
    Roll,
    Target(usize),
    Rotate(i32),
    Zoom(i32),
    Cancel,
    Confirm,
}
pub struct Draft {
    pub creative: bool,
    pub shelf: usize,
    pub prior: Option<Record>,
    pub seed_text: String,
    pub name: String,
    pub field: Cmd,
    pub selected: bool,
    pub cursor: usize,
    pub turn: i32,
    pub zoom: i32,
    pub mark: usize,
    pub sheet: Option<Survey>,
    pub visible: bool,
    pending: bool,
    changed_name: bool,
    delay: f32,
}
impl Draft {
    fn new(creative: bool, shelf: usize, prior: Option<Record>) -> Self {
        let seed = prior.as_ref().map_or(SEEDS[shelf], |r| r.seed);
        let name = prior
            .as_ref()
            .map_or_else(|| default_name(seed), |r| r.name.clone());
        let field = if prior.is_some() {
            Cmd::Name
        } else {
            Cmd::Seed
        };
        let mut d = Self {
            creative,
            shelf,
            prior,
            seed_text: seed.to_string(),
            name,
            field,
            selected: true,
            cursor: 0,
            turn: 0,
            zoom: 0,
            mark: 0,
            sheet: None,
            visible: false,
            pending: false,
            changed_name: false,
            delay: 0.,
        };
        d.select(field);
        d
    }
    pub fn renaming(&self) -> bool {
        self.prior.is_some()
    }
    pub fn seed(&self) -> Option<u32> {
        if self.seed_text.len() > 10 || !self.seed_text.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        self.seed_text.parse().ok()
    }
    fn identity(&self) -> Option<(u32, Edition)> {
        let n = self.seed()?;
        Some((
            n,
            self.prior
                .as_ref()
                .map_or_else(|| generation(n), |r| r.edition),
        ))
    }
    pub fn ready(&self) -> bool {
        self.sheet
            .as_ref()
            .is_some_and(|s| Some((s.seed, s.edition)) == self.identity())
    }
    pub fn issue(&self) -> Option<&'static str> {
        if !valid_name(&self.name) {
            return Some("Name: 1–24 letters or digits, no outer spaces.");
        }
        if self.seed().is_none() {
            return Some("Seed: use 0 to 4,294,967,295.");
        }
        if let Some(record) = &self.prior {
            if self.name == record.name {
                return Some("Type a new name to rename.");
            }
            if self.seed() != Some(record.seed) {
                return Some("This chart’s seed is locked.");
            }
        }
        if !self.ready() {
            return Some("Measuring the shore…");
        }
        None
    }
    fn refresh_seed(&mut self) {
        if !self.changed_name
            && let Some(n) = self.seed()
        {
            self.name = default_name(n);
        }
        self.sheet = None;
        self.visible = false;
        self.pending = false;
        self.delay = 0.075;
    }
    fn select(&mut self, field: Cmd) {
        if field == Cmd::Seed && self.renaming() {
            return;
        }
        self.field = field;
        self.cursor = self.text().chars().count();
        self.selected = true;
    }
    fn text(&self) -> &str {
        if self.field == Cmd::Seed {
            &self.seed_text
        } else {
            &self.name
        }
    }
    fn edit(&mut self, c: Option<char>, erase_forward: bool) {
        if self.pending {
            return;
        }
        if self.field == Cmd::Seed && self.renaming() {
            return;
        }
        if let Some(ch) = c
            && !(if self.field == Cmd::Seed {
                ch.is_ascii_digit()
            } else {
                letter(ch)
            })
        {
            return;
        }
        let mut chars: Vec<_> = self.text().chars().collect();
        if self.selected {
            chars.clear();
            self.cursor = 0;
            self.selected = false;
        }
        if let Some(ch) = c {
            // The eleventh digit must never silently become a valid shorter seed.
            if chars.len() >= if self.field == Cmd::Seed { 11 } else { LIMIT } {
                return;
            }
            chars.insert(self.cursor, ch);
            self.cursor += 1;
        } else if erase_forward {
            if self.cursor < chars.len() {
                chars.remove(self.cursor);
            }
        } else if self.cursor > 0 {
            self.cursor -= 1;
            chars.remove(self.cursor);
        }
        let value = chars.into_iter().collect();
        if self.field == Cmd::Seed {
            self.seed_text = value;
            self.refresh_seed();
        } else {
            self.name = value;
            self.changed_name = true;
        }
    }
    fn roll(&mut self) {
        if self.renaming() {
            return;
        }
        let seed = self.seed().unwrap_or(SEEDS[self.shelf]);
        let mut next = hash(seed.wrapping_add(0x9e3779b9));
        if next == seed {
            next = next.wrapping_add(1);
        }
        self.seed_text = next.to_string();
        self.refresh_seed();
        self.select(Cmd::Seed);
    }
    fn accept(&mut self, sheet: Survey) {
        if self.identity() == Some((sheet.seed, sheet.edition)) {
            self.sheet = Some(sheet);
            self.visible = false;
        }
    }
}
impl Game {
    /// Text follows the owner's keyboard layout, not the American position
    /// of each key. On a German map the left-bracket key can be Ü. A real
    /// bracket character still turns the relief when entered with Option.
    pub fn desk_typing(&mut self, text: Option<&str>) -> bool {
        if self.pane != Pane::Desk || self.desk_modifier() {
            return false;
        }
        match text {
            Some("[") => self.desk_command(Cmd::Rotate(-1)),
            Some("]") => self.desk_command(Cmd::Rotate(1)),
            Some(s) if s.chars().any(letter) => self.chart_text(s),
            _ => return false,
        }
        true
    }
    pub fn chart_text(&mut self, text: &str) {
        if self.pane == Pane::Desk
            && let Some(d) = &mut self.desk
        {
            for c in text.chars() {
                d.edit(Some(c), false);
            }
        }
    }
    pub fn desk_modifier(&self) -> bool {
        [ControlLeft, ControlRight, SuperLeft, SuperRight]
            .into_iter()
            .any(|key| self.keys.has(key))
    }
    pub fn desk_key(&mut self, key: KeyCode) {
        let command = self.desk_modifier();
        let Some(d) = &mut self.desk else { return };
        let last = d.text().chars().count();
        let cmd = match key {
            Escape => Cmd::Cancel,
            Enter | NumpadEnter => Cmd::Confirm,
            Tab => {
                if d.field == Cmd::Name && !d.renaming() {
                    Cmd::Seed
                } else {
                    Cmd::Name
                }
            }
            BracketLeft => Cmd::Rotate(-1),
            BracketRight => Cmd::Rotate(1),
            ArrowUp => Cmd::Zoom(1),
            ArrowDown => Cmd::Zoom(-1),
            F2 => Cmd::Roll,
            F3 => Cmd::Target((d.mark + 1) % 4),
            KeyA if command => {
                d.select(d.field);
                return;
            }
            Backspace | Delete => {
                d.edit(None, key == Delete);
                return;
            }
            ArrowLeft | ArrowRight | Home | End => {
                d.cursor = match key {
                    Home => 0,
                    End => last,
                    ArrowLeft if d.selected || command => 0,
                    ArrowRight if d.selected || command => last,
                    ArrowLeft => d.cursor.saturating_sub(1),
                    _ => (d.cursor + 1).min(last),
                };
                d.selected = false;
                return;
            }
            _ => return,
        };
        self.desk_command(cmd);
    }
    pub fn desk_command(&mut self, cmd: Cmd) {
        if let Cmd::Begin(mode) = cmd {
            if !self.during_title
                || self.pane != Pane::Title
                || self.classic_menu
                || self.pending_start.is_some()
                || self.shelf_dirty
            {
                return;
            }
            let i = mode as usize;
            if self.upgrade_from[i].is_some() {
                self.tip("Copy the earlier chart before renaming.");
                return;
            }
            let entry = self.records[i].clone();
            if self.available[i] != entry.is_some() {
                self.tip("Cannot edit this chart. Original left untouched.");
                return;
            }
            self.notice = 0.;
            self.desk = Some(Draft::new(mode, self.shelf, entry));
            self.open(Pane::Desk);
            self.cues.push(Cue::Switch);
            return;
        }
        if self.pane != Pane::Desk {
            return;
        }
        let Some(d) = &mut self.desk else { return };
        if d.pending && cmd != Cmd::Cancel {
            return;
        }
        match cmd {
            Cmd::Begin(_) => unreachable!(),
            Cmd::Name | Cmd::Seed => d.select(cmd),
            Cmd::Roll => d.roll(),
            Cmd::Target(i) => d.mark = i.min(3),
            Cmd::Rotate(delta) => d.turn = (d.turn + delta).rem_euclid(4),
            Cmd::Zoom(delta) => d.zoom = (d.zoom + delta).clamp(0, 3),
            Cmd::Cancel => {
                self.desk = None;
                self.shelf_dirty = true;
                self.notice = 0.;
                self.open(Pane::Title);
            }
            Cmd::Confirm => {
                if !d.visible || d.issue().is_some() {
                    return;
                }
                d.pending = true;
            }
        }
        self.cues.push(Cue::Switch);
    }
}
/// At most one background request, one most-recent desired identity. A fast
/// typist never queues a work item per keystroke. Returning to the title drops
/// paint authority; the worker has no access to saves, UI or mutable world.
#[derive(Default)]
pub struct Studio {
    active: Option<Receiver<Survey>>,
}
impl Studio {
    // Capture-only fence. It neither advances simulated time nor fabricates
    // a sheet: it waits for the actual pending generation before the draw.
    pub fn settle(&mut self, g: &mut Game) -> anyhow::Result<()> {
        use anyhow::{Context, ensure};
        ensure!(
            g.pane == Pane::Desk
                && g.desk
                    .as_ref()
                    .is_some_and(|d| !d.pending && d.seed().is_some()),
            "Expected a surveyable draft"
        );
        for _ in 0..3 {
            g.desk.as_mut().unwrap().delay = 0.;
            self.advance(g, 0., None);
            if g.desk.as_ref().is_some_and(Draft::ready) {
                return Ok(());
            }
            let sheet = self
                .active
                .take()
                .context("No background measurement")?
                .recv_timeout(std::time::Duration::from_secs(5))?;
            g.desk.as_mut().unwrap().accept(sheet);
        }
        anyhow::bail!("Survey did not settle")
    }
    pub fn advance(&mut self, g: &mut Game, dt: f32, base: Option<&Path>) {
        if let Some(channel) = &self.active {
            match channel.try_recv() {
                Ok(sheet) => {
                    self.active = None;
                    if g.pane == Pane::Desk
                        && let Some(d) = &mut g.desk
                    {
                        d.accept(sheet)
                    }
                }
                Err(TryRecvError::Disconnected) => self.active = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if g.pane != Pane::Desk {
            return;
        }
        let Some(d) = &mut g.desk else { return };
        d.delay -= dt;
        if !d.ready()
            && self.active.is_none()
            && d.delay <= 0.
            && let Some((seed, edition)) = d.identity()
        {
            let (send, recv) = channel();
            self.active = Some(recv);
            rayon::spawn(move || {
                let _ = send.send(Survey::measure(seed, edition));
            });
        }
        if d.pending {
            let mut draft = g.desk.take().unwrap();
            draft.pending = false;
            if !draft.visible
                || draft.issue().is_some()
                || draft.shelf != g.shelf
                || g.shelf_dirty
                || !g.during_title
                || g.classic_menu
            {
                g.desk = Some(draft);
                return;
            }
            let result = if let Some(prior) = &draft.prior {
                base.ok_or_else(|| anyhow::anyhow!("No disk shelf"))
                    .and_then(|base| save::rename(base, draft.creative, prior, &draft.name))
                    .map(|r| {
                        g.records[draft.creative as usize] = Some(r);
                        g.open(Pane::Title);
                        g.tip("Chart renamed. Progress unchanged.");
                    })
            } else {
                save::create(
                    base,
                    g,
                    draft.creative,
                    &draft.name,
                    draft.sheet.as_ref().unwrap(),
                )
            };
            if let Err(e) = result {
                eprintln!("Chart House: {e:#}");
                g.open(Pane::Title);
                g.shelf_dirty = true;
                g.tip("Could not save this chart. Check the shelf or disk. Nothing overwritten.");
            }
        }
    }
}

impl Survey {
    pub fn landmarks(&self) -> [Option<(i32, i32)>; 4] {
        let mut places = [None; 4];
        places[0] = Some((0, 5));
        let mut score = [i32::MAX; 4];
        for z in Z..Z + N {
            for x in X..X + N {
                let k = self.at(x, z).k;
                let index = match k {
                    Cedar | Birch | Needles | Leaves => 1,
                    Bush | Fern | Flax | Rush => 2,
                    Vein | Limestone | Slate | Amber => 3,
                    _ => continue,
                };
                // First mark exposed useful finds on the southern trail, prefer
                // actual cut timber and edible shrubs to visible canopy/fibre.
                let cut = self.edition.southern(self.seed) && self.seed % 3 == 1;
                let d = x * x
                    + (z - if cut && index == 3 { 44 } else { 24 }).pow(2)
                    + if z < 12 { 2000 } else { 0 }
                    + if matches!(k, Cedar | Birch | Bush | Vein) {
                        0
                    } else {
                        800
                    };
                if d < score[index] {
                    score[index] = d;
                    places[index] = Some((x, z));
                }
            }
        }
        // Prefer a tangible trail stop, not the crown of the closest tree
        // or a bit of copper on top of a cliff. Verify the surface first.
        if self.edition.southern(self.seed) {
            let trail = crate::terrain::Trail::new(self.seed);
            let mut select = |idx: usize, x: i32, z: i32, k: Kind| {
                if self.at(x, z).k == k {
                    places[idx] = Some((x, z));
                }
            };
            let hand = trail.hand;
            match self.seed % 3 {
                1 => {
                    select(1, 2 * hand, 12, Cedar);
                    select(3, trail.track(44).0 - 2 * hand, 44, Vein);
                }
                0 => {
                    select(1, trail.track(22).0 + 2 * hand, 22, Cedar);
                    select(2, trail.track(18).0 - 2 * hand, 18, Rush);
                }
                _ => {
                    let x = trail.track(24).0;
                    select(1, x - 2 * hand, 24, Birch);
                    select(2, x + 2 * hand, 24, Bush);
                }
            }
        }
        places
    }
    pub fn district(&self) -> &'static str {
        if !self.edition.southern(self.seed) {
            return "Lantern Sound";
        }
        crate::terrain::Trail::new(self.seed).district.name()
    }
}
