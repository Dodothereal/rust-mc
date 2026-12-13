#!/bin/sh
# Isolated Rust and LLVM-MinGW compiler bundle. Never runs install.sh.
# Usage: sh tools/windows-sdk.sh /absolute/path/to/empty/directory
set -eu
umask 077
test "$#" -eq 1 || { echo "Provide a fresh absolute SDK directory." >&2; exit 2; }
case "$1" in /*) ;; *) echo "Use an absolute directory." >&2; exit 2 ;; esac
test "$(uname -sm)" = "Darwin arm64"
test "$(rustc --version)" = "rustc 1.100.1 (20ddd0171 2026-11-25)"
mkdir "$1"
cd "$1"
mkdir downloads tmp
export TMPDIR="$PWD/tmp"
rust=rust-std-1.100.1-x86_64-pc-windows-gnullvm.tar.xz
llvm=llvm-mingw-20261202-ucrt-macos-universal.tar.xz
# Rust hash from rustup's pinned 2026-11-27 distribution manifest.
# LLVM from https://api.github.com/repos/mstorsjo/llvm-mingw/releases/tags/20261202
get() {
    curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 --max-time 300 \
       --output "downloads/$1" "$2/$1"
    printf '%s  %s\n' "$3" "downloads/$1" | shasum -a 256 -c -
    tar -xJf "downloads/$1"
}
get "$rust" https://static.rust-lang.org/dist/2026-11-27 \
    3bb7db0c0ccd10dd6f4c4f15929d0a0f7552e6972a3957121c3252d69369d3d7
get "$llvm" https://github.com/mstorsjo/llvm-mingw/releases/download/20261202 \
    cbf33e0d169989c45f250c01e22f6db85471def1c53474a9b408419de2f2e4fa
echo "Windows x64 SDK ready, no global changes."
