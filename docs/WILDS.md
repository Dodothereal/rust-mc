# Tidewatch · field notes

A spoonbill's bill closes as it feeds. A hermit can hurry off sideways without
looking where its shell is going. In the trees, lower your stance and hold a
roseberry: the white-tailed flagbuck and the long-eared thistle will approach
instead of scattering. It costs nothing to watch them. The axolotl, with its
chain of glowing tail scales, lives only on the dry banks of the Glassdeep.

## When the woods answer

On an expedition, after two minutes of play, travel beyond the landing and
look for a guardian on natural ground. Not every patch of land has one.

| Shore | Watcher | Warning | Possible loss | Recovery after hitting |
| --- | --- | ---: | ---: | ---: |
| Lantern Sound | Sawtooth, a six-footed reef crawler | 1.35 s | 2 | 3.5 s |
| The Glassdeep | Deep Iris, a hovering shutter-eye | 2.00 s | 3 | 4.5 s |
| Cloud Orchard | Sunwheel, a winged ring of lights | 1.65 s | 2 | 4.0 s |

A warning chime and a crown of closing lights signal the danger. Run out of
range, move sideways out of the committed arc, or put cover between you and
the watcher. Crouching helps you avoid attracting attention in the first
place. Alternatively **aim at the body and right-click during the warning**.
Two longer gold pinlights in the crown confirm aim; the block outline behind
the watcher disappears. Sea-green tips and a folded pose mark a successful
truce. The territory rests for 90 seconds of play on that shore. A miss goes
to the usual item or block action. Shift reserves the normal alternate action.
This is not a weapon, an item grant, a food cost or a way to collect drops.

A watcher cannot hurt you in the workshop, on the skiff, during a crossing,
near the landing, a gate or your berth, or in the first three seconds after
a restore, crossing or recovery. Opening a menu freezes the encounter.
If multiple waves coincide, only the largest loss is submitted to the normal
health and immunity rules for that step.

## Scope and provenance

- Five passive species and three guardians are additions to the existing
  shore life, not replacements for the companion or pollinators.
- Meshes, colours, rigs, gait cycles, fleck patterns and gestures were
  composed in Rust for this project. No external models, images, patches
  from other games, reference captures, downloaded assets or imported
  animations were used. The existing game supplies the cuboid joint pass,
  procedural terrain tiles, light and audio cues. The contact shade is a
  local approximation, not a second shadow map.
- Families are keyed by seed, shore and an 11 × 11 territory. A resident
  stays in its own patch and chooses one grounded step at a time. It can
  negotiate a clear single step; it cannot cross a missing floor, swim,
  jump two blocks or phase through a low lintel. An invalidated route retires
  the resident rather than snapping it to the player. These are local
  encounters, not a world-scale simulation or a pathfinder.
- The active journal holds up to 48 residents per shore. A far, unloaded
  territory can be repopulated on return. A truce belongs to the territory,
  not the current actor, and survives culling. Up to 48 active truces per
  shore are remembered, oldest displaced first. Other shores do not tick.
  Save rows include current cell, crossing, pose and encounter timers.
  Earlier charts with no wildlife key begin with an empty journal.
- Detailed coat tessellation is reserved for the nearest eight metres.
  Supplemental small features and ground contacts fade or drop at distance.
  Wildlife is local even when a distant coast can still be seen.

## Tracking a hoof

Watch the near foreleg of a moving flagbuck. The knee flexes over the
planted hoof; the hoof rolls forward on release. The other diagonal pair
then takes the weight. The stride follows distance travelled along each
step rather than a free-running idle clock. The browsing head has its own
eased pose and will not bob into the ground each time a foot lands.

Run `cargo test --release --frozen planted_mesh_reaches_the_floor_without_skating`
for a level straight track. The test samples the actual articulated mesh at
120 Hz. It does not certify planting during jumps or on uneven steps. The
[rendered gait study](BUILD.md#compare-the-pictures) retains the pose record
alongside its fixed, side-on camera. Use the field reel below to see
turns, uneven terrain and other species.

## Evidence

Run against an **unused** capture directory. The reel deliberately stages
one starting view per species on real, generated terrain, not a continuous
earned journey. Each start sets the visitor position, play clock, visit
mask, camera, resident's initial heading and pause, and clears arrival grace.
It does not edit blocks, grant items, prescribe paths, alter health or
inject contact outcomes. The camera tracks the passive subjects and the
last guardian's resting movement. The controls are Shift on the first five
cuts, no intervention at the reef crawler, S to retreat from Deep Iris and
an actual right-click on Sunwheel. The last truce must survive a disk
round trip. `wilds.txt` records motion bounds and health for each cut.

```sh
cargo test --release --locked --offline wilds
cargo build --release --locked --offline
target/release/cairncurrent --wilds-review captures/tidewatch-stills
swiftc -O tools/encode-film.swift -o target/encode-tidewatch
swiftc -O tools/mux-score.swift -o target/mux-tidewatch
target/release/cairncurrent --wilds-film captures/tidewatch-take \
  | target/encode-tidewatch captures/tidewatch-silent.mp4
target/mux-tidewatch captures/tidewatch-silent.mp4 \
  captures/tidewatch-take/score.wav captures/tidewatch.mp4
```

The two Swift utilities are for macOS. The raw stream is 1280 × 720 RGBA at
30 fps. The eight cuts total 462 frames (15.4 seconds), with 120 fixed steps
per second and no desktop or microphone capture.
