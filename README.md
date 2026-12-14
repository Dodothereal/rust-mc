# Rust MC

A voxel survival game set on three shores of the same tide. Sail the Sound, raise a garden under glass and find a way home from an orchard above the clouds.

![Approach to the Tideworks on an empty-kit expedition](images/tideworks.png)

**Follow the lamps east.** There's a working mill beyond the ridge. Take a piece of the parquet up, put it in storage, close the pack, then aim at the next board and press **U**. The salvage jumps back into your hand. Mend the floor, leave it open to the sea, or carry the timber home. The shore remembers.

**Playtest 21 · source only** · [First workbench](#one-log-four-timber) · [Field guide](docs/FIELD_GUIDE.md) · [Build and test](docs/BUILD.md)

## Two ways in

**Expedition** starts with empty hands. Build a skiff, tune a tidal bell or leave a light burning over a dry berth. Befriend a leaf skipper and give it a pannier. If you send it across a channel for berries, you'll need to build it a walkable path.

**Workshop** opens the same coast with a supply of materials. Press **B** for the block library. Try propping up shell sand on a board, then cut the board out. Or carve a channel beside the sea, watch the water turn a corner and seal the inlet. Sand drops through water. Runoff without a source drains away.

| On the ridge | Crossing by skiff |
| --- | --- |
| ![Lanterns marking the east road](images/lantern-cut.png) | ![Homeward passage on a skiff](images/skiff.png) |

## Pick with a free hand

Aim at a ripe roseberry bush and right-click. The timber or lantern in your working hand stays put. If your other hand is free, it reaches for the fruit. The three berries go straight into your pack, not into an extra pocket.

## Carry the light

| Between the branches | Below the shore |
| --- | --- |
| ![Shafts through the blossom grove on a Workshop walk](images/canopy.png) | ![Carried lantern revealing a natural stone corridor](images/grotto.png) |

Head below ground with the sun lantern. Switching to another item lets the light fade from the rock around you. On the way out, look for the separate rings at the ends of cut logs and the copper seams in the slate.

## Above the baths

![Flight over the cedar terraces and the Prism Baths](images/ridge.png)

In Workshop, press **V** if you’re not already flying and hold **Space** to rise above the pier. Fly north over the ridge. The tall cedars keep their uneven shoulders as you climb, and smaller trees come into view between them. This flight uses ten chunks of detailed terrain and a simplified 100-chunk outer survey.

## One log, four timber

1. Choose an empty shelf and press **Enter**. On the first shore of seed `64010`, head north from the pier and step west to the fallen cedar. Hold **left click** to cut a log and walk over it.
2. Open **E** and put the log in a crafting well. Take the four timber and put them in a pocket.
3. Click the bench icon. It lays one timber in each well. Collect the bench from the output, move it to your belt, close **E** and right-click bare ground.
4. Right-click the bench. Three limestone across the top and two **more** timber down the middle make a stone pick.

| In your pack | On the bench |
| --- | --- |
| ![Fitted oilskin cap, boots and both hands in the kit](images/pack.png) | ![Stone pick pattern and output](images/bench.png) |

## Controls

| In the world | Action |
| --- | --- |
| W A S D · mouse · Space · Shift | Walk · look · jump · crouch |
| Left click · right click | Gather · interact or place |
| Shift + right click | Place against a usable surface |
| Wheel or 1–9 · X | Select a belt pocket · exchange hands |
| U or middle click · Shift + U | Match a visible block · refill the active stack |
| E · M · G · Esc | Pack · chart · journal · release the pointer |
| F5 · F12 | Save · photograph the game |

| In the pack | Action |
| --- | --- |
| Left click · right click | Pick up, merge or swap · take half or place one |
| Left drag · right drag | Spread a stack · place one per cell |
| Shift + click · double-click | Quick move · gather matching items |
| 1–9 · F | Exchange with the belt · exchange with the left hand |
| T · L · R | Order book · search · unroll extra storage |
| Tab · arrows · Enter · Space | Change groups · move · primary · secondary |
| Click outside | Drop the carried stack into the world. Right click drops just one. |

## Downloads and platform status

This is the public source snapshot. Paired Apple silicon and Windows x64 downloads are not published. [Build from source](#build-from-source) to try it. Windows x64 has only been cross-built and inspected, not run on Windows.

Earlier public snapshots: [P17 ZIP](Rust-MC-v0.1.0-playtest.17-source.zip) · [P18 source](../../tree/playtest-18-source) · [P19 source](../../tree/playtest-19-source) · [P20 source](../../tree/playtest-20-source). The exact [P21 snapshot](../../tree/playtest-21-source) is also pinned.

**Coming from Playtests 16 through 20?** These versions and Playtest 21 open the same **Cairncurrent** worlds. Quit the game and back up the data folder before switching. For older playtests only, copy one voyage into an empty shelf: drop a supported JSON on the title screen and press **I** to confirm. [Save locations, migration and rollback](docs/SAVES.md).

## Build from source

Use a Rust toolchain supporting edition 2024, a native linker and a graphics driver compatible with wgpu.

```sh
cargo test --release --locked
cargo run --release --locked
```

The first build downloads the dependencies pinned in `Cargo.lock`. Play is local. The game builds its tiles, models and sound in code. No external game, asset pack, service or account is required.

[Outer ports](docs/OUTER_PORTS.md) · [Wildlife](docs/WILDS.md) · [Art and dependency notices](docs/ASSETS.md) · [Playtest notes](RELEASE_NOTES.md)

Rust MC is an independent, original project. It is not a port or a mod. The screenshots are direct renders from this game.
