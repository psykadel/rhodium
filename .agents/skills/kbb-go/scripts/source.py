"""Inspect release inputs or materialize a clean Git tree. Only reads Git objects."""
import argparse
import hashlib
import json
import os
import re
import subprocess
from pathlib import Path, PurePosixPath


def git(*args):
    return subprocess.check_output(["git", *args])


def entries(ref):
    tree = git("rev-parse", "--verify", "--end-of-options", ref + "^{tree}").decode().strip()
    for raw in git("ls-tree", "-rz", tree).split(b"\0"):
        if not raw:
            continue
        head, name = raw.split(b"\t", 1)
        mode, kind, oid = head.decode().split()
        key = name.decode("utf-8")
        parts = key.split("/")
        if (kind != "blob" or mode not in {"100644", "100755"} or "\\" in key
                or ":" in key or any(p.casefold() in {"", ".", "..", ".git"} for p in parts)
                or any(ord(c) < 32 for c in key)):
            raise SystemExit("Review unsupported export entry " + repr(key))
        yield key, mode, oid


def shipped(key, osname):
    # Audit against build inputs before each release. Include new runtime paths.
    prefix = ".agents/skills/kbb-go/"
    if key.startswith(prefix):
        common = ("assets/", "scripts/package.")
        host = ("scripts/macos.",) if osname == "macOS" else ("scripts/windows.",)
        return key[len(prefix):].startswith(common + host)
    if key.startswith(("src/bin/", "art/", "validation/", ".github/", ".agents/")):
        return False
    if osname == "Windows" and (key.startswith(("src/mac/", "macos/"))
                                or key in {"src/mac.rs", "Info.plist", "build.sh"}):
        return False
    if osname == "macOS" and (key.startswith(("src/windows/", "windows/"))
                              or key in {"src/windows.rs", "build.ps1"}):
        return False
    return key not in {"README.md", "MODEL.md", "AGENTS.md", ".gitignore"}


def normalized(key, data):
    ver = rb'[0-9]+\.[0-9]+\.[0-9]+'
    if key == "Info.plist":
        return re.sub(rb'(<key>CFBundle(?:ShortVersionString|Version)</key>\s*<string>)[0-9.]+(</string>)',
                      rb'\1VERSION\2', data)
    if key in {"Cargo.toml", "Cargo.lock"}:
        return re.sub(rb'(?m)(^name\s*=\s*"rhodium"\s*\r?\nversion\s*=\s*")' + ver + rb'(")',
                      rb'\1VERSION\2', data, count=1)
    return data


def blob(oid):
    data = git("cat-file", "blob", oid)
    if data.startswith(b"version https://git-lfs.github.com/spec/v1"):
        raise SystemExit("Resolve and verify pinned LFS objects before packaging")
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("ref", help="full commit or reviewed tree object ID")
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--inputs", choices=["macOS", "Windows"])
    g.add_argument("--export", type=Path)
    args = p.parse_args()
    if not re.fullmatch("[a-f0-9]{40,64}", args.ref):
        p.error("supply a full object ID")
    if args.export:
        args.export.mkdir(mode=0o700, parents=False, exist_ok=False)
    files = {}
    for key, mode, oid in entries(args.ref):
        if args.export:
            dest = args.export.joinpath(*PurePosixPath(key).parts)
            dest.parent.mkdir(exist_ok=True, parents=True)
            with dest.open("xb") as output:
                output.write(blob(oid))
            if os.name != "nt":
                dest.chmod(int(mode, 8) & 0o777)
        elif shipped(key, args.inputs):
            digest = hashlib.sha256(normalized(key, blob(oid))).hexdigest()
            files[key] = [mode, digest]
    if args.inputs:
        digest = hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()
        print(json.dumps({"sha256": digest, "files": files}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
