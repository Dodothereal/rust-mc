# Rust MC · Playtest 20

## More water in view

Launch a skiff with **Controls and suggestions** off. The sail, speed and course stay in the corner, but the three lines of steering instructions no longer cover the water. The compass and the prompt at a reachable light still work. Tap **F2** while moving to bring the controls back. Tap it again to tuck them away.

The launch and folding notices stay short, even when you change the setting mid-message. The optional reminders at the channel and the Cloud Orchard crossing now follow the same switch. **H** still hides the whole HUD.

[Try the route](docs/FIELD_GUIDE.md) · [Replay the first two lights](docs/BUILD.md)

## Existing worlds

**Playtests 16 through 20 open the same charts.** Close the game and back up your **Cairncurrent** folder before switching. Only run one version at a time. There’s no import step for those versions. For older files, [copy one supported voyage](docs/SAVES.md) from its original folder.

On old charts a floating-point clock could stop advancing after many hours of play. Starting in Playtest 19, periodic saving counts active simulation steps instead. **F5** and normal exit still save. If you switch back to Playtest 18 or earlier, use **F5** and quit normally rather than relying on its automatic timer.

## What the two packages mean

The **Apple silicon** and **Windows x64** builds use the same release source, generated materials, WGSL, recipe tables and 48 kHz stereo mixer. Each has its own audio and window adapter. The macOS application has a local development signature only and is not notarized. The Windows ZIP contains an unsigned PE32+ x86-64 application for Intel/AMD, not an ARM executable. It is cross-built. Its native launch, device sound, graphics and playthrough remain unverified. Keep both sets of dependency notices with their respective binary.

The distant coast extends to a **100-chunk visual survey**. It is simplified scenery, not 100 chunks of live physics, wildlife or editable terrain. Local detail is adjustable from 6 to 18 chunks. The shapes of distant branches and buildings are simplified. Lighting and animated foliage still cost time. Use [the repeatable measurement route](docs/BUILD.md) to compare individual machines. A hidden render time is not a displayed frame rate.

This is an original, single-player work in progress. Back up your charts and keep the previous version until you have checked your copied worlds.
