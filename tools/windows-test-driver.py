#!/usr/bin/env python3
"""Exercise the actual Windows driver's event handling against a fake FIFO.

Use only on a trusted checkout. The checkout and release binary are untouched.
Tests use a separate temporary tree with a test-only API shim, not Wine, Windows
or a real audio device. Source-controlled stubs never enter a distribution build.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, required=True, help="Outside the game tree")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    scratch = args.scratch.resolve()
    if scratch == root or root in scratch.parents:
        raise SystemExit("Supply an independent scratch directory")
    scratch.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, TMPDIR=str(scratch), CARGO_TARGET_DIR=str(scratch/"test-target"))
    env.pop("CAIRNCURRENT_SOURCE_ID", None)
    with tempfile.TemporaryDirectory(dir=scratch) as work:
        copy = Path(work)/"cairncurrent"
        copy.mkdir()
        for name in ("Cargo.toml", "Cargo.lock", "PLAYTEST", "build.rs"):
            if (root/name).is_file():
                shutil.copyfile(root/name, copy/name)
        for folder in ("src", "tests", "assets"):
            if (root/folder).is_dir():
                shutil.copytree(root/folder, copy/folder)
        shim = root/"tools/windows-ffi-stub.rs"
        tests = root/"tools/windows-driver-tests.rs"
        shutil.copyfile(shim, copy/"src/winmock.rs")
        w = copy/"src/audio_windows.rs"
        body = w.read_text()
        if body.count("use windows_sys::Win32::") != 1 or not body.endswith("}\n"):
            raise SystemExit("Unexpected driver module shape")
        body = body.replace("use windows_sys::Win32::", "use crate::winmock::api::")
        body = body.replace("pub use win::Output;", "#[allow(unused_imports)] pub use win::Output;")
        w.write_text(body[:-2] + tests.read_text() + "}\n")
        p = copy/"src/audio.rs"
        gate = '#[cfg(windows)]\n#[path = "audio_windows.rs"]'
        if gate not in p.read_text():
            raise SystemExit("Windows module not found")
        p.write_text(p.read_text().replace(gate,gate.replace("cfg(windows)", "cfg(any(windows, test))")))
        with (copy/"src/main.rs").open("a") as out:
            out.write("\n#[cfg(test)] mod winmock;\n")
        result = subprocess.run(["cargo", "test", "--release", "--frozen", "-j", str(args.jobs),
                                 "audio::windows_audio", "--", "--test-threads=1", "--nocapture"],
                                cwd=copy, env=env, text=True, stdout=subprocess.PIPE)
        print(result.stdout)
        if result.returncode or "test result: ok. 3 passed;" not in result.stdout:
            raise SystemExit("Windows API simulation did not run all three tests")


if __name__ == "__main__":
    main()
