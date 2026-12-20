"""Apply reviewed pre-commit release edits in a private copy. No Git writes."""
import argparse
import plistlib
import re
from pathlib import Path

VERSION = r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"
OLD = 'all(target_os = "macos", target_arch = "aarch64")'
NEW = 'all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64"))'


def replace_one(content, pattern, value):
    result, count = re.subn(pattern, lambda m: m[1] + value + m[2], content)
    if count != 1:
        raise SystemExit("Unrecognized version layout. Review the release inputs.")
    return result


def prepare(root, version, platform):
    if not re.fullmatch(VERSION, version) or (root / ".git").exists():
        raise SystemExit("Use X.Y.Z and an isolated candidate source directory")
    edits = {}
    for key in ["Cargo.toml", "Cargo.lock"]:
        path = root / key
        edits[path] = replace_one(path.read_text(),
            r'(?m)(^name\s*=\s*"rhodium"\s*\nversion\s*=\s*")' + VERSION + r'(")', version)
    path = root / "Info.plist"
    if path.is_file() or platform == "macOS":
        content = path.read_text()
        for field in ["CFBundleShortVersionString", "CFBundleVersion"]:
            content = replace_one(content, rf"(<key>{field}</key>\s*<string>)[0-9.]+(</string>)", version)
        plistlib.loads(content.encode())
        edits[path] = content
    if platform == "macOS":
        main = root / "src/main.rs"
        ui = root / "src/mac/ui.rs"
        entry, bridge = main.read_text(), ui.read_text()
        if OLD in entry:
            if entry.count(OLD) != 3 or "objc_msgSend_stret" in bridge:
                raise SystemExit("Review changed macOS entry point and ABI before release")
            edits[main] = entry.replace(OLD, NEW).replace("Apple Silicon macOS", "macOS")
            decl = "    fn objc_msgSend();"
            start = "macro_rules! msg {($ret:ty,"
            if bridge.count(decl) != 1 or bridge.count(start) != 1:
                raise SystemExit("Review the AppKit bridge before adding Intel support")
            bridge = bridge.replace(decl, decl + '\n    #[cfg(target_arch = "x86_64")]\n    fn objc_msgSend_stret();')
            bridge = bridge.replace(start, '''macro_rules! msg {
    (Rect,$obj:expr,$s:literal $(,$t:ty=>$arg:expr)*)=>{{
        #[cfg(target_arch="x86_64")]
        let dispatch=objc_msgSend_stret as *const ();
        #[cfg(target_arch="aarch64")]
        let dispatch=objc_msgSend as *const ();
        let call=transmute::<*const (),unsafe extern "C" fn(Id,Id $(,$t)*)->Rect>(dispatch);
        call($obj,sel!($s) $(,$arg)*)
    }};
    ($ret:ty,''')
            edits[ui] = bridge
        elif NEW not in entry or "objc_msgSend_stret" not in bridge:
            raise SystemExit("Review macOS target selection and struct-return dispatch")
    for path, data in edits.items():
        if path.read_text() != data:
            path.write_bytes(data.encode())
            print(path.relative_to(root))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("platform", choices=["Windows", "macOS"])
    parser.add_argument("version")
    args = parser.parse_args()
    prepare(args.candidate, args.version, args.platform)
