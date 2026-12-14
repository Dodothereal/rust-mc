# Windows x64 release lane

Build from a **trusted, frozen** `git archive --prefix=cairncurrent/ --format=zip`. Source archive hash is required. Cargo build scripts and the app's original compass raster execute in the build environment; neither this nor a checksum makes it safe to run arbitrary third-party sources.

## Build on Apple silicon

Requires stock Apple command-line tools, Python 3.9+, and Rust 1.100.1 for aarch64-apple-darwin with Cargo, rustc and the Rust standard-library copyright index. Use an isolated location for the SDK, Cargo cache and builds. Set `ROOT` to an absolute directory on the intended external volume. Do not mix the Windows build with the game’s worktree, signed macOS release or ordinary developer targets.

```sh
# One time only if these pinned archives are not already provisioned:
sh tools/windows-sdk.sh "$ROOT/sdk"
# Use a dedicated cache for registry metadata and crates. --fetch only when
# first populating it from the frozen Cargo.lock, never for a sealed rebuild.
python3 tools/windows-build.py "$ARCHIVE" "$SOURCE_SHA" \
  --sdk "$ROOT/sdk" --output "$ROOT/build-a" --cargo-home "$ROOT/cargo-home" --fetch
python3 tools/windows-build.py "$ARCHIVE" "$SOURCE_SHA" \
  --sdk "$ROOT/sdk" --output "$ROOT/build-b" --cargo-home "$ROOT/cargo-home"
cmp "$ROOT"/build-a/dist/*-Windows-x64.zip "$ROOT"/build-b/dist/*-Windows-x64.zip
python3 tools/windows-audit.py check "$ROOT"/build-a/dist/*-Windows-x64.zip
```

The optional setup script downloads only two official HTTPS archives, verifies SHA-256 before extraction and does not run an installer. Hash sources: [Rust 1.100.1 channel manifest](https://static.rust-lang.org/dist/2026-11-27/channel-rust-stable.toml), [LLVM-MinGW 20261202](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202). Compiler and linker are scoped to this process. Seed an offline build with copies of Cargo's `registry/index` and `registry/cache` if those already exist, omitting `--fetch`. No global Windows SDK, Wine or cross-target installation is required.

The tool builds release `x86_64-pc-windows-gnullvm` with the original Rust sources, original icon rendered at ten sizes, Windows version resources and a GUI subsystem (no console). It uses the static MinGW support runtime and Windows’ own UCRT, remaps build paths and zeros the PE timestamp. The original source is checked again after compilation. The ZIP is deterministic for the pinned toolchain and host zlib. Each release has exactly one top-level folder with `Rust MC.exe` and `Notices.txt`. Do not distribute any files in the SDK, Cargo cache, build logs or private audit metadata as part of the player ZIP.

`audit.json` records ZIP and payload SHA-256, machine, inventory, static import names/symbols and compiler receipt. The pure-Python reader independently compares imports with LLVM, verifies DEP, high-entropy ASLR, resource types, executable entry point and ZIP entries, and tries extraction through Python and macOS unzip. Host identity checks inspect uncompressed contents. If new dependencies add an import, investigate it and its redistribution terms before extending any allowlist. Static imports are not a full list of optional dynamically loaded graphics drivers. wgpu 30 tries DXC where available and otherwise supports the built-in FXC fallback. Do not distribute an arbitrary third-party DLL.

## Windows acceptance is separate

Intended for updated Windows 10 or 11 **x64** with a supported graphics driver. No native ARM64 package. This is an unsigned private playtest, not a signed Windows installer. Cross-linking and inspecting files do not establish that the game launched. Do not disable SmartScreen, antivirus or system security. Confirm the trusted ZIP hash before execution.

On a real Intel/AMD Windows test machine:

```powershell
.\tools\windows-smoke.ps1 -Zip <release.zip> -SHA256 <exact hash>
# Add -TestAudio only on builds with the Windows audio backend.
```

A zero process exit is not a presentation result. Earlier probes could exit cleanly with **0/8** real surface frames. This PowerShell harness is separate from the ZIP. It checks the OS and executable, extracts to a fresh directory, scopes saves there and runs `--help`, `--window-smoke` and `--present-smoke` with timeouts. Both graphics probes must emit one complete, consistent eight-frame receipt. The hidden probe may render offscreen and is never counted as proof of presentation. The visible probe must submit all eight frames to the presentation queue with zero offscreen fallbacks. This checks the application's submission path, not what a monitor displayed, frame rate or gameplay.

Use `.\tools\windows-smoke.ps1 -ReceiptSelfTest` to exercise the parser without a game; that does not test Windows graphics. After a real run, keep `windows-smoke.json` and its original stdout/stderr files in one directory. Independently reconcile them with `python3 tools/windows-pair.py presentation PAIR.json DIRECTORY` using the trusted same-build output of `verify` below. This offline cross-check can run on another host and cannot authenticate where the files were captured.

Separately test an interactive launch from Explorer, cursor capture, focus loss and regain, inventory transfers, creating and reopening a fresh save, full-screen resize, graphics performance, audio and clean exit. Windows playtest saves ordinarily use `%LOCALAPPDATA%\Cairncurrent`. Never bundle test saves or rely on global PATH modifications.

Historical note: the unmodified Playtest 14 source has a null non-macOS output device. Its Windows build is intentionally silent. A later Windows audio backend must go through its own tested release, not be substituted into the frozen source archive.


## Paired releases

Run both builds from the **same frozen source** on the Mac. The shared input ID
covers Cargo.toml, Cargo.lock, PLAYTEST, build.rs if present, src, assets and
the synthetic migration fixtures. It hashes relative filenames and bytes, not
timestamps, local identities or Git metadata. The archive SHA-256 additionally
covers docs and packaging tools. The marker is a consistency check, **not** a
digital signature or proof against a maliciously altered binary.

```sh
# Checkout or trusted unpacked archive. For package-mac.py use the clean,
# corresponding release Git checkout; its separate history/privacy checks
# require the repository. Neither digest nor compilation requires Git.
cargo test --release --frozen 'audio::' -- --test-threads=1
python3 tools/windows-test-driver.py --scratch "$ROOT/test-driver"
sh tools/distribution.sh --frozen -j 2
APP=target/distribution/release/cairncurrent
"$APP" --audio-smoke
"$APP" --audio-golden "$ROOT/mac.f32le"
test "$("$APP" --release-id)" = "$(python3 tools/windows-pair.py stamp "$ARCHIVE")"
# Generate the macOS and Windows ZIPs using the release recipes.
python3 tools/windows-pair.py verify "$ARCHIVE" "$MAC_ZIP" "$WIN_ZIP" "$WIN_OUTPUT/audit.json"
```

The pair check validates the two actual binaries, not their names: matching
game digest, Mach-O arm64 and PE32+ AMD64, both version resources, exact
embedded shader(s) and the three pinned fonts, audio imports, probe flags,
Windows package and LLVM receipt. Preserve both artifact hashes and this
report. Do not claim that matching source proves matching runtime performance.

The Windows transport uses WinMM output, not capture. Both transports use the
same FIFO, event and volume logic, stereo float32 renderer at 48 kHz, and
three initial silent 512-frame buffers. Driver, hardware and OS mixing remain
native to each platform. The isolated test-driver shim is only a FIFO/FFI
model: it checks ordinary unmuted samples, startup, spurious and coalesced
events, silent diagnostics, failures and cleanup. It is not a Windows run.
Neither shim nor test cases enter the player ZIP.

`--audio-smoke` is a **silent** device check. macOS mutes only the local queue,
Windows submits zeros after recording the pre-mute signal level. Never change
the system volume. On Windows first confirm the trusted ZIP digest and use
the stock x64 interpreter to run the separate smoke harness. If checking live
audio, use a real machine with an output device. To obtain the offline fixture
on an actual Windows host, from the extracted game folder in PowerShell:

```powershell
$p = Start-Process '.\Rust MC.exe' -ArgumentList '--audio-golden','windows.f32le' -PassThru -Wait
if ($p.ExitCode -ne 0) { throw 'Audio probe failed' }
```

The output path must not already exist. The fixture records 25 event variants
in each of three realms, 48 blocks per event, little-endian interleaved stereo
float32, exactly 14,745,600 bytes. Every event is also checked against the
unqueued synth inside that executable. Copy the two independent outputs to
one verification folder and run:

```sh
python3 tools/windows-pair.py pcm "$ROOT/mac.f32le" "$ROOT/windows.f32le"
```

This reports strict byte identity separately from a per-event float tolerance
(max absolute error 0.0001, RMS 0.00001). Passing tolerance is not the same as
bit identity. The offline result does not test device buffering or speakers.
Do not declare a Windows execution result based on a Mac rerun or simulation.
