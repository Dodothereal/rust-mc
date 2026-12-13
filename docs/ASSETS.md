# Art and dependencies

Rust MC is an original game. No proprietary game install, textures, extracted data, character, logo, sound bank, external asset pack or network fetch is required at runtime. “Original” below means authored for this project. The crates and fonts in the last section are dependencies, not original artwork. This ledger documents provenance; it does not grant redistribution rights.

## Original game content

| Content | Source and method |
|---|---|
| Terrain, relief, houses and crops | Seed functions and cell rules in `src/terrain.rs`, `islands.rs`, `hinterland.rs`, `observatory.rs` and `tending.rs`. The six port plans are cut in `districts.rs` and `port_houses.rs`. The coarse outer view in `vistas.rs` samples the same land and port cuts. Crosswind keeps sections with identical geometry in memory between surveys. |
| Tiles and inventory pictures | `tiles.rs`, `shore_inks.rs` and `workshop_tiles.rs` synthesize pixel grids, wood, glass, grain, stone, plant silhouettes, ceramic motifs and metal fittings. `mesh.rs` builds faces. The icon pass supplies matching samples to `ui.rs`, `tray.rs` and `belt.rs`. The application mark is drawn by `icon.rs`; the title lettering is drawn in `ui.rs`. |
| Rig and creatures | `puppet.rs`, `gauntlet.rs` and `hold.rs` use local boxes, wrist and finger transforms and timed poses, including the continuous rapid switch. The eight Tidewatch species use joint hierarchies, procedural coats and behavior-driven poses in `wilds_art.rs`, `wilds_material.rs` and `footfall.rs`. No rig, animation keyframes or model files are imported. |
| Lighting, water and weather | Geometry and lighting code in `render.rs`, `mesh.rs`, `vistas.rs` and `coast.wgsl` including local illumination, atmospheric scattering, foliage shadows and near/far transitions. No photographic panoramas, stock HDR environments or external textures. |
| Audio | `audio.rs` and `patter.rs` generate notes, action sounds, weather and room response in code. The same synth drives the macOS output queue and writes stereo playback to the film track. No recorded music or samples. |
| Type layout, HUD and worktable | The game's own layout, gauges, button hits, diagrams, help copy and navigation over egui painter primitives. `worktable.rs` contains the funded production layouts. `navigation.rs` and `brush.rs` handle focus and transfers. |
| Inventory and mariner | `inlay.rs` draws a new 5 × 7 alphabet, 18 × 18 silhouettes and isometric samples from the game's tiles. `portrait.rs` is a small depth-buffered mariner renderer, not an imported skin or a screenshot. `tray.rs`, `belt.rs` and `gauntlet.rs` build the enamel trays, action bar and dressed grips. |
| Water and sand | Geometry and motion come from `mesh.rs`, `swash.rs` and `puppet.rs`. `flume.rs` stages a synthetic test without another game's levels, images or data. |
| Two output paths | A single synthesizer, mixer and event queue feed both native backends. `audio_windows.rs` calls Windows waveOut. Apple AudioQueue and Windows waveOut are system APIs, not bundled sample libraries. |

## Images and controls

The pictures in `images/` are output from the game’s own scripted expedition camera and inventory. No external screenshot is shipped. Public control descriptions for existing games were consulted for familiar input conventions, not as sources of assets, code or world layouts. This project has its own game logic, illustrations, characters and progression.

## Supplied by libraries

- **Rendering, input and support libraries.** See `Cargo.toml` for direct dependencies and `Cargo.lock` for the pinned graph. Run `cargo tree --locked --offline --target aarch64-apple-darwin -e features` on a provisioned build host to inspect resolved features. The app packages the host dependency and build-dependency inventory in `Contents/Resources/Notices.txt`. `tools/package-mac.py` gathers the vendored notices, identifies duplicates and records the package name, version and license metadata. The Windows packager collects the Windows dependency notices in the adjacent `Notices.txt`. Platform APIs are supplied by the operating system. See [the x64 build and audit guide](../tools/windows-release.md) for the separate runtime and notices check.
- **Typefaces.** egui 0.38 default fonts via `epaint_default_fonts` 0.38.0: Ubuntu Light (Ubuntu Font Licence), Hack Regular (MIT plus upstream Bitstream Vera notice) and egui's small special-icon subset (derived from the MIT emoji icon font). The upstream crate also contains optional Noto Emoji and monochrome emoji files; its `monochrome_emoji_fonts` feature is disabled on this build. The notice collector includes upstream font texts even when their corresponding optional font feature is disabled. None is claimed as project art.
- **Testing and footage.** Synthetic JSON fixtures are generated with local playtest serializers and are not player saves. The staged photographs, proof videos and checksums are evidence, not authored textures. The optional Apple video utilities in `tools/` use system encoders. They do not download media or capture the user's desktop.
