#!/usr/bin/env python3
"""Build a pinned Windows x64 release from a frozen Rust MC archive on Apple silicon.

No changes to the archive, no autoinstall, no bundled build dependencies. Toolchain
is provisioned once with windows-sdk.sh. Python 3.9+, rustc and cargo on PATH.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import struct
import subprocess as sp
import sys
import zipfile
import zlib

TRIPLE = "x86_64-pc-windows-gnullvm"
RUST = "1.100.1"
LLVM = "llvm-mingw-20261202-ucrt-macos-universal"
ICON_SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


def check(test, why):
    if not test:
        raise SystemExit(why)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(args, cwd, capture=False, **kw):
    return sp.run([str(x) for x in args], check=True, cwd=cwd,
                  stdout=sp.PIPE if capture else None, **kw).stdout


def unpack(archive, expected, working):
    """No executable links or writes outside work/, even in test archives."""
    check(re.fullmatch(r"[a-f0-9]{64}", expected) and sha(archive) == expected,
          "Frozen archive SHA-256 mismatch")
    with zipfile.ZipFile(archive) as z:
        names = set()
        check(sum(m.file_size for m in z.infolist()) < 128 << 20, "Oversized source archive")
        for m in z.infolist():
            name = m.filename.rstrip("/")
            parts = name.split("/")
            check(parts[0] == "cairncurrent" and all(x not in ("", ".", "..") for x in parts)
                  and name.casefold() not in names and "\\" not in name and ":" not in name
                  and stat.S_IFMT(m.external_attr >> 16) in (0, stat.S_IFDIR, stat.S_IFREG),
                  "Unexpected, repeated or non-regular source member")
            names.add(name.casefold())
            if not m.is_dir():
                dest = working / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                with dest.open("xb") as f:
                    f.write(z.read(m))
    return working / "cairncurrent"


def png(side, rgba):
    def section(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag+data))
    check(len(rgba) == side * side * 4, "Bad icon side")
    stride = 4 * side
    raw = b"".join(b"\0" + rgba[i:i+stride] for i in range(0, len(rgba), stride))
    return (b"\x89PNG\r\n\x1a\n" + section(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0))
            + section(b"IDAT", zlib.compress(raw, 9)) + section(b"IEND", b""))


def resources(src, version, playtest):
    # Compile ONLY the exact frozen icon raster on the native host. Neither
    # the app nor the renderer needs to run to generate its Explorer icon.
    dest = src.parent / "windows-res"
    dest.mkdir()
    original = (src / "src/icon.rs").read_text()
    raster = original[original.index("fn shade("):original.index("pub fn mac_icons(")]
    program = ("use std::f32::consts::TAU;\nuse std::io::Write;\n" + raster +
               "\nfn main(){ for n in " + json.dumps(ICON_SIZES) +
               " {std::io::stdout().write_all(&raster(n)).unwrap();} }\n")
    (dest / "crest.rs").write_text(program)
    run(["rustc", "--edition=2024", "-O", "crest.rs", "-o", "crest"], dest)
    data = run(["./crest"], dest, True)
    members = []
    table = struct.pack("<HHH", 0, 1, len(ICON_SIZES))
    offset = 6 + 16 * len(ICON_SIZES)
    for n in ICON_SIZES:
        image = png(n, data[:n*n*4])
        data = data[n*n*4:]
        table += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(image), offset)
        members.append(image)
        offset += len(image)
    check(not data, "Unexpected icon raster output")
    (dest / "cairncurrent.ico").write_bytes(table+b"".join(members))
    # Keep version resources and icon out of the frozen Rust tree.
    serial = playtest.split(".")
    numeric = list(map(int, version.split("."))) + [int(serial[0])*100 +
                                                    (int(serial[1]) if len(serial)>1 else 0)]
    check(max(numeric) <= 65535, "Revision outside VERSIONINFO range")
    numbers = ",".join(map(str, numeric))
    (dest / "cairncurrent.rc").write_text(f'''1 ICON "cairncurrent.ico"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x2L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "Rust MC {playtest}"
   VALUE "FileVersion", "{version}-playtest.{playtest}"
   VALUE "InternalName", "cairncurrent"
   VALUE "OriginalFilename", "Rust MC.exe"
   VALUE "ProductName", "Rust MC"
   VALUE "ProductVersion", "{version}-playtest.{playtest}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
''')
    run(["x86_64-w64-mingw32-windres", "-i", "cairncurrent.rc", "-O", "coff",
         "-o", "cairncurrent.o"], dest)
    return dest / "cairncurrent.o"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("sha256")
    parser.add_argument("--sdk", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cargo-home", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path, help="Reuse a trusted equivalent build cache")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--fetch", action="store_true", help="Permit Cargo to fetch locked crates")
    args = parser.parse_args()
    base = args.output.resolve()
    sdk = args.sdk.resolve()
    llvm = sdk / LLVM
    win = sdk / f"rust-std-{RUST}-{TRIPLE}" / f"rust-std-{TRIPLE}"
    cargo = args.cargo_home.resolve()
    target = args.target_dir.resolve() if args.target_dir else base / "target"
    check((llvm / "bin/x86_64-w64-mingw32-clang").is_file() and (win / "lib").is_dir(),
          "Use windows-sdk.sh to provision the pinned toolchain first")
    base.mkdir(parents=True, exist_ok=False)
    (base / "tmp").mkdir()
    # Do not let a developer's normal feature switches, wrappers or target
    # compiler flags override the pinned distribution configuration.
    for name in list(os.environ):
        if name.startswith(("CARGO_", "RUSTC_", "RUSTFLAGS", "RUSTDOCFLAGS")) or name in (
                "RUSTC", "MACOSX_DEPLOYMENT_TARGET", "CC", "CFLAGS", "LDFLAGS", "AR"):
            os.environ.pop(name)
    os.environ.update(TMPDIR=str(base / "tmp"), CARGO_HOME=str(cargo),
                      CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0",
                      CARGO_PROFILE_RELEASE_STRIP="symbols",
                      CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=str(
                          llvm / "bin/x86_64-w64-mingw32-clang"),
                      SOURCE_DATE_EPOCH="1577836800", ZERO_AR_DATE="1",
                      PATH=str(llvm/"bin")+os.pathsep+os.environ["PATH"])
    rv = run(["rustc", "-vV"], base, True).decode()
    check(("release: "+RUST+"\n") in rv and "host: aarch64-apple-darwin" in rv
          and "commit-hash: "+(win.parent / "git-commit-hash").read_text().strip() in rv,
          "Unexpected host compiler; use matching pinned Rust toolchain")
    rustroot = Path(run(["rustc", "--print", "sysroot"], base, True).decode().strip())
    src = unpack(args.archive.resolve(), args.sha256, base / "work")
    pair_script = Path(__file__).resolve().with_name("windows-pair.py")
    source_id = run([sys.executable, pair_script, "stamp", src], base, True).decode().strip()
    check(re.fullmatch(r"CAIRNCURRENT-SOURCE-SHA256:[0-9a-f]{64}", source_id), "Invalid game digest")
    os.environ["CAIRNCURRENT_SOURCE_ID"] = source_id
    revision = (src / "PLAYTEST").read_text().strip()
    check(re.fullmatch(r"[1-9]\d{0,2}(?:\.[1-9]\d?)?", revision), "Invalid playtest revision")
    version = re.search(r'(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"', (src / "Cargo.toml").read_text())[1]
    label = f"v{version}-playtest.{revision}"
    resource = resources(src, version, revision)
    flags = ["--sysroot="+str(win)]
    for old, new in [(Path.home(),"/builder"), (rustroot,"/rust"), (base,"/project"),
                     (cargo,"/deps"), (win,"/winstd"), (target,"/build"), (src,"/src/cairncurrent")]:
        flags.append(f"--remap-path-prefix={old}={new}")
    flags += ["-Clink-arg=-Wl,--no-insert-timestamp", "-Clink-arg=-static", "-Clink-arg=-mwindows"]
    os.environ["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    if args.fetch:
        run(["cargo", "fetch", "--locked", "--target", TRIPLE], src)
    metadata = run(["cargo", "metadata", "--frozen", "--format-version=1",
                    "--filter-platform", TRIPLE], src, True)
    (base / "metadata.json").write_bytes(metadata)
    # A relative object path prevents directory-dependent link metadata. This
    # argument applies only to the final executable, not to host proc macros.
    run(["cargo", "rustc", "--frozen", "--release", "--target", TRIPLE, "--bin",
         "cairncurrent", "-j", str(args.jobs), "--", "-Clink-arg=../windows-res/cairncurrent.o"], src)
    exe = target / TRIPLE / "release" / "cairncurrent.exe"
    shutil.copyfile(exe, base/"Rust MC.exe")
    with zipfile.ZipFile(args.archive) as z:
        files = {f.filename[len("cairncurrent/"):]: z.read(f) for f in z.infolist() if not f.is_dir()}
        check(files == {f.relative_to(src).as_posix(): f.read_bytes() for f in src.rglob("*")
                        if f.is_file() and not f.is_symlink()}, "Frozen source tree changed")
    check(source_id.encode() in (base/"Rust MC.exe").read_bytes(),
          "Executable does not contain its input digest")
    info = dict(version=label, source_id=source_id, source_sha256=args.sha256, source_files=len(files),
                lock_sha256=sha(src/"Cargo.lock"), target=TRIPLE, compiler=rv.strip(),
                llvm=LLVM, resources_sha256=sha(resource), exe_sha256=sha(base/"Rust MC.exe"))
    (base / "build.json").write_text(json.dumps(info, indent=2)+"\n")
    run([sys.executable, Path(__file__).resolve().with_name("windows-audit.py"), "package",
         base, "--sdk", sdk, "--rust-root", rustroot], base)


if __name__ == "__main__":
    main()
