# Chart and save compatibility

**Playtests 16 through 20 share the same four shelves.** They read and write **format 16** inside **Cairncurrent**. Close the game, copy the complete folder to a separate backup and keep each download in a separate location. Run only one version at a time. There’s no import step between these versions. Progress saved in one build changes what the others see. To restore an earlier state, close the game and use your backup.

Since Playtest 19, the game schedules a periodic write after 4,200 active simulation steps (about 35 seconds). Pausing does not consume that interval. Opening an old world, manually saving or restarting begins a fresh interval. Earlier builds could miss automatic writes on older charts. Use **F5** and quit normally before switching builds. No timer can recover changes already lost in an earlier session.

For files from Playtest 15.1 or earlier, use the one-file procedure below. Rust MC does not search old folders or migrate files at launch.

## Where the files are

| System | Data directory |
| --- | --- |
| macOS | `~/Library/Application Support/Cairncurrent` |
| Windows | `%LOCALAPPDATA%\Cairncurrent` |

Shelf **01** uses `charts-v16/` immediately within the data directory. Shelves **02** to **04** use `shelf-02/charts-v16/`, `shelf-03/charts-v16/` and `shelf-04/charts-v16/`. Each has independent `expedition.json` and `workshop.json` slots. An early-edition import uses `early-expedition.json` or `early-workshop.json` instead. Use **L** on the title screen to switch to those charts when present. In-game photographs go in `Pictures/`, next to the first shelf.

A normal save is requested every 4,200 active simulation steps (35 seconds of play) after opening a chart or attempting a save. Pausing, reading the journal and skipping the night do not count as active play. This interval does not depend on the age stored in older charts. Use **F5** in the world before leaving. Check for any warning. Do not copy a live shelf while it is being written.

## Copy one voyage from 15.1 or earlier

1. Pick a **known save JSON** written by the earlier voxel playtest. For example, on shelf 01 of playtest 15.1 it was `charts-v15/expedition.json` under that app’s data directory. A shelf 03 workshop was `shelf-03/charts-v15/workshop.json`. Do not choose an unrelated game’s data, a directory or a renamed file.
2. Launch Rust MC and select an empty shelf **01–04**. Drop the **one** JSON file on the title screen. Press **I** to confirm the displayed shelf while the prompt is active, or **Esc** to cancel. A drop by itself does not read or import the chart.
3. Check that the copy notice names the right mode and shelf. Start that mode, inspect your items and home, save and reopen the new chart. Keep your older copy until you are satisfied.

The alternative command-line path performs the copy with no second prompt. In the source checkout:

```sh
cargo run --release --locked -- --import-playtest "/absolute/path/to/expedition.json" 2
```

The importer accepts supported revision **1** files from the first two playtests and revisions **3–15**, including point releases that shared those schemas. It validates the chart before committing a new destination. It preserves the world’s generation rules and the player's mode. It refuses incompatible or malformed saves, current or future formats, links, directories, files over 128 MiB and occupied destinations. A valid import makes a **new copy**. It does not update, move or remove the original. To roll back, close Rust MC and open the original in its matching build. Changes made to the new copy do not travel backwards.

## What to do if a write fails

Keep the game open. Check the message: a changed slot, a refused snapshot and common operating-system errors require different remedies. A second client should not overwrite a newer chart. Close duplicate sessions carefully and keep both copies. Retry **F5** after correcting a storage problem. A close can also preserve an independent file named `recovered-…json` beside the chart if it cannot replace the original. A recovery file is not selected automatically. Back up the entire directory before comparing files. If the primary and recovery writes both fail, the close handler does not report a successful save.

Normal writes take a file lock, check the last-known chart fingerprint, flush a temporary file and publish it in the same directory. New files require a no-overwrite hard link. Use a local filesystem supporting links, locks and atomic rename. Keep backups. This is not a guarantee against power loss, disk failure or files being changed outside the program.

## Testing on disposable shelves

Set `CAIRNCURRENT_PARENT` to an **absolute, separate parent** if you need a scratch data folder. The game appends `Cairncurrent`. Do not point it inside an old installation. Previous data overrides are not used. Only the private test harness exercises older internal side-by-side layouts in synthetic, unbranded folders.

```sh
cargo test --release --locked save::
cargo test --release --locked wilds::tests::flagbuck_browses
```

The fixtures under `tests/fixtures` are generated scenarios, not personal save files. They cover both early encodings, changed shelves, name and mode isolation, timed devices, inventory state, a moving courier, hand-built spans, shelter recovery, crop growth, territories, gear and currents. Format 16 records its own format tag and a bounded feeding transition for the flagbuck. Earlier saves do not require that pose. Tests include directed copies from both revision 15 modes, wrong and future inputs, occupied destinations and a sentinel directory that must never be written.
