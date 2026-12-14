#!/usr/bin/env python3
"""Compare game-code and embedded-asset identity across desktop packages."""
import argparse
import array
import hashlib
import json
import math
from pathlib import Path
import plistlib
import re
import runpy
import struct
import sys
import zipfile


def check(ok, error):
    if not ok:
        raise SystemExit(error)


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def selected(name):
    return name in {"Cargo.toml", "Cargo.lock", "PLAYTEST", "build.rs"} or name.startswith(
        ("src/", "tests/fixtures/", "assets/"))


def files(root):
    if root.is_dir():
        members = {}
        for folder in ("src", "tests/fixtures", "assets"):
            base = root / folder
            check(not base.is_symlink(), "Symlink in game inputs")
            for p in base.rglob("*"):
                check(not p.is_symlink(), "Symlink in game inputs")
                if p.is_file():
                    members[p.relative_to(root).as_posix()] = p.read_bytes()
        for name in ("Cargo.toml", "Cargo.lock", "PLAYTEST", "build.rs"):
            p = root / name
            check(not p.is_symlink(), "Symlink in game inputs")
            if p.is_file():
                members[name] = p.read_bytes()
    else:
        members = {}
        with zipfile.ZipFile(root) as z:
            for m in z.infolist():
                if m.is_dir():
                    continue
                check(m.filename.startswith("cairncurrent/"), "Unexpected source ZIP layout")
                name = m.filename.split("/", 1)[1]
                if selected(name):
                    check(name not in members, "Repeated game input")
                    members[name] = z.read(m)
    check({"Cargo.toml", "Cargo.lock", "PLAYTEST", "src/main.rs", "src/audio.rs",
           "src/audio_windows.rs", "src/audio_stream.rs"} <= members.keys(),
          "Missing common release inputs")
    return members


def marker(members):
    # Length-independent canonical encoding: JSON arrays, UTF-8 filenames,
    # lower-case SHA-256 per file. No repository path, timestamps or Git objects.
    table = [[name, digest(members[name])] for name in sorted(members)]
    encoded = json.dumps(table, ensure_ascii=False, separators=(",", ":")).encode()
    return "CAIRNCURRENT-SOURCE-SHA256:" + digest(encoded)


def pcm(data):
    block = 48 * 1024 * 4
    check(len(data) == 75 * block, "Expected 75 audio cases / 14,745,600 bytes")
    hashes = []
    peaks = []
    for case in range(75):
        part = data[case*block:(case+1)*block]
        hashes.append(digest(part))
        samples = array.array("f", part)
        if sys.byteorder != "little":
            samples.byteswap()
        check(all(math.isfinite(x) for x in samples), "Nonfinite PCM")
        peak = max(map(abs, samples))
        check(0.01 < peak <= 0.880001, "Muted or clipped audio case")
        peaks.append(peak)
    check(len(set(hashes)) == 75, "Repeated audio case")
    return dict(sha256=digest(data), samples=len(data)//4, cases=75, max_peak=max(peaks),
                min_peak=min(peaks), case_sha256=hashes)


def compare(left, right):
    a, b = left.read_bytes(), right.read_bytes()
    result = dict(left=pcm(a), right=pcm(b), bit_identical=a == b, cases=75)
    # Different CPU/libm implementations may differ by float32 rounding.
    # Gate case by case so a single bad event cannot hide in the aggregate.
    peak = rms = 0.
    if a != b:
        block = 48 * 1024 * 4
        for offset in range(0, len(a), block):
            x = array.array("f", a[offset:offset+block])
            y = array.array("f", b[offset:offset+block])
            delta = [abs(u-v) for u, v in zip(x, y)]
            peak = max(peak, max(delta))
            rms = max(rms, math.sqrt(math.fsum(z*z for z in delta)/len(delta)))
            check(peak <= 0.0001 and rms <= 0.00001,
                  f"Audio case {offset//block} differs: peak {peak:.9g}, RMS {rms:.9g}")
    result.update(worst_case_max_abs=peak, worst_case_rms=rms,
                  scope="Offline mixer only; not device playback.")
    return result


def same_id(blob, expected):
    ids = set(re.findall(rb"CAIRNCURRENT-SOURCE-SHA256:[0-9a-f]{64}", blob))
    check(ids == {expected.encode()}, "Missing, different or ambiguous game input digest")


def verify(source, mac, win, audit):
    inputs = files(source)
    expected = marker(inputs)
    rev = inputs["PLAYTEST"].decode().strip()
    version = re.search(rb'(?m)^version\s*=\s*"([0-9.]+)"', inputs["Cargo.toml"])[1].decode()
    label = f"v{version}-playtest.{rev}"
    assert_windows = runpy.run_path(str(Path(__file__).with_name("windows-audit.py")))["check"]
    metadata = assert_windows(win)
    receipt = json.loads(audit.read_bytes())
    for key in ("sha256", "files", "pe"):
        check(receipt[key] == metadata[key], "Windows audit is stale: " + key)
    build = receipt["build"]
    check(build["source_sha256"] == digest(source.read_bytes()) and build["source_id"] == expected
          and build["version"] == label and build["lock_sha256"] == digest(inputs["Cargo.lock"])
          and build["exe_sha256"] == metadata["files"]["Rust MC.exe"]["sha256"]
          and receipt["llvm_crosscheck"], "Wrong Windows build receipt")
    winmm = set(metadata["pe"]["static_imports"].get("winmm.dll", []))
    required = {"waveOutOpen", "waveOutPrepareHeader", "waveOutWrite", "waveOutReset",
                "waveOutUnprepareHeader", "waveOutClose"}
    check(required <= winmm, "Missing Windows audio transport")
    with zipfile.ZipFile(win) as z:
        folder = "Rust-MC-" + label + "-Windows-x64/"
        windows = z.read(folder + "Rust MC.exe")
        check((label[1:] + "\0").encode("utf-16le") in windows,
              "PE version resource does not match the source label")
    with zipfile.ZipFile(mac) as z:
        base = "Rust MC.app/Contents/"
        check(len(set(z.namelist())) == len(z.namelist()) and z.testzip() is None,
              "Duplicate or corrupt Mac archive members")
        plist = plistlib.loads(z.read(base + "Info.plist"))
        check(plist["CFBundleVersion"] == rev and plist["CFBundleShortVersionString"] == version
              and plist["CFBundleExecutable"] == "cairncurrent"
              and plist["CFBundleIdentifier"] == "game.cairncurrent.playtest"
              and plist["CFBundleDisplayName"] == "Rust MC", "Wrong macOS version or identity")
        apple = z.read(base + "MacOS/cairncurrent")
        check(struct.unpack_from("<II", apple) == (0xfeedfacf, 0x0100000c),
              "Expected an arm64 Mach-O")
        check(b"_AudioQueueNewOutput" in apple and b"_AudioQueueEnqueueBuffer" in apple,
              "Missing macOS audio transport")
    # Fonts from the pinned egui 0.38 default package. A dependency bump
    # requires a fresh explicit review, not blindly updating the lock file.
    fonts = {
        "Hack-Regular.ttf": "15f55cc0c85a2988d2b4b3a8cdb5d77fdfbaf319e1bb5309d725db9818fb7125",
        "egui-icons.ttf": "122806555c73df7cef55aa1d945289ae27fbc4dbbd31abbb4204ee0cda829cc8",
        "Ubuntu-Light.ttf": "80307b8da7649aa4ee4d484b232140e3ce1ec0ca093073d3c53c8f5a5ced7a70",
    }
    # Reconstruct a TTF's length directly from its sfnt table directory;
    # neither installed fonts nor a local Cargo registry are needed.
    for platform, blob in (("macOS", apple), ("Windows", windows)):
        same_id(blob, expected)
        for key, value in inputs.items():
            if key.endswith(".wgsl"):
                check(value in blob, f"Missing {key} in {platform}")
        for flag in (b"--release-id", b"--audio-golden", b"--audio-smoke", b"--import-playtest"):
            check(flag in blob, f"Missing matching probe {flag!r} in {platform}")
        present = set()
        for match in re.finditer(rb"\x00\x01\x00\x00\x00[\x05-\x40]", blob):
            start = match.start()
            n = blob[start+5]
            if start + 12 + n*16 > len(blob):
                continue
            directory = [struct.unpack_from(">4sIII", blob, start+12+j*16) for j in range(n)]
            if not {b"head", b"hhea", b"cmap", b"maxp"} <= {r[0] for r in directory}:
                continue
            end = max(offset+length for _, _, offset, length in directory)
            if 1024 < end <= 8 << 20 and start + end <= len(blob):
                for size in {end, (end+3) & ~3}:
                    present.add(digest(blob[start:start+size]))
        for filename, sha in fonts.items():
            check(sha in present, f"Expected locked {filename} in {platform}")
    return dict(version=label, source_id=expected, source_files_hashed=len(inputs),
                source_zip_sha256=digest(source.read_bytes()),
                windows_zip_sha256=digest(win.read_bytes()), mac_zip_sha256=digest(mac.read_bytes()),
                windows_exe_sha256=digest(windows), mac_binary_sha256=digest(apple),
                mac_arch="arm64", windows_arch="x86_64", fonts=fonts,
                shaders={k:digest(v) for k,v in inputs.items() if k.endswith(".wgsl")},
                audio_transports=["AudioQueue", "waveOut"], source_identity=True,
                scope="Build and embedded-asset comparison. Not an interactive test or Windows execution.")


def submitted_frames(probe, blob):
    """Only stdout from the visible probe can show complete queue presentation."""
    codec = "utf-16" if blob.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    candidates = [s for s in blob.decode(codec).splitlines() if "native window check" in s.lower()]
    check(len(candidates) == 1, f"{probe}: need exactly one native window result")
    status = re.fullmatch(
        r"Native window check: ([0-8])/8 presented; ([0-8]) offscreen fallback\. "
        r"No user save or pointer capture\.", candidates[0])
    check(status, f"{probe}: malformed window result")
    presented, fallback = map(int, status.groups())
    check(presented + fallback == 8, f"{probe}: inconsistent frame total")
    visible = probe == "--present-smoke"
    check(visible or probe == "--window-smoke", "Unexpected window probe")
    check(not visible or presented == 8,
          f"{probe}: only {presented}/8 presented, {fallback} offscreen fallback")
    return dict(requested_visible=visible, presented=presented, offscreen=fallback,
                coverage="presentation queue" if visible else "hidden render only")


def presentation(pair_path, folder):
    """Reconcile smoke receipts; not an attestation of host or monitor output."""
    def unique(pairs):
        data = dict(pairs)
        check(len(data) == len(pairs), "Duplicate evidence field")
        return data

    def read(name):
        path = folder / name
        check(path.is_file() and not path.is_symlink() and path.stat().st_size <= 4*1024*1024,
              f"Missing or unsuitable {name}")
        return path.read_bytes()

    pair = json.loads(pair_path.read_bytes(), object_pairs_hook=unique)
    report = json.loads(read("windows-smoke.json"), object_pairs_hook=unique)
    check(pair.get("windows_arch") == "x86_64" and pair.get("source_identity") is True
          and report.get("arch") == "AMD64", "Need an AMD64 smoke and a verified package pair")
    for name in ("zip_sha256", "exe_sha256"):
        expected = pair.get("windows_" + name)
        check(re.fullmatch("[a-f0-9]{64}", expected or "")
              and report.get(name, "").lower() == expected, f"Wrong Windows {name}")
    rows = report.get("checks")
    labels = ["--help", "--window-smoke", "--present-smoke"]
    check(isinstance(rows, list) and [r.get("test") for r in rows] in
          (labels, labels + ["--audio-smoke"]), "Incomplete, duplicate or unexpected probes")
    surfaces = {}
    for row in rows:
        probe = row["test"]
        check(type(row.get("exit")) is int and row["exit"] == 0, f"{probe}: process did not succeed")
        for field, suffix in (("stderr", ".err"), ("stdout", ".out")):
            blob = read(probe + suffix)
            check(row.get(field + "_sha256", "").lower() == digest(blob),
                  f"{probe}: {field} log digest mismatch")
            if field == "stdout" and probe in labels[1:]:
                actual = submitted_frames(probe, blob)
                check(json.dumps(row.get("surface"), sort_keys=True) ==
                      json.dumps(actual, sort_keys=True), f"{probe}: receipt disagrees with log")
                surfaces[probe] = actual
    return dict(windows_zip_sha256=pair["windows_zip_sha256"], surfaces=surfaces,
                scope="Logs agree on queue submission. Not host attestation, displayed frames or FPS.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    s = sub.add_parser("stamp", help="Digest a checkout or frozen source ZIP without Git")
    s.add_argument("source", type=Path)
    p = sub.add_parser("pcm", help="Compare two independently generated --audio-golden files")
    p.add_argument("first", type=Path)
    p.add_argument("second", type=Path)
    v = sub.add_parser("verify", help="Check a frozen source, both ZIPs and Windows audit")
    for arg in ("source", "mac", "win", "audit"):
        v.add_argument(arg, type=Path)
    w = sub.add_parser("presentation", help="Reconcile real Windows smoke receipts with a trusted package pair")
    w.add_argument("pair", type=Path)
    w.add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.action == "stamp":
        print(marker(files(args.source)))
        return
    if args.action == "pcm":
        result = compare(args.first, args.second)
    elif args.action == "presentation":
        result = presentation(args.pair, args.directory)
    else:
        result = verify(args.source, args.mac, args.win, args.audit)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
