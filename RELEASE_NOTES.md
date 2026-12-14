# Rust MC · Playtest 19

## Take a lamp underground

In **Workshop**, select the lantern in slot **5**, then switch back to the timber. Watch the walls, not just the object in your hand. The amber light follows your grip and dies away as you lower it. The honey and pool lanterns cast different colours. This is a local light on visible surfaces, not a second shadow map or a change to the permanent light stored in a building.

The cedar’s end grain and dark bark now belong to the same cut. Copper runs in small seams through slate. The brown lower edge of a grass block continues around its bank. Small raised marks catch the sun at close range and fade before they start to crawl in the distance. The same artwork carries through the world, hand and item strip.

## Look across the water

The open sea used to turn into a flat blue strip where the detailed shore gave way to the distant survey. Both sides now share a moving ripple pattern. The edge of the survey is no longer treated as a shallow riverbed by the foam shader. Refraction and the shape of the distant shore still differ between the two levels.

## What loads first

New ground in front of you gets a turn before distant scenery that already has a usable mesh. The renderer budgets transfers by both patch count and bytes. A cut, placement or other immediate edit still jumps the queue. The terrain builder skips empty space and completely enclosed stone without changing the saved blocks.

The camera and the sun can use separate compact lists of faces from the same vertex buffer. Neither path reduces resolution, view distance, plants or lighting samples. [Build notes and comparison tests](docs/BUILD.md) explain how to check the tradeoff on your system.

## Existing worlds

**Playtests 16 through 19 open the same charts.** Close the game and back up your **Cairncurrent** folder before switching. Only run one version at a time. There’s no import step for those versions. For older files, [copy one supported voyage](docs/SAVES.md) from its original folder.

On old charts a floating-point clock could stop advancing after many hours of play. Periodic saving now counts active simulation steps instead. **F5** and normal exit still save. If you switch back to an older version, use **F5** and quit normally rather than relying on its automatic timer.

## What the two packages mean

The **Apple silicon** and **Windows x64** builds use the same release source, generated materials, WGSL, recipe tables and 48 kHz stereo mixer. Each has its own audio and window adapter. The macOS application has a local development signature only and is not notarized. The Windows ZIP contains an unsigned PE32+ x86-64 application for Intel/AMD, not an ARM executable. It is cross-built. Its native launch, device sound, graphics and playthrough remain unverified. Keep both sets of dependency notices with their respective binary.

The distant coast extends to a **100-chunk visual survey**. It is simplified scenery, not 100 chunks of live physics, wildlife or editable terrain. Local detail is adjustable from 6 to 18 chunks. The shapes of distant branches and buildings are simplified. Lighting and animated foliage still cost time. Use [the repeatable measurement route](docs/BUILD.md) to compare individual machines. A hidden render time is not a displayed frame rate.

This is an original, single-player work in progress. Back up your charts and keep the previous version until you have checked your copied worlds.
