# Rust MC · Playtest 17

## Across the canopy

Walk the tree line behind the Prism Baths. The far cedars used to turn blue-green as the detailed forest gave way to a simplified survey. Their crowded crowns now carry the painted leaf plates and local tint from the forest floor. You can still spot the transition in the shape of the branches. Try flying in Workshop for a better view: press **V** if you’re not already flying, rise with **Space** and fly north from the pier.

## Changes

- A paused pack, open coffer or pause menu no longer needs a new 3D render for every mouse movement. The pointer, gear preview, contrast pass and interface still update. A moved camera, changed lighting, new mesh, wind, rain, actor or held-item pose invalidates the old surface. Active play always draws a new frame.
- Light passes through water without a separate full-resolution texture copy interrupting the drawing sequence. The same source texels still feed the water and transparent geometry at the same resolution. Simplified scenery extends to the same 100-chunk radius; 6–18 chunks remain available for local detail.
- Hover over either timber in the stone pick pattern at a workbench. Its label clears the crafting arrow and the entire result, including at a 640 × 380 drawable. The personal crafting wells get the same protection.
- This is a rendering and interface update. It does not change player movement, crafting costs, sand and water rules, the courier’s dry-footing checks or the save format.

## Existing worlds

**Playtest 16 and 17 open the same charts.** Close both games and back up your **Cairncurrent** folder before switching. Do not copy version 16 into the importer or leave both versions running. For older files, [copy one supported voyage](docs/SAVES.md) from its original folder.

## What the two packages mean

The **Apple silicon** and **Windows x64** builds use the same release source, generated materials, WGSL, recipe tables and 48 kHz stereo mixer. Each has its own audio and window adapter. The macOS application has a local development signature only and is not notarized. The Windows ZIP contains an unsigned PE32+ x86-64 application for Intel/AMD, not an ARM executable. It is cross-built. Its native launch, device sound, graphics and playthrough remain unverified. Keep both sets of dependency notices with their respective binary.

The distant coast extends to a **100-chunk visual survey**. It is simplified scenery, not 100 chunks of live physics, wildlife or editable terrain. Local detail is adjustable from 6 to 18 chunks. The shapes of distant branches and buildings are simplified. Lighting and animated foliage still cost time. Use [the repeatable measurement route](docs/BUILD.md) to compare individual machines. A hidden render time is not a displayed frame rate.

This is an original, single-player work in progress. Back up your charts and keep the previous version until you have checked your copied worlds.
