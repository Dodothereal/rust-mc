#!/usr/bin/env python3
"""Independent, fail-closed Windows x64 release ZIP and PE inspection.

Run 'check RELEASE.zip' with stock Python after transfer. 'package BUILD'
also cross-checks the independent reader against the pinned LLVM toolchain.
Static checks do not prove a successful Windows launch, rendering or audio.
"""
import argparse
import getpass
import hashlib
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import platform
import re
import shutil
import stat
import struct
import subprocess as sp
import sys
import tempfile
import zipfile

LLVM = "llvm-mingw-20261202-ucrt-macos-universal"
TRIPLE = "x86_64-pc-windows-gnullvm"
EXE, NOTICE = "Rust MC.exe", "Notices.txt"
# No runtime DLLs are shipped. Explicitly reviewed OS/driver imports only.
DLLS = set("""kernel32 user32 gdi32 ntdll shell32 ole32 oleaut32 uxtheme dwmapi
dxgi opengl32 bcryptprimitives imm32 winmm setupapi""".split())
SYSTEM_API = re.compile(r"api-ms-win-(?:core|crt|security|eventing|shcore|service)-[a-z0-9-]+-l[0-9]+-[0-9]+-[0-9]+\.dll")


def ok(condition, message):
    if not condition:
        raise SystemExit(message)


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def privacy(blob):
    raw = blob.lower()
    needles = [getpass.getuser(), str(Path.home()), platform.node(),
               *("/"+part+"/" for part in ("Users", "Volumes", "private/var/folders",
                                          ".cargo", ".rustup")), "C:\\Users\\", "\\.cargo\\",
               "\\.rustup\\"]
    for name in needles:
        if len(name) < 3:
            continue
        for codec in ("utf-8", "utf-16le", "utf-16be"):
            ok(name.lower().encode(codec) not in raw, "Host name or private build path in payload")


def pe(data):
    def read(fmt, offset):
        size = struct.calcsize("<"+fmt)
        ok(0 <= offset <= len(data) - size, "Truncated PE")
        return struct.unpack_from("<"+fmt, data, offset)
    def u32(offset):
        return read("I", offset)[0]
    def u16(offset):
        return read("H", offset)[0]
    offset = u32(60)
    ok(data[:2] == b"MZ" and data[offset:offset+4] == b"PE\0\0", "Missing PE header")
    machine, count, timestamp, symtab, numsym, length, flags = read("HHIIIHH", offset+4)
    h = offset + 24
    ok(machine == 0x8664 and u16(h) == 0x20B, "Expected AMD64 PE32+ (not ARM, x86 or ARM64EC)")
    ok(flags & 2 and not flags & 0x2000 and 1 <= count <= 96, "Not an executable image")
    ok(not timestamp and not symtab and not numsym, "Unexpected timestamp or symbol table")
    ok(length >= 240 and u32(h+108) >= 16, "Missing PE directories")
    ok(u16(h+68) == 2, "Expected Windows GUI subsystem")
    protection = u16(h+70)
    ok(protection & 0x160 == 0x160, "Expected DEP plus high-entropy ASLR")
    sections = []
    for i in range(count):
        name, vs, start, size, pos, attrs = read("8sIIII12xI", h+length+i*40)
        name = name.rstrip(b"\0").decode("ascii")
        ok(pos + size <= len(data) and attrs & 0xa0000000 != 0xa0000000,
           "Truncated or write+execute section")
        sections.append((name, start, size, pos, attrs))
    ok({".text", ".rsrc", ".pdata", ".reloc"}.issubset({s[0] for s in sections}),
       "Missing code, resources, unwind data or relocations")
    ok(any(n == ".text" and start <= u32(h+16) < start+size and attrs & 0x20000000
           for n, start, size, _, attrs in sections), "Invalid entry point")

    def raw(rva, size=1):
        for _, start, length, at, _ in sections:
            if start <= rva and rva+size <= start+length:
                return at + rva-start
        raise SystemExit("Unmapped PE RVA")
    def cstring(rva):
        start = raw(rva)
        end = data.find(b"\0", start, start + 4096)
        ok(end > start, "Invalid import name")
        return data[start:end].decode("ascii")
    def directory(i):
        return read("II", h+112+i*8)

    for i in (4, 6, 13, 14):
        ok(directory(i) == (0,0), "Unexpected signature, debug, delayed import or managed-code directory")
    imports = {}
    rva, size = directory(1)
    ok(rva and 20 <= size <= 100000, "Invalid PE imports")
    start = raw(rva, size)
    for off in range(start, start+size-19, 20):
        ilt, _, _, name, iat = read("IIIII", off)
        if not (ilt or name or iat):
            break
        dll = cstring(name).lower()
        ok((dll.endswith(".dll") and dll[:-4] in DLLS) or SYSTEM_API.fullmatch(dll),
           "Unreviewed DLL dependency: "+dll)
        symbols = []
        for i in range(4096):
            thunk = read("Q", raw((ilt or iat)+i*8, 8))[0]
            if not thunk:
                break
            symbols.append("#"+str(thunk & 0xffff) if thunk >> 63 else cstring(thunk+2))
        else:
            raise SystemExit("Unterminated import table")
        ok(symbols, "Empty import list")
        imports.setdefault(dll, []).extend(symbols)
    else:
        raise SystemExit("Unterminated import descriptors")
    ok({"kernel32.dll", "user32.dll"}.issubset(imports), "Missing desktop imports")
    rrva, rsize = directory(2)
    root = raw(rrva, rsize)
    def children(relative):
        offset = root + relative
        n = u16(offset+12) + u16(offset+14)
        ok(0 <= relative and relative+16+8*n <= rsize and n < 128, "Invalid PE resources")
        return dict(read("II", offset+16+i*8) for i in range(n))
    types = children(0)
    ok(set(types) == {3,14,16}, "Expected icon, icon group and version only")
    for kind in types:
        ok(types[kind] >> 31, "Bad resource directory")
        ids = children(types[kind] & 0x7fffffff)
        ok(len(ids) == (10 if kind == 3 else 1), "Incorrect icon or metadata count")
        for pointer in ids.values():
            ok(pointer >> 31, "Missing resource language")
            langs = children(pointer & 0x7fffffff)
            for ptr in langs.values():
                ok(ptr+16 <= rsize, "Invalid resource data")
                r, length = read("II", root+ptr)
                start = raw(r, length)
                body = data[start:start+length]
                if kind == 3:
                    ok(body.startswith(b"\x89PNG\r\n\x1a\n"), "Bad icon image")
                if kind == 16:
                    ok("Rust MC".encode("utf-16le") in body, "Missing VERSIONINFO")
    return dict(machine="0x8664", format="PE32+", subsystem="Windows GUI", timestamp=timestamp,
                entry=f"0x{u32(h+16):x}", sections=[s[0] for s in sections],
                nx=True, aslr=True, high_entropy_va=True, signed=False, delay_imports=[],
                icon_sizes=10, static_imports={d:sorted(s) for d,s in sorted(imports.items())},
                winmm_audio_imports="waveOutWrite" in imports.get("winmm.dll", []))


class RustCredits(HTMLParser):
    def __init__(self):
        super().__init__()
        self.parts = []
    def handle_data(self, data):
        self.parts.append(data)
    def handle_starttag(self, tag, attrs):
        if tag in ("p","li","pre","tr","br","h1","h2","h3","h4","summary"):
            self.parts.append("\n")
        if tag == "td":
            self.parts.append("  ")


def notices(base, sdk, rustroot, label):
    meta = json.loads((base/"metadata.json").read_text())
    packages = {p["id"]:p for p in meta["packages"]}
    graph = {node["id"]:node for node in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    deps = set()
    def visit(package):
        for path in graph[package]["deps"]:
            if path["pkg"] not in deps and any(d["kind"] in (None, "build") for d in path["dep_kinds"]):
                deps.add(path["pkg"])
                visit(path["pkg"])
    visit(root)
    lines = ["Rust MC | "+label+" | Windows x64",
             "Third-party libraries, fonts and toolchain notices.",
             "Inventory includes build dependencies and optional upstream notice files.",
             "These notices do not license the original Rust MC game or artwork.",
             "Identical upstream texts are included once. When a crate offers Apache 2.0",
             "as an alternative without including a license file, see Apache-2.0 below.",
             "Windows and the user's graphics driver supply the operating-system DLLs.",
             ""]
    seen = {}
    def include(title, body):
        identifier = digest(body)
        if identifier in seen:
            lines.append(title + ": see " + seen[identifier])
        else:
            seen[identifier] = title
            lines.extend(["",title,"",body.decode("utf-8","replace")])
    for key in sorted(deps):
        p = packages[key]
        home = Path(p["manifest_path"]).resolve().parent
        badge = p["name"]+" "+p["version"]
        lines += ["", badge,"https://crates.io/crates/"+p["name"]+"/"+p["version"],
                  "License metadata: "+(p["license"] or "see upstream notices")]
        files = set()
        for pattern in ("LICENSE*","LICENCE*","COPYING*","NOTICE*","UNLICENSE*","fonts/*.txt","licenses/*"):
            files.update(home.glob(pattern))
        if p.get("license_file"):
            files.add(home/p["license_file"])
        count = 0
        for path in sorted(files):
            if not path.is_file() or path.is_symlink() or home not in path.resolve().parents:
                continue
            body = path.read_bytes()
            if b"\0" in body:
                continue
            include(badge+" / "+str(path.relative_to(home)), body)
            count += 1
        if not count:
            ok(p.get("license") in ("MIT OR Apache-2.0", "Apache-2.0", "Apache-2.0 OR MIT"),
               "Missing dependency license text: "+badge)
            lines.append("See shared Apache-2.0 text below.")
    llvm = sdk/LLVM
    rs = sdk/("rust-std-1.100.1-"+TRIPLE)
    include("Apache-2.0", (rustroot/"share/doc/rust/licenses/Apache-2.0.txt").read_bytes())
    for name in ("COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT"):
        include("Rust / "+name, (rs/name).read_bytes())
    include("LLVM-MinGW / LLVM", (llvm/"LICENSE.TXT").read_bytes())
    copies = sorted((llvm/"x86_64-w64-mingw32/share/mingw32").glob("COPYING*"))
    ok(len(copies) >= 3, "Missing MinGW runtime notices")
    for path in copies:
        include("MinGW / "+path.name, path.read_bytes())
    parser = RustCredits()
    parser.feed((rustroot/"share/doc/rust/COPYRIGHT-library.html").read_text())
    parser.close()
    lines += ["", "Rust standard library additional credits", "".join(parser.parts)]
    return ("\n".join(lines)+"\n").encode(), len(deps), len(seen)


def check(path):
    """Single exact root, no directory entries or sidecars, bytewise post-extract audit."""
    with zipfile.ZipFile(path) as z:
        ok(len(z.infolist()) == 2 and not z.comment, "Not a two-file distribution")
        entries = z.infolist()
        root = entries[0].filename.partition("/")[0]
        ok(re.fullmatch(r"Rust-MC-v\d+\.\d+\.\d+-playtest\.\d+(?:\.\d+)?-Windows-x64",
                        root), "Invalid release label or architecture")
        ok(z.namelist() == [root+"/"+EXE, root+"/"+NOTICE], "Unexpected or duplicated members")
        for entry in entries:
            ok(entry.date_time == (1980,1,1,0,0,0) and entry.flag_bits == 0
               and not entry.extra and not entry.comment and 0 < entry.file_size <= 256 << 20
               and entry.create_system == 0 and entry.external_attr == 32
               and entry.compress_type == zipfile.ZIP_DEFLATED,
               "Unexpected ZIP attributes, extra fields or dimensions")
        ok(z.testzip() is None, "Bad ZIP CRC")
        with tempfile.TemporaryDirectory() as temp:
            tree = Path(temp)
            # Names were strictly allowlisted above.
            z.extractall(tree)
            files = sorted(tree.rglob("*"))
            ok(files == sorted([tree/root, tree/root/EXE, tree/root/NOTICE]) and
               all(not f.is_symlink() for f in files), "Unclean extraction")
            records = {}
            for f in files[1:]:
                body = f.read_bytes()
                ok(body == z.read(root+"/"+f.name), "Extraction mismatch")
                privacy(body)
                records[f.name] = {"sha256":digest(body),"bytes":len(body)}
            detail = pe((tree/root/EXE).read_bytes())
            text = (tree/root/NOTICE).read_text(encoding="utf-8")
            for marker in ["Ubuntu", "Hack-Regular.txt", "UFL.txt", "egui-icons.txt",
                           "Rust standard library additional credits", "MinGW", TRIPLE.split("-")[-1],
                           "Apache-2.0", "egui-wgpu", "wgpu-hal", "winit"]:
                ok(marker in text, "Missing third-party notices: "+marker)
            if sys.platform == "darwin" and Path("/usr/bin/unzip").is_file():
                dest = tree/"native unpack"
                sp.run(["/usr/bin/unzip","-qq",str(path.resolve()),"-d",str(dest)], check=True)
                ok(sorted(dest.rglob("*")) == sorted([dest/root, dest/root/EXE, dest/root/NOTICE])
                   and all((dest/root/f.name).read_bytes() == f.read_bytes() for f in files[1:]),
                   "Independent system extraction mismatch")
    return dict(zip=path.name, bytes=path.stat().st_size, sha256=digest(path.read_bytes()),
                clean_extraction=True, files=records, pe=detail,
                verified_on_windows=False, scope="Static inspection and clean extraction only")


def package(base, sdk, rustroot):
    info = json.loads((base/"build.json").read_text())
    exe = (base/EXE).read_bytes()
    ok(info["target"] == TRIPLE and digest(exe)==info["exe_sha256"],"Executable digest mismatch")
    detail = pe(exe)
    privacy(exe)
    llvm = sdk/LLVM/"bin"
    out = sp.check_output([llvm/"llvm-readobj","--file-headers","--coff-imports",EXE], cwd=base).decode()
    (base / "imports.txt").write_text(out)
    ok("IMAGE_FILE_MACHINE_AMD64 (0x8664)" in out and "IMAGE_SUBSYSTEM_WINDOWS_GUI" in out,
       "Unexpected machine or subsystem from LLVM")
    dlls = {}
    for chunk in out.split("Import {")[1:]:
        name = re.search(r"(?m)^\s*Name: (\S+)", chunk)[1].lower()
        dlls.setdefault(name, []).extend(re.findall(r"(?m)^\s*Symbol: (\S+) \(\d+\)", chunk))
    ok({k:sorted(v) for k,v in dlls.items()} == detail["static_imports"],
       "Independent import lists disagree")
    notice, packages, notices_count = notices(base, sdk, rustroot, info["version"])
    privacy(notice)
    root = "Rust-MC-"+info["version"]+"-Windows-x64"
    dest = base/"dist"
    dest.mkdir(exist_ok=True)
    file = dest/(root+".zip")
    with tempfile.TemporaryDirectory(dir=base/"tmp") as temp:
        path = Path(temp)/file.name
        with zipfile.ZipFile(path,"x") as z:
            for leaf, body in [(EXE,exe),(NOTICE,notice)]:
                entry = zipfile.ZipInfo(root+"/"+leaf, (1980,1,1,0,0,0))
                entry.create_system = 0
                entry.external_attr = 32
                z.writestr(entry, body, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
        result = check(path)
        # Reuse the game's own host-identity audit, separately from this reader.
        sp.run([sys.executable,"tools/check-metadata.py",str(path)],check=True,cwd=base/"work/cairncurrent")
        result.update(build=info, dependency_packages=packages, unique_notices=notices_count,
                      llvm_crosscheck=True)
        if file.exists():
            ok(file.read_bytes()==path.read_bytes(), "Refusing to overwrite a different release")
        else:
            shutil.copyfile(path, file)
        ok(digest(file.read_bytes())==result["sha256"], "Staged ZIP mismatch")
    (base/"audit.json").write_text(json.dumps(result, indent=2, sort_keys=True)+"\n")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("package","check"))
    parser.add_argument("path",type=Path)
    parser.add_argument("--sdk",type=Path)
    parser.add_argument("--rust-root",type=Path)
    args = parser.parse_args()
    if args.action == "check":
        result = check(args.path.resolve())
    else:
        ok(args.sdk and args.rust_root, "Provide --sdk and --rust-root")
        result = package(args.path.resolve(),args.sdk.resolve(),args.rust_root.resolve())
    print(result["zip"], result["bytes"], "bytes")
    print("ZIP SHA-256:",result["sha256"])
    print("EXE SHA-256:",result["files"][EXE]["sha256"])
    print("PE32+ AMD64, Windows GUI; clean ZIP; static imports:",
          ", ".join(sorted(result["pe"]["static_imports"])))
    print("Does not establish a native Windows launch.")


if __name__ == "__main__":
    main()
