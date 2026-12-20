"""Same-volume installer transaction. Stage only after remote and package verification."""
import argparse
import hashlib
import json
import os
import plistlib
import re
import stat
import subprocess
import sys
from pathlib import Path


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def present(path):
    return os.path.lexists(path)


def plain(path):
    entry = path.lstat()
    require(not stat.S_ISLNK(entry.st_mode) and
            not (getattr(entry, "st_file_attributes", 0) & 0x400), "Link or reparse point")
    return entry


def digest(root):
    require(stat.S_ISDIR(plain(root).st_mode), "Expected an installation directory")
    result = hashlib.sha256()

    def walk(parent):
        for path in sorted(parent.iterdir(), key=lambda p: p.name):
            attrs = plain(path)
            file = stat.S_ISREG(attrs.st_mode)
            require(file or stat.S_ISDIR(attrs.st_mode), "Unexpected filesystem object")
            require(not file or attrs.st_nlink == 1, "Unexpected hard link")
            mode = stat.S_IMODE(attrs.st_mode) if sys.platform == "darwin" else 0
            record = [path.relative_to(root).as_posix(), mode, file]
            if file:
                sha = hashlib.sha256()
                with path.open("rb") as stream:
                    for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                        sha.update(chunk)
                record.append(sha.hexdigest())
            result.update(json.dumps(record, ensure_ascii=True).encode() + b"\n")
            if not file:
                walk(path)
    walk(root)
    return result.hexdigest()


def version(value):
    require(re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", value),
            "Expected stable X.Y.Z")
    return tuple(map(int, value.split(".")))


def installed_version(root):
    if sys.platform == "darwin":
        info = plistlib.loads((root / "Contents/Info.plist").read_bytes())
        require(info["CFBundleIdentifier"] == "local.rhodium.stage73" and
                info["CFBundleExecutable"] == "Rhodium", "Unrelated application")
        subprocess.run(["/usr/bin/codesign", "--verify", "--strict", "--deep",
                        "--all-architectures", root], check=True)
        return version(info["CFBundleShortVersionString"])
    env = dict(os.environ, RHODIUM_FILE=str(root / "Rhodium.exe"))
    cmd = r"""
$ErrorActionPreference = 'Stop'
$f = Get-Item -LiteralPath $env:RHODIUM_FILE
if ($f.VersionInfo.ProductName -ne 'Rhodium') { throw 'Unrelated executable' }
$s = Get-AuthenticodeSignature -LiteralPath $f.FullName
if ($s.Status -notin @('NotSigned','Valid')) { throw 'Invalid signature' }
if ($s.Status -eq 'NotSigned' -and $s.SignerCertificate) { throw 'Broken signature' }
$f.VersionInfo.ProductVersion
"""
    exe = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    value = subprocess.check_output([exe, "-NoProfile", "-NonInteractive", "-Command", cmd],
                                    env=env, text=True).strip()
    if value.count(".") == 3 and value.endswith(".0"):
        value = value[:-2]
    return version(value)


def swap(args):
    require(sys.platform in ("darwin", "win32"), "Unsupported platform")
    mac = sys.platform == "darwin"
    base = Path("/Applications" if mac else "C:/Program Files")
    name = "Rhodium.app" if mac else "Rhodium"
    require(re.fullmatch("[a-f0-9]{32}", args.run), "Use the recorded run identifier")
    require(re.fullmatch("[a-f0-9]{64}", args.digest), "Expected verified payload digest")
    current = base / name
    work = base / (".Rhodium-update-" + args.run)
    staging, backup = work / "next" / name, work / "previous" / name
    for folder in (base, work, work / "next", work / "previous"):
        require(stat.S_ISDIR(plain(folder).st_mode), "Expected a real directory")
        require(folder.stat().st_dev == base.stat().st_dev, "Mount boundary")
    require(not present(backup), "Unresolved prior swap. Reconcile the journal first.")
    target = version(args.version)
    require(digest(staging) == args.digest and installed_version(staging) == target,
            "Staging verification failed")
    prior = None
    if present(current):
        prior = digest(current)
        previous = installed_version(current)
        if previous > target:
            print("Newer retained")
            return
        if previous == target and prior == args.digest:
            print("Identical")
            return
    require((prior or "absent") == args.previous, "Destination changed. Review again.")
    # The two pathnames are durable recovery points even on power loss.
    try:
        if prior is not None:
            current.rename(backup)
        require(not present(current), "Destination unexpectedly occupied")
        staging.rename(current)
        require(digest(current) == args.digest and installed_version(current) == target,
                "Installed copy failed verification")
    except BaseException:
        if present(current) and not present(staging):
            current.rename(staging)
        if present(backup) and not present(current):
            backup.rename(current)
        if prior is not None:
            require(digest(current) == prior, "Restore needs attention. Keep the backup.")
        else:
            require(not present(current), "Unexpected destination. Keep recovery files.")
        print("Installation rolled back", file=sys.stderr)
        raise
    print("Updated" if prior else "Installed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    identity = commands.add_parser("digest")
    identity.add_argument("payload", type=Path)
    update = commands.add_parser("swap")
    for field in ("run", "version", "digest", "previous"):
        update.add_argument(field)
    args = parser.parse_args()
    if args.action == "digest":
        print(digest(args.payload))
    else:
        swap(args)
