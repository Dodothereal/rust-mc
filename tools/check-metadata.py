"""Fail closed on accidental host metadata in local release candidates.

Check unpacked ZIP members as well as file names, extra fields, and comments.
The owner still reviews the exact distribution archive before publication.
"""
import getpass
import platform
from pathlib import Path
import subprocess
import sys
import zipfile


def checked(blob, source):
    needles = {
        "host account": getpass.getuser(),
        "home": str(Path.home()),
        "working tree": str(Path.cwd().resolve()),
        "host": platform.node(),
    }
    haystack = blob.lower()
    problems = []
    for label, value in needles.items():
        if len(value) < 3:
            continue
        found = sum(haystack.count(value.lower().encode(codec))
                    for codec in ("utf-8", "utf-16le", "utf-16be"))
        if found:
            problems.append(f"{label}×{found}")
    # Separate path markers allow spotting a build done on a different Mac.
    # Inspect literal roots in executable code, not just symbol table entries.
    for marker in (b"/users/", b"/volumes/", b"/private/var/folders/"):
        if marker in haystack and not source.endswith("check-metadata.py"):
            problems.append("unmapped local root")
    if problems:
        raise SystemExit(f"Sensitive metadata in {source}: " + ", ".join(problems))


def check_archive(archive):
    with zipfile.ZipFile(archive) as z:
        checked(z.comment,"ZIP archive comment")
        for entry in z.infolist():
            parts = Path(entry.filename).parts
            if (not parts or entry.filename.startswith("/") or ".." in parts
                    or any(p in {".env", ".DS_Store", "__MACOSX", ".git", "private", "target", "saves"}
                           or p.startswith("._") for p in parts)):
                raise SystemExit("Local-only ZIP entry")
            # Extended timestamp data is not PII. UID/GID and AppleDouble are.
            i = 0
            while i < len(entry.extra):
                key = int.from_bytes(entry.extra[i:i+2], "little")
                size = int.from_bytes(entry.extra[i+2:i+4], "little")
                if key in (0x7855, 0x7875, 0x5855):
                    raise SystemExit("Host UID/GID stored in ZIP")
                i += 4 + size
            checked(entry.filename.encode()+entry.comment+entry.extra,"ZIP metadata")
            checked(z.read(entry),entry.filename)
        if z.testzip() is not None:
            raise SystemExit("ZIP integrity failure")
        print(f"Checked {len(z.infolist())} decompressed entries and archive metadata")


def check_commit():
    git = lambda *args: subprocess.check_output(["git", *args])
    files = git("ls-files", "-z").decode().split("\0")
    for f in filter(None,files):
        checked(f.encode(),"tracked path")
        checked(Path(f).read_bytes(),f)
    # Reserved development aliases are explicit, not read from the build
    # machine's global configuration. Publishing an unrelated history must
    # never pass just because one checkout looks clean.
    approved = {b"Cairncurrent Studio <workshop@cairncurrent.invalid>",
                b"Brinewake Workshop <workshop@brinewake.invalid>"}
    authors = git("log","--all","--pretty=format:%an <%ae>%n%cn <%ce>").splitlines()
    taggers = [line[4:] for line in git(
        "for-each-ref","refs/tags","--format=%(objecttype) %(taggername) %(taggeremail)"
    ).splitlines() if line.startswith(b"tag ")]
    if not authors or any(line not in approved for line in authors + taggers):
        raise SystemExit("Unexpected Git identity. Review the intended export before publishing.")
    checked(git("log","--all","--format=%B"),"commit messages")
    checked(git("for-each-ref","refs/tags","--format=%(taggername) %(taggeremail) %(contents)"),"tag messages")
    objects = git("rev-list","--all","--objects").splitlines()
    scanned = 0
    # Use one object reader rather than starting two processes per blob.
    # Handshake once per path so neither pipe can fill with unread requests.
    with subprocess.Popen(["git","cat-file","--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as stream:
        for line in objects:
            oid, _, path = line.partition(b" ")
            if not path:
                continue
            checked(path, "historical path")
            stream.stdin.write(oid+b"\n")
            stream.stdin.flush()
            resolved, kind, size = stream.stdout.readline().strip().split()
            if oid != resolved or kind not in (b"blob", b"tree", b"tag"):
                raise SystemExit("Git object lookup failure")
            raw = stream.stdout.read(int(size))
            if len(raw) != int(size) or stream.stdout.read(1) != b"\n":
                raise SystemExit("Incomplete Git object")
            if kind == b"tag":
                checked(raw, "tag object")
            elif kind == b"blob":
                checked(raw, path.decode("utf-8","replace"))
                scanned += 1
        stream.stdin.close()
        if stream.wait() != 0:
            raise SystemExit("Git object scan did not finish")
    print(f"Checked {len(files)-1} tracked files, {scanned} historical blobs, Git identities, commits and tag messages")


if __name__ == "__main__":
    if not sys.argv[1:]:
        raise SystemExit("usage: python3 tools/check-metadata.py --source | file [file ...]")
    for item in sys.argv[1:]:
        if item == "--source":
            check_commit()
        elif zipfile.is_zipfile(item):
            check_archive(Path(item))
        else:
            checked(Path(item).read_bytes(),Path(item).name)
            print(f"Checked {Path(item).name}: no host account, home, hostname or local build paths found")
