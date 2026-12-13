//! Explicit, copy-only imports. A playtest occupies its own namespace; the
//! name of the older product is *not* a directory we automatically inspect.
use super::*;

pub const PRODUCT: &str = "Cairncurrent";

/// The three voyage trees must never be nested, even via a parent alias.
/// Reject Windows' trailing-dot/space name aliases on every platform so a
/// staging parent validated on one desktop stays valid on the other.
fn separate(p: &Path) -> Result<()> {
    for component in p.components() {
        if let std::path::Component::Normal(name) = component {
            let raw = name.to_string_lossy();
            let clean = raw.trim_end_matches(['.', ' ']);
            ensure!(
                !clean.is_empty()
                    && !["Brinewake", "Brinewake Voxel Playtest", PRODUCT]
                        .iter()
                        .any(|reserved| clean.eq_ignore_ascii_case(reserved)),
                "Use a separate parent for Cairncurrent"
            );
        }
    }
    Ok(())
}
pub(super) fn branded(base: &Path) -> bool {
    base.ends_with(PRODUCT) || base.parent().is_some_and(|p| p.ends_with(PRODUCT))
}
// Windows junctions are reparse points, not necessarily reported as
// symbolic links. Directories, slot locks and source files must be plain.
fn unaliased(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & REPARSE_POINT == 0
    }
    #[cfg(not(windows))]
    {
        !meta.is_symlink()
    }
}
pub(super) fn plain_file(meta: &std::fs::Metadata) -> bool {
    meta.is_file() && unaliased(meta)
}
pub(super) fn plain_dir(meta: &std::fs::Metadata) -> bool {
    meta.is_dir() && unaliased(meta)
}

/// A new opt-in variable points at the parent, not the product directory.
/// Never honor the older app's override. Fail closed if our root, shelf, or
/// a chart directory is a link to a different namespace. An existing OS
/// parent can be the Library, or a user-selected absolute location.
fn managed(parent: &Path) -> Result<PathBuf> {
    ensure!(
        parent.is_absolute()
            && !parent
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
        "Use an absolute playtest parent path"
    );
    separate(parent)?;
    let mut existing = parent;
    while !existing.try_exists()? {
        existing = existing.parent().context("No playtest parent")?;
    }
    separate(&std::fs::canonicalize(existing)?)?;
    let root = parent.join(PRODUCT);
    directory(&root)?;
    Ok(root)
}
pub fn default_folder() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("CAIRNCURRENT_PARENT") {
        return managed(Path::new(&dir));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return managed(&PathBuf::from(home).join("Library/Application Support"));
    }
    #[cfg(windows)]
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        return managed(Path::new(&dir));
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return managed(Path::new(&dir));
    }
    if let Some(dir) = std::env::var_os("HOME") {
        return managed(&PathBuf::from(dir).join(".local/share"));
    }
    anyhow::bail!("No Cairncurrent data parent")
}
fn directory(p: &Path) -> Result<()> {
    match std::fs::symlink_metadata(p) {
        Ok(meta) => ensure!(plain_dir(&meta), "Not a plain folder"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
pub(super) fn guard_shelf(base: &Path) -> Result<()> {
    if let Some(parent) = base.parent().filter(|p| p.ends_with(PRODUCT)) {
        directory(parent)?;
    }
    directory(base)?;
    directory(&base.join(DIRECTORY))?;
    for rev in PREVIOUS {
        directory(&base.join(format!("charts-v{rev}")))?;
    }
    Ok(())
}
pub fn pictures() -> Result<PathBuf> {
    let out = default_folder()?.join("Pictures");
    directory(&out)?;
    std::fs::create_dir_all(&out)?;
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Imported {
    pub creative: bool,
    pub classic: bool,
    pub revision: u32,
}
impl Imported {
    pub fn message(self, shelf: usize) -> String {
        let mode = if self.creative {
            "workshop"
        } else {
            "expedition"
        };
        let legacy = if self.classic { "early " } else { "" };
        format!(
            "Copied {legacy}{mode} to shelf {:02}   /   Original unchanged",
            shelf + 1
        )
    }
}

/// A save *file*, never a directory. Only explicitly named local JSON from
/// older playtests may enter here. Decode, validate and materialize an
/// entirely fresh snapshot before creating anything under the new namespace.
pub fn copy_playtest(root: &Path, book: usize, source: &Path) -> Result<Imported> {
    ensure!(
        book < 4 && root.ends_with(PRODUCT),
        "Choose shelf 1–4 in Cairncurrent"
    );
    ensure!(
        managed(root.parent().context("Missing data parent")?)? == root,
        "Wrong shelf root"
    );
    ensure!(
        source
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("json")),
        "Choose one voyage JSON"
    );
    let bytes = read(source)?;
    let data: Snapshot = serde_json::from_slice(&bytes).context("Not a playtest voyage")?;
    ensure!(
        data.revision == 1 || PREVIOUS.contains(&data.revision),
        "Choose a recognized earlier playtest format"
    );
    let imported = Imported {
        creative: data.creative,
        classic: data.is_classic(),
        revision: data.revision,
    };
    let mut g = Game::new(data.seed, imported.creative);
    data.restore(&mut g, imported.creative)?;
    ensure!(g.world.legacy() == imported.classic, "Inconsistent chart");
    g.shelf = book;
    let base = shelf_path(root, book);
    guard_shelf(&base)?;
    let path = target(&base, imported.creative, imported.classic);
    let absent = |p: &Path| -> Result<()> {
        match std::fs::symlink_metadata(p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
            Ok(_) => anyhow::bail!("Destination occupied. Choose another shelf."),
        }
    };
    absent(&path)?;
    // Also leave any previous charts manually staged at this shelf alone.
    for rev in PREVIOUS {
        absent(&previous(&base, imported.creative, imported.classic, rev))?;
    }
    if imported.classic {
        absent(&original(&base, imported.creative))?;
    }
    save_snapshot(&base, &mut g, true)?;
    Ok(imported)
}
/// A drop only stages a path. No file is opened before the owner confirms
/// on the title screen, while the prompt and same shelf are still active.
/// A multiple-file drag produces several events. Reject that batch in full.
#[derive(Default)]
pub enum Offer {
    #[default]
    Empty,
    One(usize, PathBuf),
    Rejected,
}
impl Offer {
    pub fn clear(&mut self, g: &mut Game) {
        if !matches!(self, Self::Empty) {
            *self = Self::Empty;
            g.notice = 0.;
        }
    }
    pub fn stage(&mut self, g: &mut Game, source: PathBuf) {
        if g.pane != Pane::Title {
            return;
        }
        if !source
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
            || !matches!(self, Self::Empty)
        {
            *self = Self::Rejected;
            g.tip("Drop one earlier voyage JSON at a time.");
            return;
        }
        let book = g.shelf;
        *self = Self::One(book, source);
        g.tip(format!(
            "Copy dropped chart to shelf {:02}?    I   Import    /    Esc   Cancel",
            book + 1
        ));
        g.notice = 20.;
    }
    pub fn answer(&mut self, root: &Path, g: &mut Game, code: winit::keyboard::KeyCode) -> bool {
        use winit::keyboard::KeyCode;
        if let Self::One(book, path) = std::mem::take(self)
            && g.pane == Pane::Title
            && book == g.shelf
            && g.notice > 0.
        {
            g.notice = 0.;
            if code == KeyCode::KeyI {
                match copy_playtest(root, book, &path) {
                    Ok(receipt) => {
                        g.classic_menu = receipt.classic;
                        scan(&shelf_path(root, book), g);
                        g.tip(receipt.message(book));
                    }
                    Err(e) => {
                        g.tip(if e.to_string().contains("occupied") {
                            "That slot is occupied. Choose another shelf."
                        } else {
                            "Cannot import this chart. Original left untouched."
                        });
                        eprintln!("Playtest import: {e:#}");
                    }
                }
                return true;
            }
            return code == KeyCode::Escape;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn family(tag: &str) -> Result<PathBuf> {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        // A checkout extracted under "cairncurrent/" is itself a
        // protected name. A synthetic HOME inside it would be (correctly)
        // rejected before any legacy-slot checks could run.
        let temp = std::env::temp_dir();
        separate(&temp)?;
        let home = temp.join(format!("{tag}-{}-{id}", std::process::id()));
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&home)?;
        let base = home.join("Library/Application Support");
        std::fs::create_dir_all(&base)?;
        Ok(base)
    }
    fn finish(base: &Path) -> Result<()> {
        let home = base.parent().unwrap().parent().unwrap();
        ensure!(
            home.parent() == Some(std::env::temp_dir().as_path())
                && home
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("voxel-")
        );
        std::fs::remove_dir_all(home)?;
        Ok(())
    }
    #[test]
    fn new_namespace_never_discovers_or_writes_a_former_shelf() -> Result<()> {
        use std::fs;
        let parent = family("voxel-coast")?;
        let root = managed(&parent)?;
        let former = parent.join("Brinewake Voxel Playtest");
        let chart = former.join("charts-v15/expedition.json");
        let bytes = include_bytes!("../tests/fixtures/p15-expedition.json");
        let wrong = former.join("sentinel.bin");
        fs::create_dir_all(chart.parent().unwrap())?;
        fs::write(&chart, bytes)?;
        fs::write(&wrong, [83u8; 37])?;
        let stamps = |p: &Path| fs::metadata(p).unwrap().modified().unwrap();
        let before = [stamps(&former), stamps(&chart), stamps(&wrong)];
        for name in [
            "Brinewake",
            "Brinewake Voxel Playtest",
            "bRiNeWaKe VoXeL PlAyTeSt. ",
            "Brinewake   ",
            "Cairncurrent",
            "cAiRnCuRrEnT..",
        ] {
            let path = parent.join(name);
            assert!(managed(&path).is_err());
            assert!(managed(&path.join("nested/child")).is_err());
            assert!(copy_playtest(&path.join(PRODUCT), 0, &chart).is_err());
        }
        let mut g = Game::new(SEED, false);
        scan(&root, &mut g);
        assert_eq!(g.available, [false; 2]);
        assert_eq!(g.classic_slots, [None; 2]);
        assert_eq!(g.upgrade_from, [None; 2]);
        assert!(!root.exists());
        // Even a manually staged loose file must not be read as a current
        // chart or replaced by an import. Explicitly naming it still works.
        let staged = previous(&root, false, false, 15);
        fs::create_dir_all(staged.parent().unwrap())?;
        fs::write(&staged, bytes)?;
        let original_staged = stamps(&staged);
        scan(&root, &mut g);
        assert_eq!(g.available, [false; 2]);
        assert_eq!(g.upgrade_from, [None; 2]);
        assert!(copy_playtest(&root, 0, &chart).is_err());
        assert!(!file(&root, false).exists());
        let receipt = copy_playtest(&root, 2, &staged)?;
        assert_eq!(receipt.revision, 15);
        let receipt = copy_playtest(&root, 1, &chart)?;
        assert_eq!(receipt.revision, 15);
        let dest = shelf_path(&root, 1);
        let migrated = read(&file(&dest, false))?;
        let mut earlier: serde_json::Value = serde_json::from_slice(bytes)?;
        let mut next: serde_json::Value = serde_json::from_slice(&migrated)?;
        assert_eq!(next["revision"], SCHEMA);
        assert_eq!(next["format"], "cairncurrent/voyage");
        next.as_object_mut().unwrap().remove("format");
        next["revision"] = 15.into();
        assert_eq!(next, earlier);
        g.shelf = 1;
        start(&dest, &mut g, false)?;
        assert_eq!(g.pane, Pane::Play);
        write(&dest, &mut g)?;
        let mut reread = Game::new(SEED, false);
        reread.shelf = 1;
        start(&dest, &mut reread, false)?;
        assert_eq!(reread.player.p, g.player.p);
        assert_eq!(reread.pack.slots, g.pack.slots);
        assert_eq!(reread.pack.gear, g.pack.gear);
        assert_eq!(reread.name, g.name);
        // Reject both an attempted downgrade and a mistagged current file.
        earlier["format"] = "cairncurrent/voyage".into();
        let impostor = parent.join("wrong.json");
        fs::write(&impostor, serde_json::to_vec(&earlier)?)?;
        assert!(copy_playtest(&root, 3, &impostor).is_err());
        let base = shelf_path(&root, 3);
        let current = file(&base, false);
        fs::create_dir_all(current.parent().unwrap())?;
        for format in [None, Some("different-chart")] {
            next["revision"] = SCHEMA.into();
            if let Some(tag) = format {
                next["format"] = tag.into();
            }
            let foreign = serde_json::to_vec(&next)?;
            fs::write(&current, &foreign)?;
            assert!(start(&base, &mut Game::new(SEED, false), false).is_err());
            assert!(copy_playtest(&root, 3, &chart).is_err());
            assert_eq!(read(&current)?, foreign);
        }
        assert_eq!(read(&chart)?, bytes);
        assert_eq!(fs::read(&wrong)?, [83u8; 37]);
        assert_eq!(read(&staged)?, bytes);
        assert_eq!(stamps(&staged), original_staged);
        assert_eq!([stamps(&former), stamps(&chart), stamps(&wrong)], before);
        finish(&parent)
    }
    #[cfg(unix)]
    #[test]
    fn alias_to_previous_playtest_cannot_be_a_parent_or_a_shelf() -> Result<()> {
        use std::{fs, os::unix::fs::symlink};
        let parent = family("voxel-twice")?;
        let former = parent.join("Brinewake Voxel Playtest");
        let alias = parent.join("Archive");
        let root = managed(&parent)?;
        fs::create_dir_all(&former)?;
        symlink(&former, &alias)?;
        assert!(managed(&alias).is_err());
        assert!(managed(&alias.join("new folder")).is_err());
        fs::create_dir_all(&root)?;
        symlink(&former, root.join("shelf-04"))?;
        let source = Path::new("tests/fixtures/p15-workshop.json");
        assert!(copy_playtest(&root, 3, source).is_err());
        assert_eq!(former.read_dir()?.count(), 0);
        finish(&parent)
    }
    #[test]
    fn foreign_sentinel_and_earlier_chart_are_untouched() -> Result<()> {
        let parent = family("voxel-sentinel")?;
        let root = managed(&parent)?;
        let other = parent.join("Brinewake");
        let chart = other.join("charts-v6/expedition.json");
        std::fs::create_dir_all(chart.parent().unwrap())?;
        let ship = include_bytes!("../tests/fixtures/p6-expedition.json");
        std::fs::write(&chart, ship)?;
        let stranger = other.join("workshop.json");
        let sentinel = br#"{"revision":6,"world":"not this game"}"#;
        std::fs::write(&stranger, sentinel)?;
        // The native default can only see the sibling even when the foreign
        // directory contains a syntactically valid older save.
        assert!(
            !root.exists() && root.parent() == Some(parent.as_path()) && !root.starts_with(&other)
        );
        assert!(managed(&other).is_err());
        let mut g = Game::new(SEED, false);
        scan(&root, &mut g);
        assert_eq!(g.available, [false; 2]);
        assert_eq!(g.classic_slots, [None, None]);
        assert_eq!(g.upgrade_from, [None, None]);
        assert!(copy_playtest(&root, 0, &other).is_err());
        assert!(copy_playtest(&root, 0, &stranger).is_err());
        assert!(copy_playtest(&root, 4, &chart).is_err());
        assert!(copy_playtest(&other, 0, &chart).is_err());
        assert!(!root.exists());
        start(&root, &mut g, false)?;
        write(&root, &mut g)?;
        let existing = read(&file(&root, false))?;
        assert!(copy_playtest(&root, 0, &chart).is_err());
        assert_eq!(read(&file(&root, false))?, existing);
        let receipt = copy_playtest(&root, 1, &chart)?;
        assert_eq!(
            receipt,
            Imported {
                creative: false,
                classic: false,
                revision: 6
            }
        );
        let shelf = shelf_path(&root, 1);
        let new_bytes = read(&file(&shelf, false))?;
        assert_eq!(
            serde_json::from_slice::<Header>(&new_bytes)?.revision,
            SCHEMA
        );
        assert!(copy_playtest(&root, 1, &chart).is_err());
        assert!(copy_playtest(&root, 2, &file(&shelf, false)).is_err());
        assert_eq!(read(&file(&shelf, false))?, new_bytes);
        g.shelf = 1;
        start(&shelf, &mut g, false)?;
        assert_eq!(g.pane, Pane::Play);
        assert!(g.player.p.x.abs() > 1_900_000.);
        write(&shelf, &mut g)?;
        assert_eq!(std::fs::read(&stranger)?, sentinel);
        assert_eq!(std::fs::read(&chart)?, ship);
        assert_eq!(other.read_dir()?.count(), 2);
        assert_eq!(chart.parent().unwrap().read_dir()?.count(), 1);
        finish(&parent)
    }
    #[test]
    fn only_a_single_confirmed_title_drop_can_create_a_copy() -> Result<()> {
        use winit::keyboard::KeyCode::*;
        let parent = family("voxel-drop")?;
        let root = managed(&parent)?;
        let mut g = Game::new(SEED, false);
        let mut offer = Offer::default();
        let p = PathBuf::from("tests/fixtures/p6-workshop.json");
        offer.stage(&mut g, p.clone());
        assert!(!offer.answer(&root, &mut g, KeyI));
        g.title();
        offer.stage(&mut g, p.clone());
        assert!(offer.answer(&root, &mut g, Escape));
        assert!(!offer.answer(&root, &mut g, KeyI));
        for _ in 0..3 {
            offer.stage(&mut g, p.clone());
        }
        assert!(!offer.answer(&root, &mut g, KeyI));
        offer.stage(&mut g, p.clone());
        g.notice = 0.;
        assert!(!offer.answer(&root, &mut g, KeyI));
        offer.stage(&mut g, p.clone());
        g.shelf = 1;
        assert!(!offer.answer(&root, &mut g, KeyI));
        offer.stage(&mut g, p.clone());
        assert!(!root.exists());
        assert!(offer.answer(&root, &mut g, KeyI));
        assert!(g.available[1] && !g.available[0] && !g.classic_menu);
        let new = file(&shelf_path(&root, 1), true);
        let before = read(&new)?;
        offer.stage(&mut g, p);
        assert!(offer.answer(&root, &mut g, KeyI));
        assert!(g.toast.contains("occupied"));
        assert_eq!(read(&new)?, before);
        offer.stage(&mut g, PathBuf::from("tests/fixtures/p1-workshop.json"));
        assert!(offer.answer(&root, &mut g, KeyI));
        assert_eq!(g.classic_slots[1], Some(true));
        assert!(g.classic_menu);
        finish(&parent)
    }
    #[test]
    fn every_released_generation_has_a_copy_only_path() -> Result<()> {
        let parent = family("voxel-archives")?;
        for version in 1..SCHEMA {
            let root = managed(&parent.join(format!("case-{version}")))?;
            for creative in [false, true] {
                let name = if creative { "workshop" } else { "expedition" };
                let source = PathBuf::from(format!("tests/fixtures/p{version}-{name}.json"));
                let before = read(&source)?;
                let result = copy_playtest(&root, 3, &source)?;
                assert_eq!(result.creative, creative);
                assert_eq!(result.classic, version <= 2);
                assert_eq!(result.revision, if version == 2 { 1 } else { version });
                let mut g = Game::new(SEED, false);
                g.shelf = 3;
                g.classic_menu = result.classic;
                let shelf = shelf_path(&root, 3);
                start(&shelf, &mut g, creative)?;
                assert_eq!(g.pane, Pane::Play);
                assert_eq!(g.creative, creative);
                write(&shelf, &mut g)?;
                assert_eq!(read(&source)?, before);
            }
        }
        finish(&parent)
    }
    #[cfg(unix)]
    #[test]
    fn a_folder_alias_cannot_redirect_a_new_slot_to_the_foreign_root() -> Result<()> {
        use std::{fs, os::unix::fs::symlink};
        let parent = family("voxel-alias")?;
        let root = managed(&parent)?;
        let other = parent.join("Brinewake");
        let source = std::env::current_dir()?.join("tests/fixtures/p6-workshop.json");
        fs::create_dir_all(&other)?;
        let alias = parent.join("Alias");
        symlink(&other, &alias)?;
        assert!(managed(&alias).is_err());
        symlink(&other, &root)?;
        assert!(managed(&parent).is_err());
        assert!(copy_playtest(&root, 0, &source).is_err());
        fs::remove_file(&root)?;
        fs::create_dir_all(&root)?;
        symlink(&other, shelf_path(&root, 1))?;
        symlink(&other, root.join(DIRECTORY))?;
        for i in [0, 1] {
            let base = shelf_path(&root, i);
            let mut g = Game::new(SEED, false);
            assert!(copy_playtest(&root, i, &source).is_err());
            assert!(write(&base, &mut g).is_err());
            assert!(start(&base, &mut g, false).is_err());
        }
        symlink(&source, root.join("fake.json"))?;
        assert!(copy_playtest(&root, 2, &root.join("fake.json")).is_err());
        assert_eq!(other.read_dir()?.count(), 0);
        finish(&parent)
    }
}
