mod airlock;
mod audio;
mod brush;
mod catalogue;
mod chart_house;
mod choir;
mod client;
mod desktop;
mod far_trial;
mod hold;
mod horizon;
mod icon;
#[cfg(target_os = "macos")]
mod input_trial;
mod islands;
mod leaf;
mod meridian;
mod mesh;
mod navigation;
mod pack;
mod pilotage;
mod proof;
mod puppet;
mod recipes;
mod reel;
mod render;
mod route;
mod save;
mod sim;
mod soundings;
mod squall;
mod squall_lab;
mod supply;
mod tending;
mod terrain;
mod tiles;
mod ui;
mod wardrobe;
mod waterline;
mod wilds;
mod worktable;
mod world;
use anyhow::{Result, bail};
fn playtest() -> &'static str {
    include_str!("../PLAYTEST").trim()
}
fn main() -> Result<()> {
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global();
    let mut args = std::env::args_os().skip(1);
    let Some(arg) = args.next() else {
        return desktop::run(false, false);
    };
    match arg.to_str() {
        Some("--release-id") => {
            println!(
                "{}",
                option_env!("CAIRNCURRENT_SOURCE_ID").unwrap_or("CAIRNCURRENT-SOURCE-UNSEALED")
            );
            Ok(())
        }
        Some("--audio-golden") => match (args.next(), args.next()) {
            (Some(path), None) => audio::golden(std::path::Path::new(&path)),
            _ => bail!("Usage: --audio-golden NEW-FILE.f32le"),
        },
        Some("--import-playtest") => {
            let path = args.next().map(std::path::PathBuf::from);
            let shelf = args
                .next()
                .and_then(|v| v.to_str()?.parse::<usize>().ok())
                .filter(|v| (1..=4).contains(v));
            let (Some(path), Some(shelf), None) = (path, shelf, args.next()) else {
                bail!("Usage: --import-playtest <earlier-chart.json> <shelf 1-4>")
            };
            let receipt = save::copy_playtest(&save::default_folder()?, shelf - 1, &path)?;
            println!("{}", receipt.message(shelf - 1));
            Ok(())
        }
        Some("--shore-check") => match (args.next(), args.next()) {
            (Some(dir), None) => waterline::check(std::path::Path::new(&dir)),
            _ => bail!("Usage: --shore-check <fresh folder>"),
        },
        Some("--icons") => icon::mac_icons(&std::path::PathBuf::from(
            args.next()
                .unwrap_or_else(|| "captures/Compass.iconset".into()),
        )),
        #[cfg(target_os = "macos")]
        Some("--input-smoke") => desktop::check_input(None),
        #[cfg(target_os = "macos")]
        Some("--first-input") => match (args.next(), args.next()) {
            (Some(dir), None) => desktop::check_input(Some(dir.into())),
            _ => bail!("Usage: --first-input <fresh folder>"),
        },
        #[cfg(any(target_os = "macos", windows))]
        Some("--audio-smoke") => audio::Output::check(),
        Some("--first-control") => render::first_response::study(args),
        Some("--window-smoke") => desktop::run(true, false),
        Some("--present-smoke") => desktop::run(true, true),
        Some(
            mode @ ("--review" | "--film" | "--strike" | "--path-check" | "--chart-film"
            | "--choir-film" | "--choir-review" | "--supply-film" | "--supply-review"
            | "--sight-review" | "--sight-film" | "--landfall-check" | "--landfall-review"
            | "--landfall-film" | "--post-check" | "--post-review" | "--post-film"
            | "--reel-check" | "--reel-review" | "--reel-film" | "--watch-check"
            | "--watch-review" | "--watch-film" | "--rain-check" | "--rain-review"
            | "--rain-film" | "--kit-check" | "--kit-review" | "--kit-film"
            | "--kit-stream"),
        ) => route::review(
            &std::path::PathBuf::from(args.next().unwrap_or_else(|| "captures/route".into())),
            mode,
        ),
        Some(mode @ ("--helm-review" | "--helm-film")) => match (args.next(), args.next()) {
            (Some(path), None) => route::review(std::path::Path::new(&path), mode),
            _ => bail!("Usage: {mode} NEW-DIR"),
        },
        Some(mode @ ("--lift-film" | "--lift-review")) => airlock::proof(
            &std::path::PathBuf::from(args.next().unwrap_or_else(|| "captures/lift".into())),
            mode == "--lift-film",
        ),
        Some(mode @ ("--meridian-review" | "--meridian-film")) => far_trial::proof(
            &std::path::PathBuf::from(args.next().unwrap_or_else(|| "captures/meridian".into())),
            mode == "--meridian-film",
        ),
        Some(mode @ ("--quarry-review" | "--quarry-film")) => world::swash::trial::proof(
            &std::path::PathBuf::from(args.next().unwrap_or_else(|| "captures/quarry".into())),
            mode == "--quarry-film",
        ),
        Some(mode @ ("--wilds-review" | "--wilds-film")) => wilds::trial::proof(
            &std::path::PathBuf::from(args.next().unwrap_or_else(|| "captures/wilds".into())),
            mode == "--wilds-film",
        ),
        Some("--rain-lab") => squall_lab::lab(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "rain-lab".into()),
        )),
        Some("--shelf-review") => proof::shelves(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "shelf-review".into()),
        )),
        Some("--quay-review") => proof::quay(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "quay-review".into()),
        )),
        Some("--surveys") => proof::surveys(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "captures/surveys".into()),
        )),
        Some("--traverse") => proof::traverse(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "captures/traverse".into()),
        )),
        Some("--bench") => proof::bench(),
        Some("--folio") => proof::folio(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "captures/folio".into()),
        )),
        Some("--capture") => proof::capture(&std::path::PathBuf::from(
            args.next().unwrap_or_else(|| "captures".into()),
        )),
        Some("-h" | "--help") => {
            println!(
                "Rust MC · Cairncurrent\n  No flags: play\n  --import-playtest FILE.json SHELF: copy one prior chart into empty shelf 1–4\n  --window-smoke: check native window, no pointer grab\n  --input-smoke: macOS, validate the app-local AppKit event path\n  --release-id: print sealed game input digest or unsealed status\n  --audio-golden NEW-FILE.f32le: write 75 offline stereo probes; no playback\n  --audio-smoke: macOS or Windows, check the app-local output queue silently\n  --present-smoke: show temporary background test window\n  --first-input DIR: macOS hidden AppKit launch, Enter then W on a synthetic disk shelf\n  --first-control DIR base|carry [1-4]: fresh synthetic shelf and fenced movement, no live window\n  --bench: GPU-fenced sample\n  --lift-review [dir]: anti-crush incident, disk reload and retreat in a synthetic rig\n  --lift-film [dir]: same rig, raw RGBA to stdout\n  --meridian-review [dir]: compare walking and sailing over a distant seam on matched fixtures\n  --meridian-film [dir]: same distant trials, raw RGBA to stdout\n  --helm-review DIR: play from empty belt, record launch to the second signal\n  --helm-film DIR: same trip, raw RGBA at 30 Hz to stdout with score.wav in DIR\n  --kit-check [dir]: empty shelf to workbench, coffer and Tideworks\n  --kit-review [dir]: real split, rejection, coffer, road and mill repair with reopens\n  --kit-stream [dir]: unprimed field kit route and per-frame GPU-fenced timings\n  --kit-film [dir]: same trip, raw RGBA to stdout\n  --shore-check DIR: earned courier shoreline, manual save and quit/reopen\n  --quarry-review DIR: four fresh synthetic sand and current fixtures\n  --quarry-film DIR: same trials, raw RGBA to stdout\n  --wilds-review [dir]: staged wildlife field notes and a real deflection\n  --wilds-film [dir]: same scenes, raw RGBA to stdout\n  --rain-lab [dir]: staged rain occlusion, shelter sound and paired GPU probes\n  --shelf-review [dir]: render and copy synthetic mixed-generation shelves at two sizes\n  --quay-review [dir]: synthetic blocked pier, roof recovery and two disk reopens\n  --surveys [dir]: measure four editable seed charts and compare each landing\n  --rain-check [dir]: earn a rain garden on an empty shelf\n  --rain-review [dir]: render the Rain Garden voyage\n  --rain-film [dir]: same voyage, raw RGBA to stdout\n  --watch-check [dir]: earn and test a shelter on a fresh synthetic shelf\n  --watch-review [dir]: render the First Light voyage\n  --watch-film [dir]: same voyage, raw RGBA to stdout\n  --reel-check [dir]: test an earned tidal bridge on a fresh synthetic shelf\n  --reel-review [dir]: render the Joiner’s Reel journey\n  --reel-film [dir]: same journey, raw RGBA to stdout\n  --post-check [dir]: field a skipper on a fresh synthetic shelf\n  --post-review [dir]: render the earned Leaf Post journey\n  --post-film [dir]: same journey, raw RGBA to stdout\n  --landfall-check [dir]: test three custom landings on fresh test shelves\n  --landfall-review [dir]: render three new charts and survey checks\n  --landfall-film [dir]: same charts, raw RGBA to stdout\n  --traverse [dir]: unprimed streaming benchmark under flight\n  --path-check [dir]: simulate survival input without world frames\n  --review [dir]: scripted survival input route\n  --film [dir]: same route; raw RGBA to stdout\n  --chart-film [dir]: locate chart controls by pixels, raw RGBA to stdout\n  --choir-review [dir]: render only the homecoming after simulating the first two chapters\n  --choir-film [dir]: same homecoming; raw RGBA to stdout\n  --supply-review [dir]: render only the supply line after playing the earlier chapters\n  --supply-film [dir]: same provisioner excerpt, raw RGBA to stdout\n  --sight-review [dir]: render only the far expedition after all four earlier chapters\n  --sight-film [dir]: same meridian expedition, raw RGBA to stdout\n  --strike [dir]: paced mining clip, one primed scene; raw RGBA to stdout\n  --folio [directory]: workshop entries plus non-creative recipe fixtures\n  --capture [directory]: save reference frames"
            );
            Ok(())
        }
        _ => bail!("Unknown option; use --help."),
    }
}
