# macOS Universal

## Before the release commit

Use the real Apple Silicon and Intel targets. Resolve the repository's ignored `.toolchain/cargo/bin`, `CARGO_HOME` and `RUSTUP_HOME` as absolute paths when using its local Rust toolchain, or use the installed toolchain. Verify the native macOS SDK, Xcode command-line tools, Cargo and both `aarch64-apple-darwin` and `x86_64-apple-darwin` target libraries. Install missing normal Rust targets with `rustup target add` for the selected toolchain when necessary. Keep the toolchain outside the export. Do not change global defaults.

The initial app gates the Mac host on arm64 and its other entry point prints a diagnostic. For a new release use [prepare.py](../scripts/prepare.py) on the private candidate before the release commit. Review its Cargo.toml, Cargo.lock and Info.plist edits, including both CFBundle version fields. It handles the original gate and the 32-byte Rect return in src/mac/ui.rs. On Intel this call uses objc_msgSend_stret with a correctly typed struct return. Point and Size keep their ordinary typed calls. Review any subsequent ABI or target changes. If the source layout changes, adapt the preparation to the actual host. Never turn a stub into a nominal Universal app with lipo. Keep `local.rhodium.stage73` and the existing settings and soundbank locations. Recheck platform choice if required portability edits preclude adding to an existing tag.

## Package

From the verified export invoke `python3 -B .agents/skills/kbb-go/scripts/macos.py X.Y.Z --build ABSOLUTE_NEW_OUTPUT_DIR`. Choose an absent sibling of the export. The script reads the icon from this skill's tracked assets, builds only the application binary twice with locked dependencies, embeds the same plist in both Mach-O slices, combines them, signs the new app locally and builds a signed compressed DMG with an Applications link. It runs no app code. The repository's ordinary `build.sh` runs a self-test and produces a single-architecture ZIP, so do not use it as the release recipe.

The current runtime uses only system frameworks, embedded geometry and lighting. Include LICENSE, CREDITS.txt and Rhodium.icns. Preserve the optional user-initiated grand library download. If the project gains dependencies, update the recipe and its inspection allowlist in the candidate before pushing. Bundle all non-system runtime components with relocatable paths and notices. Verify vendor signatures first. Sign nested code inside out, then the new outer bundle, then the disk image. Never repair an invalid third-party, installed or downloaded signature by re-signing it.

## Inspect without launching

- Require `Rhodium-vX.Y.Z-macOS-Universal.dmg`, the expected SHA-256, `hdiutil verify`, and `codesign --verify --strict` for the locally signed DMG. Do not infer notarization from a valid ad hoc signature.
- Attach to a fresh private empty directory using `hdiutil attach -readonly -nobrowse -noautoopen -mountpoint MOUNT DMG`. Confirm that the only installer items are `Rhodium.app` and a symlink named `Applications` whose target is exactly `/Applications`, plus expected filesystem metadata. Never follow that link while scanning. Always detach the exact mount in cleanup.
- From the reviewed skill run `python3 -B scripts/macos.py X.Y.Z --inspect MOUNT/Rhodium.app`. This verifies signatures, both architectures, real host imports, app identifier, executable version, system dependencies and resource inventory. Record its bundle digest. Require the same digest for signed staging, the mounted original, the published download, the installed copy and any identical-install skip. Compare the license, notices and icon against the exact release export. Use the corresponding reviewed release recipe for older packages when their legitimate layout differs.
- Complete [content review](content.md) and [installation](install.md). Never remove quarantine attributes, alter Gatekeeper or override a failed signature.
