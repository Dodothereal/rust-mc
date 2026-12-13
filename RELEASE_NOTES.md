# Rust MC · Playtest 16

## Try the east road

Take a log from the fallen cedar on the starter island. Look at another cedar log and press **U** or the middle mouse button. If you have a matching piece in storage, it comes to your belt. If you are carrying a partly used stack, **Shift + U** refills it from your pockets. In Expedition, matching never creates stock. Try it once with an empty pack. Workshop can supply a block when there is room.

Follow the lamps to the mill. Under the striped awning, compare the fired tiles in the light and under the roof. The paving, walls and cuts of timber now share a material palette; adjoining stone pieces keep their borders while changing the centres. Walk back along the shore at sunset. Look for copper in the slate, watch the feet of a flagbuck and trace stray foam back to its inlet.

## Changes

- Reworked wall and cap art for 95 terrain and building materials, including natural stone, timber ends, leaves, toolshed surfaces and the ceramics of the six ports. New contiguous cuts, exposed edges and local colour variation. Close-up and grazing camera checks now include parcels and full hand grips.
- Reworked animal silhouettes, joint movement, wing strokes, idle poses, ground contacts and foot timing. The flagbuck uses a separate transition for browsing. Its run is checked on a level test lane; this is not full-body inverse kinematics on arbitrary terrain.
- Revised reflected light, ambient mist, bright sand, leaf shafts and near-water glints. Flow lines follow local channel direction. Existing sand falls, source and outlet rules and the courier’s protected footing remain part of the regression checks.
- Restored the search, close and return symbols, their shadows and HUD pips at the smallest tested framebuffer scales. Hover hints avoid adjacent controls. The same personal grid, nine-cell workstations, gear, second hand, coffer and quick-transfer controls remain.
- New app title and independent **Cairncurrent** data root. No automatic import of earlier worlds. [Copy a backed-up save](docs/SAVES.md) through the title screen or the documented one-file command. Do not mix data folders or use an older executable to edit the new copy.

## What the two packages mean

The **Apple silicon** and **Windows x64** builds use the same release source, generated materials, WGSL, recipe tables and 48 kHz stereo mixer. Each has its own audio and window adapter. The macOS application has a local development signature only and is not notarized. The Windows ZIP contains an unsigned PE32+ x86-64 application for Intel/AMD, not an ARM executable. It is cross-built. Its native launch, device sound, graphics and playthrough remain unverified. Keep both sets of dependency notices with their respective binary.

The distant coast extends to a **100-chunk visual survey**. It is simplified scenery, not 100 chunks of live physics, wildlife or editable terrain. Local detail is adjustable from 6 to 18 chunks. High-quality grazing samples, extra silhouettes and atmospheric lighting have a real cost. Use [the repeatable measurement route](docs/BUILD.md) to compare individual machines. A hidden render time is not a displayed frame rate.

This is an original, single-player work in progress. Back up your charts and keep the previous version until you have checked your copied worlds.
