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
"$app" --helm-review captures/first-beacons
"$app" --shore-check captures/shore
"$app" --quarry-review captures/quarry
"$app" --wilds-review captures/eight-portraits
"$app" --review captures/long-passage
"$app" --folio captures/gear
python3 tools/probe-import.py "$app"
```

- **Kit** starts with empty hands, harvests stock, makes timber, a bench and tools, equips clothing, deposits in a coffer, walks to the Tideworks, salvages a floorboard and fits it back. The two versions run the same controls. The review additionally renders key frames.
- **First beacons** follows the same empty-belt expedition as Long passage. It simulates the work for the boat before producing images, then records the launch and first two lights. The helm strip starts hidden. The route presses F2 while sailing to show it, then presses F2 again to hide it. Use a fresh destination: a second run to the same folder is refused. For the moving excerpt, redirect --helm-film NEW_FOLDER to a raw file (RGBA8, 1280 × 720, 30 frames per simulation second). The matching 48 kHz stereo score goes into NEW_FOLDER/score.wav. These are fixed simulation steps, not a display-speed measurement.
- **Long passage** plays the three shores with simulation input. The skiff photograph in the README is from that route.
- **Workshop flight** supplies the ridge photograph at tick 548 (`flight-0548.png`). The bench, lantern cut, pack and Tideworks photographs come from the Kit route. The grove and underground corridor come from `beam/grove.png` and `light/cavern.png` in the controls below.
- **Shore** exercises both flooded and undermined terrain around a courier and the save/reopen path. **Quarry** sets up isolated sand and water arrangements for close observation. These are engineering fixtures, not a continuous human walkthrough.
- **Wilds** sets up eight individual encounters on generated terrain. See [field notes](WILDS.md) for what is staged. **Folio** tests items and recipes with fixture supplies. The import probe uses a fresh temporary home on macOS. Leave the system temporary directory or a private scratch path outside the named game data directories. This also applies to an explicit TMPDIR or Windows TEMP override.

## Compare the pictures

To check the sailing HUD at 640 × 380, 1280 × 720 and 1920 × 1080, run the following command with a fresh destination:

    CAIRNCURRENT_SAIL_DIR=captures/sail cargo test --release --locked helm_off_does_not_cover -- --ignored --test-threads=1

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

The canopy check replays the instrumented flight controls to ticks **548** and **1427**. Set `CAIRNCURRENT_EXTENDED_GLADES=1` for two more stops, **881** and **1201**. The eye coordinates must agree with the signed route within two millimetres. It fills an immediate walking disc to prevent unpaced simulation from outrunning terrain. The resulting reference images show the same view at four settled mesh footprints (**18, 14, 10, 6**). It reads each twice and restores the 18-chunk picture. These isolated world renders omit the UI and player model. They are **not** benchmarks.

To examine silhouettes, repeat just `render::vistas_tests::crown_handoff` in a fresh folder with `CAIRNCURRENT_CROWN_MASK=1`. Its diagnostic shader marks which pixels belong to foliage and which came from each rendering level. Compare the simplified and full crowns at the same camera pose, not patches of similar colour in two unrelated views. This switch is for the test executable only.

The `bearing_equivalence` hardware test forces the normal path, the compact index path and a full restoration for 64 eyes, light directions and weather settings. It rebuilds the shadow map before every shaded readback. The 128 byte comparisons include a long-running world and a remote coordinate. The resident filter holds at most one byte per four terrain vertices plus six counters and bookkeeping. The eye and the light share vertex data. A second 16-bit index buffer is allocated only if a shadow redraw needs a different face list, with no change to triangle order. Each such buffer holds at most 98,304 indices. Its shared upload scratch holds at most 98,304 indices. Patches too large for 16-bit indices retain their complete draw.

### Waterline, canopy and carried light

Each command expects its own new output directory. In the grove test, a real sequence of Workshop movement and jump inputs stops under a tree. A ray from the eye toward the sun must meet a trunk, and neighboring directions must include both leaves and open sky. The same scene is read with and without shafts, then restored exactly. The field study starts with a normal landing. It then uses controlled views in actual generated terrain, including an underground corridor and a carried-light on/off/on check. The lagoon uses a different seed and four real settled detail radii rather than cropping a single frame.

```sh
CAIRNCURRENT_LIGHT_DIR=captures/beam cargo test --release --frozen walk_into_a_beam -- --ignored --nocapture
CAIRNCURRENT_LIGHT_DIR=captures/light cargo test --release --frozen ledge_trunk_and_grotto -- --ignored --nocapture
CAIRNCURRENT_LIGHT_DIR=captures/lagoon cargo test --release --frozen lagoon_wet_detail_edges -- --ignored --nocapture
cargo test --release --frozen old_chart_autosave_manual_and_close_use_one_active_interval -- --ignored --nocapture
```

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

The diagnostic splits the terrain encoder into near geometry (including actors), far survey, and sky (including any rain), preserving depth and color between them. The real game keeps these in a single pass. Extra store/load work and synchronization in this diagnostic can affect these measurements. GPU clocks can overlap on a tiled chip. Completion-to-completion intervals help localize a stall; do not sum them, compare them directly with presentation intervals or treat instrumented values as ordinary build timings. Normal player builds do not enable timestamp queries.

### Track a patch from request to draw

```sh
CAIRNCURRENT_DELIVERY_DIR=captures/delivery cargo test --release --frozen demand_to_depth_across_seams -- --ignored --nocapture
CAIRNCURRENT_KERNEL_DIR=captures/kernel cargo test --release --frozen equal_labour_on_the_three_shores -- --ignored --nocapture
```

The first trace records demand, worker costs, acceptance, mesh work, installation, submission and the first positive depth test per patch. It separates the broad survey’s generation and any wait or fallback from the detailed patch queue. Installation is not visibility. An occlusion query can pass before a later object covers that pixel. Its extra work changes frame time; use the uninstrumented flight above for ordinary timing. The second test measures generation and meshing with fixed input keys and no graphics device.

## Distribution

Release tooling is stricter than a development build. `tools/distribution.sh` remaps local paths, strips the application and stamps the shared runtime input digest. `tools/package-mac.py` expects a reviewed Git history, rejects unexpected identities and generates an ad-hoc signed Apple bundle. It intentionally does not sign a public fork automatically. Use a developer build for ordinary testing. Neither platform receives a commercial signing certificate from these scripts.

The [Windows x64 guide](../tools/windows-release.md) covers the isolated cross-compiler, import inspection, notices, both game IDs, driver simulation and the separate on-machine checks. A successful cross-link, identical inputs or a simulated audio device are **not** tests on a real Windows desktop.
