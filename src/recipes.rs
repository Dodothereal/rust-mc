//! The Provisioner: a field index linked to actual recipes and station probes.
//! The plan below is advisory. Only the normal craft act debits stock or starts
//! a kiln. IDs are always indices in the append-only catalogue, never row IDs.
use crate::{
    catalogue::{
        ALL,
        Kind::{self, *},
        RECIPES,
    },
    sim::{Action, Cue, Game, Pane},
};
use winit::keyboard::KeyCode::{self, *};

pub const ROWS: usize = 8;
const HISTORY: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    All,
    Ready,
    Hand,
    Kiln,
    Loom,
}
impl Scope {
    pub const TABS: [Self; 5] = [Self::All, Self::Ready, Self::Hand, Self::Kiln, Self::Loom];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Ready => "Ready",
            Self::Hand => "Hand",
            Self::Kiln => "Kiln",
            Self::Loom => "Spindle",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Close,
    Search,
    Clear,
    Section(Scope),
    Select(usize),
    Turn(i32),
    Follow(Kind),
    Uses,
    Alternate(usize),
    Previous,
    Pin(usize),
    Make(usize),
    ShowPin,
}
#[derive(Clone, Default)]
struct Record {
    query: String,
    linked: Option<Kind>,
    scope: Scope,
    selected: usize,
}
#[derive(Default)]
pub struct Atlas {
    current: Record,
    pub editing: bool,
    pub pin: Option<u16>,
    from_kit: bool,
    history: Vec<Record>,
}
impl Atlas {
    pub fn query(&self) -> &str {
        &self.current.query
    }
    pub fn linked(&self) -> Option<Kind> {
        self.current.linked
    }
    pub fn scope(&self) -> Scope {
        self.current.scope
    }
    pub fn has_history(&self) -> bool {
        !self.history.is_empty()
    }
    pub fn opened_from_kit(&self) -> bool {
        self.from_kit
    }
    pub fn selected(&self, entries: &[usize]) -> Option<usize> {
        entries
            .iter()
            .copied()
            .find(|i| *i == self.current.selected)
            .or_else(|| entries.first().copied())
    }
    pub fn index(&self, entries: &[usize]) -> usize {
        entries
            .iter()
            .position(|&n| n == self.current.selected)
            .unwrap_or(0)
    }
    fn remember(&mut self) {
        if self.history.len() >= HISTORY {
            self.history.remove(0);
        }
        self.history.push(self.current.clone());
    }
    fn jump(&mut self, id: usize) {
        self.remember();
        self.current = Record {
            selected: id,
            ..Record::default()
        };
        self.editing = false;
    }
}
pub fn using(k: Kind) -> impl Iterator<Item = usize> {
    RECIPES.iter().enumerate().filter_map(move |(i, r)| {
        (k != Air && (r.near == k || r.parts.iter().any(|&(p, _)| p == k))).then_some(i)
    })
}
pub fn station_title(k: Kind) -> &'static str {
    if k == Air { "By hand" } else { k.name() }
}
pub fn alternatives(k: Kind) -> Vec<usize> {
    RECIPES
        .iter()
        .enumerate()
        .filter_map(|(i, r)| (r.product == k).then_some(i))
        .collect()
}
/// A direct gather route, even when a crafted conversion is also available.
pub fn field_source(k: Kind) -> Option<&'static str> {
    match k {
        Cedar => Some("Cut a cedar on the home shore."),
        Birch => Some("Cut a pale salt birch near home."),
        Stalk => Some("Harvest parasol stems in the Glassdeep."),
        Fibre => Some("Gather rushes. Each yields two fibres."),
        Amber => Some("Use a pick on the orange sunstone seams."),
        Limestone => Some("Cut the pale stone under shore soil."),
        Sand => Some("Gather shell sand on the coast."),
        Loam => Some("Dig red earth below the grass."),
        Ochre => Some("Cut an ochre bank on the coast."),
        Vein => Some("Cut native copper with a pick."),
        Glint => Some("Cut a blue crystal in the Glassdeep."),
        Poppy => Some("Pick the orange flowers near home."),
        Flax => Some("Pick pale blue star flax on the coast."),
        Berry => Some("Press F at a ripe bush for three berries."),
        Pearl => Some("Use a pick on opal in the Cloud Orchard."),
        Sward => Some("Lift sea grass from the home hills."),
        Fern => Some("Gather a sword fern on the coast."),
        Turf => Some("Harvest fern turf in woodland."),
        Glowcap => Some("Gather glowing caps in the Glassdeep."),
        Starleaf => Some("Take moon leaves in the upper orchard."),
        Slate => Some("Cut blue slate below the surface."),
        Green => Some("Salvage verdigris above the wreck ribs."),
        _ => None,
    }
}
#[derive(Clone)]
pub struct Path {
    stock: [u16; ALL.len()],
    pub missing: [u16; ALL.len()],
    pub orders: Vec<(usize, u16)>,
}
impl Path {
    fn new(g: &Game) -> Self {
        let mut stock = [0; ALL.len()];
        for item in &g.pack.slots {
            stock[item.kind as usize] += item.n;
        }
        Self {
            stock,
            missing: [0; ALL.len()],
            orders: vec![],
        }
    }
    pub fn gaps(&self) -> impl Iterator<Item = (Kind, u16)> + '_ {
        ALL.iter().filter_map(|&k| {
            (self.missing[k as usize] > 0).then_some((k, self.missing[k as usize]))
        })
    }
    fn score(&self) -> (u32, u32) {
        (
            self.missing.iter().map(|&n| u32::from(n)).sum(),
            self.orders.iter().map(|&(_, n)| u32::from(n)).sum(),
        )
    }
    fn order(&mut self, id: usize, n: u16, trail: &mut Vec<Kind>) {
        let r = &RECIPES[id];
        trail.push(r.product);
        for &(part, amt) in r.parts {
            self.need(part, amt * n, trail);
        }
        trail.pop();
        self.orders.push((id, n));
    }
    fn need(&mut self, k: Kind, mut missing: u16, trail: &mut Vec<Kind>) {
        let i = k as usize;
        let taken = missing.min(self.stock[i]);
        self.stock[i] -= taken;
        missing -= taken;
        if missing == 0 {
            return;
        }
        let mut best = None;
        if field_source(k).is_some() || trail.contains(&k) {
            let mut raw = self.clone();
            raw.missing[i] += missing;
            best = Some(raw);
        }
        // Conversion waste stays in the virtual pack and can fund another
        // branch of this order. A plank cannot be counted twice.
        if !trail.contains(&k) {
            for id in alternatives(k) {
                let n = missing.div_ceil(RECIPES[id].count);
                let mut candidate = self.clone();
                candidate.order(id, n, trail);
                candidate.stock[i] += n * RECIPES[id].count - missing;
                if best
                    .as_ref()
                    .is_none_or(|old: &Path| candidate.score() < old.score())
                {
                    best = Some(candidate);
                }
            }
        }
        if let Some(plan) = best {
            *self = plan;
        } else {
            self.missing[i] += missing;
        }
    }
    pub fn for_one(g: &Game, id: usize) -> Self {
        let mut plan = Self::new(g);
        plan.order(id, 1, &mut Vec::new());
        plan
    }
}
impl Game {
    /// Includes product, ingredients, station and one-based catalogue number.
    /// Rank direct product matches above searches that only match an input.
    pub fn atlas_rows(&self) -> Vec<usize> {
        let q = self.atlas.query().trim();
        let words: Vec<_> = q.split_ascii_whitespace().collect();
        let mut hits = Vec::new();
        for (i, r) in RECIPES.iter().enumerate() {
            let section = match self.atlas.scope() {
                Scope::All => true,
                Scope::Ready => self.can_make(i),
                Scope::Hand => r.near == Air,
                Scope::Kiln => r.near == Hearth,
                Scope::Loom => r.near == Loom,
            };
            if !section
                || self
                    .atlas
                    .linked()
                    .is_some_and(|k| r.near != k && !r.parts.iter().any(|&(p, _)| p == k))
            {
                continue;
            }
            if q.is_empty() {
                hits.push((0, i));
                continue;
            }
            if let Ok(number) = q.trim_start_matches('#').parse::<usize>() {
                if number == i + 1 {
                    hits.push((0, i));
                }
                continue;
            }
            let product = r.product.name().to_ascii_lowercase().replace('’', "'");
            let mut terms = format!("{product} {}", station_title(r.near).to_ascii_lowercase());
            for &(k, _) in r.parts {
                terms.push(' ');
                terms.push_str(&k.name().to_ascii_lowercase());
            }
            if words.iter().all(|w| terms.contains(w)) {
                let rank = if product == q {
                    0
                } else if product.starts_with(q) {
                    1
                } else if product.contains(q) {
                    2
                } else {
                    3
                };
                hits.push((rank, i));
            }
        }
        hits.sort_unstable();
        hits.into_iter().map(|(_, i)| i).collect()
    }
    pub fn can_make(&self, id: usize) -> bool {
        let Some(r) = RECIPES.get(id) else {
            return false;
        };
        self.pattern_label(id).0
            && ((r.near == Hearth && !self.creative) || self.pack.clone().make(r, true, false) > 0)
    }
    fn new_query(&mut self) {
        self.atlas.current.selected = self.atlas_rows().first().copied().unwrap_or(0);
        self.hover = Action::None;
    }
    pub fn type_query(&mut self, text: &str) {
        if self.pane != Pane::Atlas || !self.atlas.editing {
            return;
        }
        for c in text.chars() {
            if self.atlas.current.query.len() >= 28 {
                break;
            }
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '#' | '\'' | '-') {
                self.atlas.current.query.push(c.to_ascii_lowercase());
            }
        }
        self.new_query();
    }
    pub fn book_command(&mut self, cmd: Command) {
        use Command::*;
        if cmd == Open && matches!(self.pane, Pane::Play | Pane::Pack) {
            let kit = self.pane == Pane::Pack;
            let target = if kit {
                match self.nav.unwrap_or(self.hover) {
                    Action::Craft(id) => Some(id),
                    _ => None,
                }
            } else {
                self.atlas.pin.map(usize::from)
            };
            self.open(Pane::Atlas);
            self.atlas.from_kit = kit;
            self.atlas.editing = false;
            if let Some(id) = target {
                self.atlas.current = Record {
                    selected: id,
                    ..Default::default()
                };
                self.atlas.history.clear();
            }
            return;
        }
        if self.pane != Pane::Atlas {
            return;
        }
        self.atlas.editing = cmd == Search;
        let rows = self.atlas_rows();
        let chosen = self.atlas.selected(&rows);
        let at = self.atlas.index(&rows);
        match cmd {
            Open | Close => {
                if self.atlas.from_kit {
                    self.open(Pane::Pack);
                    if let Some(id) = chosen {
                        self.page = id / 6;
                        self.kit.book = true;
                        self.nav = Some(Action::Craft(id));
                    }
                } else {
                    self.open(Pane::Play);
                }
            }
            Search => {
                if self.atlas.current.linked.take().is_some() {
                    self.new_query();
                }
            }
            Uses => {
                let Some(id) = chosen else {
                    return;
                };
                let item = RECIPES[id].product;
                let Some(first) = using(item).next() else {
                    return;
                };
                self.atlas.jump(first);
                self.atlas.current.linked = Some(item);
            }
            Clear => {
                self.atlas.current.linked = None;
                self.atlas.current.query.clear();
                self.new_query();
            }
            Section(s) => {
                self.atlas.current.scope = s;
                self.new_query();
            }
            Select(id) if rows.contains(&id) => self.atlas.current.selected = id,
            Turn(n) if !rows.is_empty() => {
                let pages = rows.len().div_ceil(ROWS);
                let page = (at as i32 / ROWS as i32 + n).rem_euclid(pages as i32) as usize;
                self.atlas.current.selected = rows[(page * ROWS + at % ROWS).min(rows.len() - 1)];
            }
            Previous => {
                if let Some(token) = self.atlas.history.pop() {
                    self.atlas.current = token;
                }
            }
            ShowPin => {
                if let Some(pin) = self.atlas.pin {
                    self.atlas.jump(pin as usize);
                }
            }
            Follow(k)
                if chosen.is_some_and(|id| {
                    RECIPES[id].near == k || RECIPES[id].parts.iter().any(|&(v, _)| v == k)
                }) =>
            {
                let sources = alternatives(k);
                if let Some(id) = sources
                    .iter()
                    .copied()
                    .min_by_key(|&id| (!self.can_make(id), Path::for_one(self, id).score()))
                {
                    self.atlas.jump(id);
                } else if let Some(s) = field_source(k) {
                    self.tip(s);
                }
            }
            Alternate(id) if Some(id) == chosen => {
                let group = alternatives(RECIPES[id].product);
                if group.len() > 1 {
                    let p = group.iter().position(|&i| i == id).unwrap_or(0);
                    self.atlas.jump(group[(p + 1) % group.len()]);
                }
            }
            Pin(id) if Some(id) == chosen => {
                self.atlas.pin = if self.atlas.pin == Some(id as u16) {
                    None
                } else {
                    Some(id as u16)
                };
                self.pending_save = true;
            }
            Make(id) if Some(id) == chosen => {
                if self.can_make(id) {
                    self.action(Action::Craft(id), false);
                    let now = self.atlas_rows();
                    if !now.contains(&id) {
                        self.atlas.current.selected =
                            now.get(at).or_else(|| now.last()).copied().unwrap_or(0);
                    }
                } else {
                    let (ready, status) = self.pattern_label(id);
                    self.tip(if ready {
                        "Free a kit slot to hold the output.".to_owned()
                    } else if status.is_empty() {
                        "Check the quantities in your field kit.".to_owned()
                    } else {
                        format!("Check the station: {status}")
                    });
                }
                return;
            }
            _ => return,
        }
        self.hover = Action::None;
        self.cues.push(Cue::Switch);
    }
    pub fn book_key(&mut self, key: KeyCode) {
        use Command::*;
        if self.atlas.editing {
            match key {
                Escape | Enter | NumpadEnter => self.atlas.editing = false,
                Backspace => {
                    self.atlas.current.query.pop();
                    self.new_query();
                }
                Delete => {
                    self.atlas.current.query.clear();
                    self.new_query();
                }
                ArrowDown | ArrowUp | Tab => {
                    self.atlas.editing = false;
                    self.book_key(key);
                }
                _ => {}
            }
            return;
        }
        let rows = self.atlas_rows();
        let chosen = self.atlas.selected(&rows);
        let at = self.atlas.index(&rows);
        match key {
            KeyE | Escape | KeyL => self.book_command(Close),
            Slash | KeyF => self.book_command(Search),
            Backspace => self.book_command(Previous),
            Delete => self.book_command(Clear),
            KeyB => self.book_command(ShowPin),
            KeyU => self.book_command(Uses),
            Tab => {
                let i = Scope::TABS
                    .iter()
                    .position(|t| *t == self.atlas.scope())
                    .unwrap_or(0);
                self.book_command(Section(
                    Scope::TABS[(i + if self.keys.shift() { 4 } else { 1 }) % 5],
                ));
            }
            PageUp | PageDown | BracketLeft | BracketRight => {
                self.book_command(Turn(if matches!(key, PageUp | BracketLeft) {
                    -1
                } else {
                    1
                }))
            }
            ArrowLeft | ArrowUp | ArrowRight | ArrowDown | Home | End if !rows.is_empty() => {
                let i = match key {
                    Home => 0,
                    End => rows.len() - 1,
                    ArrowLeft | ArrowUp => (at + rows.len() - 1) % rows.len(),
                    _ => (at + 1) % rows.len(),
                };
                self.book_command(Select(rows[i]));
            }
            _ => {
                if let Some(id) = chosen {
                    match key {
                        Enter | NumpadEnter => self.book_command(Make(id)),
                        KeyP => self.book_command(Pin(id)),
                        KeyA => self.book_command(Alternate(id)),
                        KeyS if RECIPES[id].near != Air => {
                            self.book_command(Follow(RECIPES[id].near))
                        }
                        Digit1 | Digit2 | Digit3 => {
                            let at = match key {
                                Digit1 => 0,
                                Digit2 => 1,
                                _ => 2,
                            };
                            if let Some(&(k, _)) = RECIPES[id].parts.get(at) {
                                self.book_command(Follow(k));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pack::{Pack, Stack},
        terrain::SEED,
    };
    fn choose(g: &mut Game, text: &str) {
        g.book_command(Command::Search);
        g.type_query(text);
        g.book_key(Enter);
    }
    #[test]
    fn search_counts_inputs_and_stations_and_returns_to_real_kit_rows() {
        let mut g = Game::new(SEED, false);
        g.open(Pane::Pack);
        g.nav = Some(Action::Craft(16));
        g.book_command(Command::Open);
        assert!(g.pane == Pane::Atlas && g.atlas.selected(&g.atlas_rows()) == Some(16));
        choose(&mut g, "CoIL");
        assert_eq!(&g.atlas_rows()[..2], &[33, 42]);
        g.book_key(KeyA);
        assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(42));
        g.book_key(KeyP);
        assert_eq!(g.atlas.pin, Some(42));
        g.book_key(Digit1);
        assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(16));
        g.book_key(Backspace);
        g.book_key(Backspace);
        assert_eq!(g.atlas.query(), "coil");
        g.book_key(Delete);
        choose(&mut g, "#42");
        assert_eq!(g.atlas_rows(), vec![41]);
        g.book_key(Delete);
        choose(&mut g, "opper kiln");
        assert!(g.atlas_rows().contains(&15));
        assert!(g.atlas_rows().contains(&16));
        g.book_key(KeyB);
        g.book_key(Escape);
        assert!(g.pane == Pane::Pack && g.page == 7 && g.nav == Some(Action::Craft(42)));
        g.open(Pane::Play);
        g.book_command(Command::Open);
        assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(42));
        g.book_key(KeyP);
        assert_eq!(g.atlas.pin, None);
        g.book_key(KeyL);
        assert_eq!(g.pane, Pane::Play);
    }
    #[test]
    fn recipes_respect_space_stations_and_actual_firing() {
        let mut g = Game::new(SEED, false);
        g.book_command(Command::Open);
        g.book_command(Command::Section(Scope::Ready));
        assert!(g.atlas_rows().is_empty());
        g.book_key(Enter);
        g.book_key(PageDown);
        g.book_key(ArrowLeft);
        g.book_key(KeyP);
        g.pack.add(Stack::new(Vein, 1));
        assert!(!g.can_make(15));
        g.world.edit(glam::ivec3(1, 16, 5), Hearth);
        assert!(g.can_make(15));
        assert_eq!(g.atlas_rows(), vec![15]);
        g.book_key(Enter);
        assert_eq!(g.pack.count(Vein), 0);
        assert_eq!(g.pack.count(Bar), 0);
        assert_eq!(g.fires.len(), 1);
        g.book_key(Enter);
        assert!(g.atlas_rows().is_empty());
        g.fire_step(8.);
        assert_eq!(g.pack.count(Bar), 3);
        assert!(g.fires.is_empty());
        g.pack.slots.fill(Stack::new(Berry, 64));
        g.pack.slots[2] = Stack::new(Cedar, 64);
        assert!(!g.can_make(0));
        g.pack.slots[2] = Stack::new(Cedar, 1);
        assert!(g.can_make(0));
        g.book_command(Command::Make(0));
        assert_eq!(g.pack.count(Boards), 4);
        assert_eq!(g.pack.count(Cedar), 0);
    }
    #[test]
    fn filter_by_downstream_use_including_stations_without_changing_stock() {
        let mut g = Game::new(SEED, false);
        g.book_command(Command::Open);
        let before = g.pack.slots.clone();
        for (i, p) in RECIPES.iter().enumerate() {
            g.book_command(Command::Select(i));
            g.book_key(KeyU);
            let uses = using(p.product).collect::<Vec<_>>();
            if uses.is_empty() {
                assert_eq!(g.atlas.linked(), None);
                continue;
            }
            assert_eq!(g.atlas.linked(), Some(p.product));
            assert_eq!(g.atlas_rows(), uses);
            g.book_key(Backspace);
            assert_eq!(g.atlas.selected(&g.atlas_rows()), Some(i));
            assert_eq!(g.atlas.linked(), None);
        }
        g.book_command(Command::Select(5));
        g.book_key(KeyU);
        assert!(g.atlas_rows().contains(&43));
        g.book_key(KeyF);
        g.type_query("chute");
        g.book_key(Enter);
        assert_eq!(g.atlas_rows(), [43]);
        assert_eq!(before, g.pack.slots);
    }
    #[test]
    fn planning_reserves_pack_once_and_suggests_stocked_alternatives() {
        let mut g = Game::new(SEED, false);
        for id in 0..RECIPES.len() {
            let plan = Path::for_one(&g, id);
            assert_eq!(plan.orders.last(), Some(&(id, 1)));
            assert!(
                plan.gaps().all(|(k, _)| field_source(k).is_some()),
                "raw source for {id}"
            );
        }
        let plan = Path::for_one(&g, 32);
        assert_eq!(plan.missing[Cedar as usize], 1);
        assert_eq!(plan.missing[Fibre as usize], 4);
        assert_eq!(plan.missing[Vein as usize], 1);
        assert!(plan.orders.contains(&(3, 2)));
        g.pack.add(Stack::new(Green, 1));
        let plan = Path::for_one(&g, 37);
        assert_eq!(plan.orders, vec![(42, 1), (37, 1)]);
        assert_eq!(plan.stock[Coil as usize], 2);
        assert_eq!(plan.gaps().count(), 0);
        g.pack = Pack::blank();
        g.pack.add(Stack::new(Cedar, 1));
        let plan = Path::for_one(&g, 9);
        assert_eq!(plan.missing[Cedar as usize], 1);
        assert_eq!(plan.stock[Boards as usize], 3);
        assert_eq!(g.pack.count(Cedar), 1);
    }
}
