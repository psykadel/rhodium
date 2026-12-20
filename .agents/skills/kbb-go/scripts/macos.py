"""Build from a clean release export, or inspect a mounted or installed Rhodium.app."""
import argparse
import hashlib
import os
import plistlib
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ARCHES = {"arm64": "aarch64-apple-darwin", "x86_64": "x86_64-apple-darwin"}
IDENTITY = "local.rhodium.stage73"


def run(*args, **opts):
    subprocess.run(args, check=True, **opts)


def read(*args):
    return subprocess.check_output(args, text=True)


def require(value, reason):
    if not value:
        raise SystemExit(reason)


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def check_info(info, version):
    require(info["CFBundleIdentifier"] == IDENTITY and info["CFBundleExecutable"] == "Rhodium"
            and info["CFBundleShortVersionString"] == info["CFBundleVersion"] == version
            and info["CFBundleIconFile"] == "Rhodium.icns", "Bundle metadata mismatch")


def inspect(app, version):
    require(app.is_dir() and not app.is_symlink(), "Expected a real bundle")
    files = {}
    for path in sorted(app.rglob("*")):
        require(not path.is_symlink(), "Unexpected link in the bundle")
        if not path.is_dir():
            require(path.is_file() and path.stat().st_size > 0, "Unexpected bundle entry")
            files[path.relative_to(app).as_posix()] = sha(path)
    allowed = {"Contents/Info.plist", "Contents/MacOS/Rhodium", "Contents/Resources/LICENSE",
               "Contents/Resources/Credits.txt", "Contents/Resources/Rhodium.icns",
               "Contents/_CodeSignature/CodeResources"}
    require(set(files) == allowed, "Review unexpected or missing bundle entries")
    bundle = app / "Contents"
    exe = bundle / "MacOS/Rhodium"
    require(os.access(exe, os.X_OK), "Missing executable bit")
    plist = (bundle / "Info.plist").read_bytes()
    check_info(plistlib.loads(plist), version)
    run("codesign", "--verify", "--deep", "--strict", "--all-architectures", app)
    require(set(read("lipo", "-archs", exe).split()) == set(ARCHES), "Expected arm64 and x86_64")
    with tempfile.TemporaryDirectory() as tmp:
        for arch in ARCHES:
            thin = Path(tmp) / arch
            run("lipo", exe, "-thin", arch, "-output", thin)
            require("__info_plist" in read("otool", "-l", thin) and plist in thin.read_bytes(),
                    "Missing or inconsistent embedded executable version")
            libs = read("otool", "-L", thin).splitlines()[1:]
            require(libs and all(s.strip().startswith(("/System/Library/", "/usr/lib/")) for s in libs),
                    "Unexpected non-system dependency")
            imports = read("nm", "-u", thin)
            require(all(name in imports for name in ["_MIDIClientCreate", "_AudioOutputUnitStart"]),
                    "Missing the real MIDI or audio host")
            if arch == "x86_64":
                require("_objc_msgSend_stret" in imports, "Missing Intel Rect dispatch")
    print("bundle SHA-256", hashlib.sha256(repr(sorted(files.items())).encode()).hexdigest())


def build(source, output, version):
    require(not (source / ".git").exists() and not (source / "target").exists()
            and not (source / "dist").exists(), "Use a fresh export")
    require(source not in output.parents and source != output, "Keep products outside the export")
    require("," not in str(source), "Choose a simple temporary path")
    check_info(plistlib.loads((source / "Info.plist").read_bytes()), version)
    for name in ("Cargo.toml", "Cargo.lock"):
        require(re.search(r'(?m)^name\s*=\s*"rhodium"\s*\nversion\s*=\s*"' + re.escape(version) + '"',
                          (source / name).read_text()), "Cargo version mismatch")
    output.mkdir(mode=0o700, exist_ok=False)
    root = output / "volume"
    app = root / "Rhodium.app"
    contents = app / "Contents"
    res = contents / "Resources"
    res.mkdir(parents=True)
    (contents / "MacOS").mkdir()
    for origin, dest in [("Info.plist", contents / "Info.plist"), ("LICENSE", res / "LICENSE"),
                         ("CREDITS.txt", res / "Credits.txt"),
                         (".agents/skills/kbb-go/assets/Rhodium.icns", res / "Rhodium.icns")]:
        shutil.copyfile(source / origin, dest)
    env = os.environ.copy()
    for key in list(env):
        if key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
                   "RUSTDOCFLAGS") or key.startswith("CARGO_TARGET_"):
            del env[key]
    target = output / "cargo"
    flags = ["--remap-path-prefix=" + str(source) + "=/src",
             "--remap-path-prefix=" + str(output) + "=/build",
             "--remap-path-prefix=" + str(Path.home()) + "=/home",
             "-C", "debuginfo=0"]
    env.update(MACOSX_DEPLOYMENT_TARGET="13.0", CARGO_TARGET_DIR=str(target),
               CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags), CARGO_INCREMENTAL="0")
    binaries = []
    for triple in ARCHES.values():
        run("cargo", "rustc", "--locked", "--offline", "--release", "--target", triple,
            "--bin", "rhodium", "--", "-C", "link-arg=-Wl,-sectcreate,__TEXT,__info_plist,Info.plist",
            cwd=source, env=env)
        binaries.append(target / triple / "release/rhodium")
    exe = contents / "MacOS/Rhodium"
    run("lipo", "-create", *binaries, "-output", exe)
    run("codesign", "--force", "--sign", "-", "--timestamp=none", app)
    inspect(app, version)
    (root / "Applications").symlink_to("/Applications", target_is_directory=True)
    dmg = output / f"Rhodium-v{version}-macOS-Universal.dmg"
    run("hdiutil", "create", "-fs", "HFS+", "-volname", "Rhodium", "-format", "UDZO",
        "-srcfolder", root, dmg)
    run("codesign", "--sign", "-", "--timestamp=none", dmg)
    run("codesign", "--verify", "--strict", dmg)
    run("hdiutil", "verify", dmg)
    print(sha(dmg), dmg.name)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("version")
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--build", type=Path, metavar="NEW_OUTPUT_DIRECTORY")
    g.add_argument("--inspect", type=Path, metavar="APP")
    args = p.parse_args()
    require(re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", args.version, re.ASCII),
            "Use a stable version X.Y.Z")
    if args.build:
        build(Path(__file__).resolve().parents[4], args.build.resolve(), args.version)
    else:
        inspect(args.inspect, args.version)
