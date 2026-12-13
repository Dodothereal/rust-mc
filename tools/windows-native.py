#!/usr/bin/env python3
"""Native acceptance test for a hash-pinned pair, not a build pipeline.

Use a trusted copy of this script, windows-pair.py and windows-audit.py,
independently verified ZIP SHA-256 values, and an isolated scratch folder.
No network, package install, API, Git or cloud service is used. Neither mode
executes a command from a manifest. Only the exact validated player binary
runs, under fixed flags, using synthetic data and a restricted environment.
"""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import runpy
import struct
import subprocess as sp
import sys
import tempfile
import zipfile


HERE = Path(__file__).resolve().parent
PAIR = runpy.run_path(str(HERE/"windows-pair.py"))
AUDIT = runpy.run_path(str(HERE/"windows-audit.py"))
FIXTURES = ("p8-workshop.json", "p9-expedition.json", "p13-workshop.json", "p15-expedition.json")
PCM_SIZE = 14_745_600
PRODUCT = "Rust MC"
SHELVES = "Cairncurrent"


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(obj):
    return json.dumps(obj, sort_keys=True, ensure_ascii=True, separators=(",", ":"),
                      allow_nan=False).encode("ascii")


def valid_hash(value):
    if not re.fullmatch(r"[a-fA-F0-9]{64}", value):
        raise argparse.ArgumentTypeError("Supply the exact trusted SHA-256")
    return value.lower()


def verified(path, expected):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size < 256 << 20,
            "Expected a regular release file")
    require(sha(path.read_bytes()) == expected, "Pinned archive hash mismatch: " + path.name)


def amd64_windows():
    require(sys.platform == "win32" and struct.calcsize("P") == 8,
            "Use 64-bit Python on a real Windows x64 host")
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.GetCurrentProcess.restype = ctypes.c_void_p
    k.IsWow64Process2.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint16),
                                   ctypes.POINTER(ctypes.c_uint16)]
    k.IsWow64Process2.restype = ctypes.c_int
    proc, host = ctypes.c_uint16(), ctypes.c_uint16()
    ok = k.IsWow64Process2(k.GetCurrentProcess(), ctypes.byref(proc), ctypes.byref(host))
    require(ok and proc.value == 0 and host.value == 0x8664,
            "Require native AMD64 Windows, not emulation or ARM64")


def series(archive, allowed):
    with zipfile.ZipFile(archive) as z:
        require(len(z.infolist()) == len(allowed) and set(z.namelist()) == set(allowed),
                "Unexpected archive member names")
        require(all(0 < item.file_size <= allowed[item.filename]
                    for item in z.infolist()), "Unexpected member size")
        require(z.testzip() is None, "Failed ZIP CRC")
        return {name:z.read(name) for name in sorted(allowed)}


def stage_mac(path, work, expected):
    base = PRODUCT + ".app/Contents/"
    allowed = {"MacOS/cairncurrent":128 << 20, "Info.plist":32768,
               "Resources/Notices.txt":32 << 20, "Resources/Compass.icns":8 << 20,
               "_CodeSignature/CodeResources":1 << 20}
    contents = series(path, {base+k:v for k,v in allowed.items()})
    for name, data in contents.items():
        dest = work/name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    exe = work/base/"MacOS/cairncurrent"
    exe.chmod(0o700)
    require(sha(exe.read_bytes()) == expected, "Unexpected Mac binary hash")
    sp.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", work/(PRODUCT+".app")],
           check=True, timeout=30)
    return exe


def stage_windows(path, work, pair):
    info = AUDIT["check"](path)
    require(info["sha256"] == pair["windows_zip_sha256"]
            and info["pe"]["machine"] == "0x8664" and info["pe"]["winmm_audio_imports"],
            "Windows release or audio transport mismatch")
    root = "Rust-MC-" + pair["version"] + "-Windows-x64/"
    contents = series(path, {root+"Rust MC.exe":128 << 20, root+"Notices.txt":32 << 20})
    # Never extract arbitrary names. The exact two names, bytes and architecture
    # were checked before the separate, initially empty working folder is used.
    dest = work/"Windows x64"
    dest.mkdir()
    for leaf in ("Rust MC.exe", "Notices.txt"):
        (dest/leaf).write_bytes(contents[root+leaf])
    exe = dest/"Rust MC.exe"
    require(sha(exe.read_bytes()) == pair["windows_exe_sha256"], "Unexpected Windows binary hash")
    return exe


def isolated(work):
    home = work/"Synthetic profile"
    home.mkdir()
    tmp = work/"Temporary files"
    tmp.mkdir()
    shelves = home/"Test shelves"
    shelves.mkdir()
    env = dict(HOME=str(home), USERPROFILE=str(home), LOCALAPPDATA=str(home),
               APPDATA=str(home), XDG_DATA_HOME=str(home), TEMP=str(tmp), TMP=str(tmp),
               TMPDIR=str(tmp), CAIRNCURRENT_PARENT=str(shelves))
    if sys.platform == "win32":
        system = Path(os.environ["SystemRoot"])
        env.update(SystemRoot=str(system), WINDIR=str(system),
                   PATH=os.pathsep.join(map(str, (system/"System32", system))))
    else:
        env.update(PATH="/usr/bin:/bin")
    return env, shelves/SHELVES


def tree(root):
    return {f.relative_to(root).as_posix():(f.stat().st_mtime_ns, sha(f.read_bytes()))
            for f in root.rglob("*") if f.is_file()}


def exercise(exe, work, pair, fixtures):
    env, shelves = isolated(work)
    status = []
    PAIR["same_id"](exe.read_bytes(), pair["source_id"])

    def call(case, *args, want=0):
        proc = sp.run([str(exe), *map(str, args)], cwd=work, env=env, stdin=sp.DEVNULL,
                      stdout=sp.PIPE, stderr=sp.PIPE, timeout=90, check=False)
        require(proc.returncode == want, f"{case} exited {proc.returncode}, expected {want}")
        status.append(dict(check=case, exit=proc.returncode))
        return proc.stdout.strip()

    help_output = call("start", "--help")
    if help_output:
        require(b"--audio-golden" in help_output and b"--import-playtest" in help_output,
                "This executable lacks the required controls")
    # GUI Windows processes can have no console handles. Embedded identity,
    # matching ZIP and executable hashes, new PCM and chart files are required
    # even when stdout is absent.
    reported = call("source-id", "--release-id")
    require(reported == pair["source_id"].encode() or (sys.platform == "win32" and not reported),
            "Wrong release marker")
    pcm = work/"Current output.f32le"
    call("pcm", "--audio-golden", pcm)
    require(pcm.stat().st_size == PCM_SIZE, "Missing or unexpected PCM output")
    verified_pcm = PAIR["pcm"](pcm.read_bytes())
    original = (pcm.stat().st_mtime_ns, verified_pcm["sha256"])
    call("pcm-no-overwrite", "--audio-golden", pcm, want=1)
    require((pcm.stat().st_mtime_ns, sha(pcm.read_bytes())) == original, "PCM was overwritten")

    inputs = work/"Test fixtures"
    inputs.mkdir()
    for name in FIXTURES:
        (inputs/name).write_bytes(fixtures[name])
    bad = inputs/"future.json"
    future = json.loads(fixtures[FIXTURES[0]])
    future["revision"] = 9999
    bad.write_bytes(canonical(future))
    inputs_before = tree(inputs)
    call("unsupported-save", "--import-playtest", bad, 1, want=1)
    call("invalid-slot", "--import-playtest", inputs/FIXTURES[0], 5, want=1)
    require(not tree(shelves), "Invalid import wrote a chart")
    results = {}
    for slot, name in enumerate(FIXTURES, start=1):
        source = inputs/name
        before = tree(shelves)
        call("import-"+name, "--import-playtest", source, slot)
        after = tree(shelves)
        new = set(after)-set(before)
        charts = [key for key in new if key.endswith(".json")]
        require(len(charts) == 1 and all(after[k] == v for k,v in before.items()),
                "Expected one new save, leaving earlier charts unchanged")
        path = charts[0]
        lock = str(Path(path).with_suffix(".lock").as_posix())
        require(new == {path, lock} and after[lock][1] == sha(b""),
                "Expected one inert, empty lock alongside the new save")
        old = json.loads(source.read_bytes())
        now = json.loads((shelves/path).read_bytes())
        require(now.get("format") == "cairncurrent/voyage", "Wrong product format")
        leaf = "workshop" if old["creative"] else "expedition"
        expected = ("" if slot == 1 else f"shelf-{slot:02d}/") + f"charts-v{now['revision']}/{leaf}.json"
        require(expected == path and now["revision"] > old["revision"], "Unexpected migration or shelf")
        for field in ("creative", "name", "seed", "edition", "volume", "realm", "at", "carry"):
            require(old[field] == now[field], "Changed save field: " + field)
        slots = now["pack"]["slots"]
        prior = old["pack"]["slots"]
        if len(prior) == 40 and len(slots) == 45:
            require(all(x == {"kind":"Air", "n":0, "wear":0} for x in slots[8::9]),
                    "Nonempty added inventory column")
            slots = [x for i,x in enumerate(slots) if i % 9 != 8]
        require(slots == prior, "Inventory changed during migration")
        call("refuse-replacement-"+name, "--import-playtest", source, slot, want=1)
        require(tree(shelves) == after and tree(inputs) == inputs_before, "Save data altered")
        results[name] = dict(canonical_sha256=sha(canonical(now)), path=path,
                             inventory_slots=len(now["pack"]["slots"]))
    require(sha(exe.read_bytes()) in (pair["windows_exe_sha256"],pair["mac_binary_sha256"]),
            "Player binary changed during test")
    return dict(checks=status, states=results, pcm_sha256=verified_pcm["sha256"],
                source_id_stdout=bool(reported), source_id=pair["source_id"]), pcm


def build_reference(a, work):
    require(sys.platform == "darwin" and platform.machine() == "arm64", "Use Apple silicon")
    verified(a.mac, a.mac_sha256)
    verified(a.source, a.source_sha256)
    verified(a.windows, a.windows_sha256)
    pair = PAIR["verify"](a.source, a.mac, a.windows, a.audit)
    data = PAIR["files"](a.source)
    fixtures = {n:data["tests/fixtures/"+n] for n in FIXTURES}
    exe = stage_mac(a.mac, work, pair["mac_binary_sha256"])
    result, pcm = exercise(exe, work, pair, fixtures)
    manifest = canonical(dict(format=1, pair=pair, apple=result))
    payload = {"reference.json":manifest, "apple.f32le":pcm.read_bytes(), **fixtures}
    with zipfile.ZipFile(a.reference, "x") as z:
        for name, blob in sorted(payload.items()):
            info = zipfile.ZipInfo(name, (1980,1,1,0,0,0))
            info.create_system = 0
            info.external_attr = 32
            z.writestr(info, blob, compress_type=zipfile.ZIP_DEFLATED, compresslevel=7)
    return dict(phase="Apple silicon reference only", apple=result,
                reference_sha256=sha(a.reference.read_bytes()),
                windows_zip_sha256=pair["windows_zip_sha256"], windows_executed=False)


def test_reference(a, work):
    native = a.mode == "windows"
    if native:
        amd64_windows()
    else:
        require(sys.platform == "darwin" and platform.machine() == "arm64", "Use Apple silicon")
    verified(a.reference, a.reference_sha256)
    verified(a.windows, a.windows_sha256)
    allowed = {"reference.json":32768, "apple.f32le":PCM_SIZE, **{n:32768 for n in FIXTURES}}
    payload = series(a.reference, allowed)
    manifest = json.loads(payload["reference.json"])
    require(manifest["format"] == 1, "Unsupported reference")
    pair, expected = manifest["pair"], manifest["apple"]
    require(re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+-playtest\.[0-9]+(?:\.[0-9]+)?", pair["version"])
            and pair["windows_zip_sha256"] == a.windows_sha256, "Unmatched release pair")
    apple = work/"Reference.f32le"
    apple.write_bytes(payload["apple.f32le"])
    require(sha(apple.read_bytes()) == expected["pcm_sha256"], "Damaged reference track")
    winexe = stage_windows(a.windows, work, pair)
    PAIR["same_id"](winexe.read_bytes(), pair["source_id"])
    if native:
        exe = winexe
    else:
        verified(a.mac, pair["mac_zip_sha256"])
        exe = stage_mac(a.mac, work, pair["mac_binary_sha256"])
    result, pcm = exercise(exe, work, pair, payload)
    require(result["states"] == expected["states"], "Migrated saves differ across builds")
    delta = PAIR["compare"](apple, pcm)
    return dict(phase="Native Windows AMD64" if native else "Apple silicon harness rehearsal only",
                windows_executed=native, os=platform.system(), os_release=platform.release(),
                source_id=pair["source_id"], windows_zip_sha256=a.windows_sha256,
                windows_exe_sha256=pair["windows_exe_sha256"], reference_sha256=a.reference_sha256,
                exact_saves=True, pcm={k:v for k,v in delta.items() if k not in ("left","right")},
                actual=result, scope="CLI launch, synthetic saves and offline audio only. "
                "No GPU, frame presentation, interactive input, output device or speaker test.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("reference", "rehearse-on-mac", "windows"))
    parser.add_argument("--windows", type=Path, required=True)
    parser.add_argument("--windows-sha256", type=valid_hash, required=True)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--reference-sha256", type=valid_hash)
    parser.add_argument("--source", type=Path)
    parser.add_argument("--source-sha256", type=valid_hash)
    parser.add_argument("--mac", type=Path)
    parser.add_argument("--mac-sha256", type=valid_hash)
    parser.add_argument("--audit", type=Path)
    parser.add_argument("--scratch", type=Path, help="Local scratch parent, external SSD for the Mac")
    parser.add_argument("--report", type=Path, help="New JSON file only")
    a = parser.parse_args()
    require(not a.report or not a.report.exists(), "Use a new report path")
    if a.mode == "reference":
        require(a.mac and a.mac_sha256 and a.source and a.source_sha256 and a.audit,
                "Supply source and Mac archives, both hashes and Windows audit")
        require(not a.reference.exists(), "Use a new reference path")
    else:
        require(a.reference_sha256 and (a.mode == "windows" or a.mac), "Pin the reference and required inputs")
    with tempfile.TemporaryDirectory(prefix="Cairncurrent acceptance ", dir=a.scratch) as fresh:
        work = Path(fresh).resolve()
        tempfile.tempdir = str(work)
        result = build_reference(a, work) if a.mode == "reference" else test_reference(a, work)
    report = json.dumps(result, sort_keys=True, indent=2) + "\n"
    if a.report:
        with a.report.open("x", encoding="utf-8") as out:
            out.write(report)
    print(report, end="")


if __name__ == "__main__":
    main()
