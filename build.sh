#!/bin/sh
set -eu
cd "$(dirname "$0")"
if test -x .toolchain/cargo/bin/cargo; then
    export CARGO_HOME="$PWD/.toolchain/cargo" RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
export MACOSX_DEPLOYMENT_TARGET=13.0
if test "$#" -gt 0; then exec cargo "$@"; fi
test "$(uname -sm)" = 'Darwin arm64' || { echo 'Rhodium.app requires Apple Silicon macOS' >&2; exit 1; }
cargo build --offline --locked --release --bins
app=dist/Rhodium.app
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" target/Rhodium.iconset
cp Info.plist "$contents/Info.plist"
cp CREDITS.txt "$contents/Resources/Credits.txt"
cp LICENSE "$contents/Resources/LICENSE"
plutil -lint "$contents/Info.plist"
cp target/release/rhodium "$contents/MacOS/Rhodium"
if ! test -f "$contents/Resources/Rhodium.icns" || test src/mac/ui/paint.rs -nt "$contents/Resources/Rhodium.icns"; then
target/release/rhodium --icon
for px in 16 32 128 256 512; do
    sips -z "$px" "$px" target/icon.png --out "target/Rhodium.iconset/icon_${px}x${px}.png" >/dev/null
    n=$((px*2))
    sips -z "$n" "$n" target/icon.png --out "target/Rhodium.iconset/icon_${px}x${px}@2x.png" >/dev/null
done
iconutil -c icns target/Rhodium.iconset -o "$contents/Resources/Rhodium.icns"
fi
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"
"$contents/MacOS/Rhodium" --self-test
ditto -c -k --keepParent "$app" dist/Rhodium-macOS-arm64.zip
echo "Built $app"
