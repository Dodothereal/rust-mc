# Building Rust MC

The cargo package and data directory are named **Cairncurrent**. The project is one Rust application. Both platforms compile the same world, interface, simulation, shaders, controls and synthesizer. Driver access, keyboard translation, the window, native sound and packaging differ. The app does not fetch models, textures or player data.

## Start here

Use a native Rust 2024 toolchain and a working OS linker. The packaging tools target Rust 1.100.1, aarch64-apple-darwin and x86_64-pc-windows-gnullvm. Ordinary local builds need neither the packaging tools nor an SDK for the *other* platform.

```sh
cargo fetch --locked
cargo fmt --all -- --check
cargo clippy --release --frozen --all-targets -- -D warnings
cargo test --release --frozen
cargo run --release --frozen
```

The first command downloads the graph pinned by Cargo.lock. A local checkout with cached dependencies can start at the second command. Run from the project root. The host needs a graphics driver compatible with wgpu. On Windows the binary is `target/release/cairncurrent.exe`; on macOS it is `target/release/cairncurrent`. An ordinary build will not carry a sealed distribution ID.

## Evidence, not personal saves

The commands below are shell examples for macOS. Run each capture against **a fresh destination**. Some video tests can exceed 1 GiB. Never aim a capture at a shelf or another game's folder.

```sh
cargo build --release --frozen
app=target/release/cairncurrent
mkdir -p captures
"$app" --kit-check captures/make-a-tool
"$app" --kit-review captures/east-road
"$app" --shore-check captures/shore
"$app" --quarry-review captures/quarry
"$app" --wilds-review captures/eight-portraits
"$app" --review captures/long-passage
"$app" --folio captures/gear
python3 tools/probe-import.py "$app"
```

- **Kit** starts with empty hands, harvests stock, makes timber, a bench and tools, equips clothing, deposits in a coffer, walks to the Tideworks, salvages a floorboard and fits it back. The two versions run the same controls. The review additionally renders key frames.
- **Long passage** plays the three shores with simulation input. The skiff photograph in the README is from that route. The remaining README photographs are from the Kit route.
- **Shore** exercises both flooded and undermined terrain around a courier and the save/reopen path. **Quarry** sets up isolated sand and water arrangements for close observation. These are engineering fixtures, not a continuous human walkthrough.
- **Wilds** sets up eight individual encounters on generated terrain. See [field notes](WILDS.md) for what is staged. **Folio** tests items and recipes with fixture supplies. The import probe uses a fresh temporary home on macOS. Leave the system temporary directory or a private scratch path outside the named game data directories. This also applies to an explicit TMPDIR or Windows TEMP override.

## Compare the pictures

Run these GPU readbacks one at a time. The material wall, flight path and straight walk are controlled studies, not new game modes. The day and albedo views use the same camera. The unlit override lives in a test-only module. It cannot change a shipped game's lighting.

```sh
CAIRNCURRENT_SAMPLES=captures/plates cargo test --release --frozen tiles::brush_proof::material_proof -- --ignored --nocapture
CAIRNCURRENT_SAMPLES=captures/wall-day cargo test --release --frozen render::dry_room::grazing_display -- --ignored --test-threads=1
CAIRNCURRENT_ALBEDO=1 CAIRNCURRENT_SAMPLES=captures/wall-ink cargo test --release --frozen render::dry_room::grazing_display -- --ignored --test-threads=1
CAIRNCURRENT_GAIT=captures/gait cargo test --release --frozen wilds::gait_trial::straight_walk -- --ignored --test-threads=1
CAIRNCURRENT_ENAMEL_DIR=captures/ink cargo test --release --frozen ui::enamel_tests::native_ink_and_pointer_agree -- --ignored --test-threads=1
CAIRNCURRENT_VISTA_DIR=captures/vista cargo test --release --frozen render::vistas_tests -- --ignored --test-threads=1 --nocapture
```

The wall crosses the x=15/16 chunk boundary. Its counter, grips and belt contain nine positions, including adjoining slate faces. Set `CAIRNCURRENT_SCAN=1` on a wall test to retain the raw camera pan. The separate straight walk records a level runway, not rough ground. The enamel test compares drawn controls with real pointer hits at multiple drawable sizes, including 600 × 350 and 640 × 380.

The canopy check replays the instrumented flight controls to ticks **548** and **1427** and requires both eye coordinates to agree with the signed route within two millimetres. It fills an immediate walking disc to prevent unpaced simulation from outrunning terrain. The resulting reference images show the same view at four settled mesh footprints (**18, 14, 10, 6**). It reads each twice and restores the 18-chunk picture. These isolated world renders omit the UI and player model. They are **not** benchmarks.

For the paused-scenes test, use a fresh output folder. It compares retained GPU pixels and hit rectangles with a forced redraw, including resize, held-object, rain, interface, camera and terrain changes.

```sh
CAIRNCURRENT_STILL_DIR=captures/stop cargo test --release --frozen render::still_trials -- --include-ignored --test-threads=1
```

## Timing

```sh
target/release/cairncurrent --traverse captures/flight
target/release/cairncurrent --kit-stream captures/field
target/release/cairncurrent --bench
target/release/cairncurrent --first-input captures/first
```

Flight renders and fences each 1920 × 1080 offscreen frame, with 360 frames for take-off, 1,200 cross-country and 150 to settle. The process does not wait on display refresh. Compare the same camera trace in alternating run order and keep the full frame table, including stalls. **First input** uses a hidden macOS AppKit window and synthetic shelf. None of these tests measures monitor presentation, native Windows performance or input-to-photon latency.

The unprimed field route writes a `retained_3d` column in `frames.tsv`. Compare each frame by index with the same route in another build, not a random quiet scene. A true entry means the frozen world surfaces were reused. UI drawing, grading and queue wait still occurred. Menu transitions and late geometry can require an extra draw.

For a **separate** diagnostic, a test build can request render-pass timestamps on supported hardware:

```sh
CAIRNCURRENT_PASS_DIR=captures/probe cargo test --release --frozen render::pass_probe::costs_over_same_seams -- --ignored --test-threads=1
```

GPU clocks can overlap on a tiled chip. Completion-to-completion intervals help localize a stall; do not sum them, compare them directly with presentation intervals or treat instrumented values as ordinary build timings. Normal player builds do not enable timestamp queries.

## Distribution

Release tooling is stricter than a development build. `tools/distribution.sh` remaps local paths, strips the application and stamps the shared runtime input digest. `tools/package-mac.py` expects a reviewed Git history, rejects unexpected identities and generates an ad-hoc signed Apple bundle. It intentionally does not sign a public fork automatically. Use a developer build for ordinary testing. Neither platform receives a commercial signing certificate from these scripts.

The [Windows x64 guide](../tools/windows-release.md) covers the isolated cross-compiler, import inspection, notices, both game IDs, driver simulation and the separate on-machine checks. A successful cross-link, identical inputs or a simulated audio device are **not** tests on a real Windows desktop.
