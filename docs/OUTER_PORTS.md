# The Outer Ports

A field note for newly surveyed charts. Old saves keep their earlier coast and any buildings you placed on it. The new materials can still be made on an earlier coast once you resume it in the new build.

## First walk

On a fresh **64010** expedition, face east from the landing. Keep just north of your starting position, around **z 2**. Jump up the rises. The green-tiled arch begins at **x 32**. Cross it, then follow the path between the pairs of lamps. The road bends twice. A compass inlay in the paving and the large paddle wheel mark the entrance to the Tideworks.

There is no toll or key. Walk through the striped canopy. Right-click the kiln inside. To try the new stoneware, bring **two ochre clay, one verdigris and one shell sand** for six celadon blocks. Close the kit while the batch fires and stay by the kiln to collect it. The gallery stairs lead to the drying floor. Near the corner tower, take the winding stair from the loft up to the watch room.

Follow the **brick** arcade west for Dyer’s Row instead. The spindle in the lane is a real workstation; the coffer opposite is empty until you put something in it. The upper rooms open onto small balconies. All of these buildings are made of ordinary mineable pieces, not painted scenery.

## Six houses

The table gives the centre of one guaranteed example of each house. Heights, colours and handedness can differ with the chart. North and south are cross-country walks. On other shores, reach the original passage first. The east road begins partway out, not at the tidebell.

| Shore | Landmark | x, z | Look for |
| --- | --- | --- | --- |
| Lantern Sound | Tideworks | 144, 2 | Brine channel, paddle wheel, two bridges, drying floor and lantern tower |
| Lantern Sound | Dyer’s Row | −144, 2 | Twin shopfronts, fabric hung across an open lane, dye vats and balconies |
| Lantern Sound | Chime Foundry | 0, 162 | Sawtooth glass roof, twin stacks, casting bell, raised catwalk and kilns |
| Lantern Sound | Prism Baths | 0, −183 | Open oculus, glazed dome, shaded alcoves and steps into a three-deep pool |
| The Glassdeep | Fathom Archive | 144, 2 | Copper reading gallery, wall of stars and shelves under a barrel vault |
| Cloud Orchard | Kite Loft | 144, 2 | Tethered kites, suspended planters, watered berry beds and a high crossing |

Other districts can appear farther out, including the other shores. A building has one of four variations, with a possible mirror, rather than a unique authored floor plan every time. The wheel, cast bell, kites and star map are **static** block sculptures. You can mine them. They are not vehicles, machines, instruments or portals. Kilns, spindles, coffers, growing beds, glass, water, lighting, salvage and placements use the game’s existing systems.

## Materials and provenance

Twenty-eight placeable articles follow Bellglass, from Salt ashlar through Star marquetry. They include four masonry bonds, two plasters, four timber cuts, three woven products, three scalloped roofs, two metals, three glazed or inlaid tiles, three dyed fabrics, two lanterns, a chart shelf and marquetry. Each has a paid recipe, a distinct cap and a wall cut. Old article and recipe indices are unchanged.

All six house plans, two approach arcades, marker layouts, block names, ingredient combinations and 56 new texture cuts are original work for Rust MC. The drawings live in `src/port_houses.rs` and `src/workshop_tiles.rs`. The latter computes the 32 × 32 ceramic and metalworking motifs. `src/shore_inks.rs` resolves them into the same pigment families as the local stone and wood. Geometry, craft ingredients and lighting use Rust MC’s existing voxel and station systems. No external imagery, reference captures, downloaded assets, third-party blueprints, texture packs, schematics, models or new dependencies were used.

## Reproduce the checks

```sh
cargo test --release --locked --offline terrain::districts::
cargo test --release --locked --offline port_goods
cargo test --release --locked --offline port_ceilings
cargo test --release --locked --offline port_material_sheet -- --ignored
cargo test --release --locked --offline port_plates -- --ignored --test-threads=1
cargo test --release --locked --offline signal_road_plates -- --ignored --test-threads=1 --nocapture
```

The plate runs need a working GPU backend. They write PNGs to `captures/districts/`, not to a player’s shelf.

- **Road-01 through Road-09** follow the same scripted expedition as the headless walking test: actual starting pose and empty belt, look, forward, jump, right-click, dig, collect, save, reopen, replace and reopen again. The test synchronously fills nearby chunks as it crosses seams; its frame timing does not measure live streaming. It starts after chart creation. The title menu is not part of this test.
- **Mill, Row, Foundry, Baths, Archive and Loft** are HUD-off spectator studies, not earned travel. Each has a day exterior (0), detail (1) and night exterior (2). **materials.png** is the cut sheet, cap above wall in catalogue order.
- The workshop matrix supplies the exact fixture stock at a generated kiln or spindle. Each order first runs one ingredient short. The test checks the debit, output, duplicate presses, pausing a hot job with the kit open and reopening a half-fired celadon batch. These checks do not claim a player harvested every input.
- The dry-route search tests two cells of standing space, one-block steps, jump clearance, both handednesses and all four variants at the six example sites. This is a geometric test. It is not a recorded human traversal of every stair. The separate walking test covers the eastern road on 64010.
- Seven seeds compare the central 64 × 176 columns on all three shores to the prior edition, including cells, rain cover and opaque height. Another sweep checks both signed approaches, repeated stamps beyond the first ring, all sixteen protected observatory areas and exact near/skyline cuts. The skyline shows a sampled baseline, not a second fully simulated world or a preview of every player edit.

## First Light

A Sun lantern, Honey lantern or Pool lantern can light a berth. Put one beside the berth at the same height or one block up. Raw sunstone, glowing glass and a working kiln do not count. A built roof still needs to cover both the berth and your standing tile at the same height. Try celadon over the berth and a cobalt rosette over your tile. Run `cargo test --release --locked --offline port_berth` to check placement, marking, disk recovery and the unlit fallback.
