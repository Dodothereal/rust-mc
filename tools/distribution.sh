#!/bin/sh
# Build every dependency with remapped source paths, not only the game crate.
# Delimited flags keep checkouts containing spaces safe. Use an isolated
# output directory so a developer build never replaces the release candidate.
set -eu
cd "$(dirname "$0")/.."
root=$(pwd -P)
sep=$(printf '\037')
cargo_home=${CARGO_HOME:-"$HOME/.cargo"}
toolchain=$(rustc --print sysroot)
export CARGO_TARGET_DIR="$root/target/distribution"
export CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builder${sep}--remap-path-prefix=$cargo_home=/deps${sep}--remap-path-prefix=$toolchain=/toolchain${sep}--remap-path-prefix=$root=/src/cairncurrent${sep}--remap-path-prefix=$CARGO_TARGET_DIR=/build"
CAIRNCURRENT_SOURCE_ID=$(python3 tools/windows-pair.py stamp .)
export CAIRNCURRENT_SOURCE_ID
cargo build --locked --release "$@"
python3 tools/check-metadata.py target/distribution/release/cairncurrent
