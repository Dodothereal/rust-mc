# Rust MC · Playtest 18

## Along the cedar ridge

Choose **Workshop** on the first shore. Press **V** if you’re not already flying, hold **Space** to rise above the pier and head north. Watch the tall cedars on either side of the Prism Baths. You should be able to follow a treetop as it heads into the distance without seeing it turn into a stack of fat, even tiers.

The inner survey now samples each tree’s actual seed, root, species and height. Cedar shoulders and the tips of broadleaf branches follow the same growth pattern as the full tree. Each simplified crown still uses a few painted volumes, not a second copy of the playable forest. At the most distant levels, trees still stand in groups. Small silhouette changes remain possible as a new area loads.

## What happens behind you

The renderer keeps the order of every terrain face that could reach the camera or cast a shadow. It skips work on the backs of larger rock, timber and foliage patches when a whole direction faces away. The decision leaves room for leaves moving in a storm. Flowers and other two-sided ground cover stay in the draw. Water, glass and the player’s hand keep their own passes.

This change doesn’t lower the resolution, move the horizon closer or turn off effects. The main terrain generator, ground cover, controls, recipes and save format are unchanged. [Build notes and comparison tests](docs/BUILD.md) describe how to check the tradeoff on your system.

## Existing worlds

**Playtests 16, 17 and 18 open the same charts.** Close the game and back up your **Cairncurrent** folder before switching. Only run one version at a time. There’s no import step for those three versions. For older files, [copy one supported voyage](docs/SAVES.md) from its original folder.

## What the two packages mean

The **Apple silicon** and **Windows x64** builds use the same release source, generated materials, WGSL, recipe tables and 48 kHz stereo mixer. Each has its own audio and window adapter. The macOS application has a local development signature only and is not notarized. The Windows ZIP contains an unsigned PE32+ x86-64 application for Intel/AMD, not an ARM executable. It is cross-built. Its native launch, device sound, graphics and playthrough remain unverified. Keep both sets of dependency notices with their respective binary.

The distant coast extends to a **100-chunk visual survey**. It is simplified scenery, not 100 chunks of live physics, wildlife or editable terrain. Local detail is adjustable from 6 to 18 chunks. The shapes of distant branches and buildings are simplified. Lighting and animated foliage still cost time. Use [the repeatable measurement route](docs/BUILD.md) to compare individual machines. A hidden render time is not a displayed frame rate.

This is an original, single-player work in progress. Back up your charts and keep the previous version until you have checked your copied worlds.
