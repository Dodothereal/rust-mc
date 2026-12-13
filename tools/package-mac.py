"""Assemble a local ad-hoc signed macOS app and a metadata-minimal ZIP."""
from pathlib import Path
import hashlib
import json
import plistlib
import re
import shutil
import stat
import subprocess as sp
import sys
import tempfile
import zipfile


def run(*cmd):
    sp.run([str(x) for x in cmd],check=True)


def output(*cmd):
    return sp.check_output([str(x) for x in cmd]).decode().strip()


def notices():
    triple = next(line[6:] for line in output("rustc","-vV").splitlines() if line.startswith("host: "))
    metadata = json.loads(output("cargo","metadata","--format-version=1","--filter-platform",triple,"--locked","--offline"))
    index = {pkg["id"]:pkg for pkg in metadata["packages"]}
    graph = {node["id"]:node for node in metadata["resolve"]["nodes"]}
    root = metadata["resolve"]["root"]
    deps = set()
    def visit(package):
        for d in graph[package]["deps"]:
            if d["pkg"] not in deps and any(k["kind"] in (None,"build") for k in d["dep_kinds"]):
                deps.add(d["pkg"])
                visit(d["pkg"])
    visit(root)
    lines = ["Rust MC | Third-party software and typefaces",
             "This is an inventory of dependencies and build dependencies for this target.",
             "It is not a license grant for the Rust MC source or original game art.",
             "Some crates share upstream license files. Repeated texts are included once.",
             ""]
    seen = {}
    for package in sorted(deps):
        p = index[package]
        base = Path(p["manifest_path"]).parent
        badge = p["name"] + " " + p["version"]
        lines += ["",badge,"https://crates.io/crates/" + p["name"] + "/" + p["version"],
                  "License metadata: " + (p.get("license") or "see upstream notices")]
        files = set()
        for pattern in ["LICENSE*","LICENCE*","COPYING*","NOTICE*","UNLICENSE*","fonts/*.txt","licenses/*"]:
            files.update(base.glob(pattern))
        if p.get("license_file"):
            files.add(base / p["license_file"])
        for f in sorted(files):
            if not f.is_file() or f.is_symlink() or base not in f.resolve().parents or f.stat().st_size>500_000:
                continue
            body = f.read_bytes()
            if b"\x00" in body:
                continue
            ref = hashlib.sha256(body).digest()
            if ref in seen:
                lines += [f.name + ": see " + seen[ref]]
                continue
            seen[ref]=badge+" / "+f.name
            lines += ["",f.name,"",body.decode("utf-8","replace")]
    print("Dependency inventory:",len(deps),"packages;",len(seen),"unique notices")
    return "\n".join(lines)+"\n"


def archive(root,dest):
    with zipfile.ZipFile(dest,"x",compression=zipfile.ZIP_DEFLATED,compresslevel=7) as z:
        for f in sorted(root.rglob("*")):
            if not f.is_file():
                continue
            assert not f.is_symlink()
            entry=zipfile.ZipInfo(f.relative_to(root.parent).as_posix(),(1980,1,1,0,0,0))
            entry.create_system=3
            mode=0o755 if f.name=="cairncurrent" else 0o644
            entry.external_attr=(stat.S_IFREG|mode)<<16
            z.writestr(entry,f.read_bytes(),compress_type=zipfile.ZIP_DEFLATED)


def main():
    if len(sys.argv)!=2 or not re.fullmatch(r"[a-z0-9][a-z0-9.-]{0,48}",sys.argv[1]):
        raise SystemExit("usage: python3 tools/package-mac.py <unique-version-folder>")
    if sys.platform!="darwin":
        raise SystemExit("macOS packaging only")
    label=sys.argv[1]
    binary=Path("target/distribution/release/cairncurrent")
    if not binary.is_file():
        raise SystemExit("First run sh tools/distribution.sh")
    run(sys.executable,"tools/check-metadata.py",binary,"--source")
    version=re.search(r'^version\s*=\s*"(.+?)"',Path("Cargo.toml").read_text(),re.M)[1]
    revision=Path("PLAYTEST").read_text().strip()
    if not re.fullmatch(r"[1-9][0-9]{0,3}(?:\.[1-9][0-9]?)?",revision):
        raise SystemExit("Invalid internal version")
    dist=Path("dist") / label
    dist.mkdir(parents=True,exist_ok=False)
    app=dist/"Rust MC.app"
    base=app/"Contents"
    resources=base/"Resources"
    exe=base/"MacOS"/"cairncurrent"
    exe.parent.mkdir(parents=True)
    resources.mkdir(parents=True)
    shutil.copyfile(binary,exe)
    exe.chmod(0o755)
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        icons=Path(tmp)/"Compass.iconset"
        run(exe,"--icons",icons)
        run("iconutil","-c","icns","-o",resources/"Compass.icns",icons)
    (resources/"Notices.txt").write_text(notices())
    info={
        "CFBundleName":"Rust MC","CFBundleDisplayName":"Rust MC","CFBundleExecutable":"cairncurrent",
        "CFBundleShortVersionString":version,"CFBundleVersion":revision,
        "CFBundleIdentifier":"game.cairncurrent.playtest","CFBundleIconFile":"Compass",
        "CFBundleInfoDictionaryVersion":"6.0","CFBundlePackageType":"APPL",
        "LSMinimumSystemVersion":"12.0","NSHighResolutionCapable":True,
        "LSApplicationCategoryType":"public.app-category.adventure-games"
    }
    (base/"Info.plist").write_bytes(plistlib.dumps(info))
    run("plutil","-lint",base/"Info.plist")
    run("codesign","--force","--sign","-","--timestamp=none",app)
    run("codesign","--verify","--strict","--deep",app)
    run(sys.executable,"tools/check-metadata.py",exe)
    arch=output("uname","-m")
    zip_path=dist/f"Rust-MC-{label}-macOS-{arch}.zip"
    archive(app,zip_path)
    run(sys.executable,"tools/check-metadata.py",zip_path)
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        run("unzip","-qq",zip_path,"-d",tmp)
        run("codesign","--verify","--strict","--deep",Path(tmp)/app.name)
        run(Path(tmp)/app.name/"Contents"/"MacOS"/"cairncurrent","--window-smoke")
    print("Ad-hoc signed for local testing, not notarized:",zip_path)
    print("SHA256:",hashlib.sha256(zip_path.read_bytes()).hexdigest())


if __name__=="__main__":
    main()
