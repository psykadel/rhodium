# Rhodium release notes

Use `vX.Y.Z` as the Git tag. Use `macOS vX.Y.Z` or `Windows vX.Y.Z` for a single platform, and `macOS & Windows vX.Y.Z` for both. Use only the platforms actually shipped.

Compare with this platform’s previous stable release. Write plain, concise Markdown for musicians. Describe the actual effects of the changes. Skip empty headings, repeated items, engineering details, commit logs and promotional claims. Give any breaking changes and migration steps first. Replace all bracketed text. Use the security line that reflects the actual signature. Never advise overriding an invalid signature.

```markdown
## What's New

[One sentence summarizing this version.]

### Added
- [A new capability.]

### Changed
- [How an existing action now works.]

### Fixed
- [The problem that was resolved.]

### Installation
- **Windows** — Download and extract the ZIP, then open Rhodium.exe.
- **macOS** — Open the DMG and drag Rhodium into Applications.

### Security
- **Windows** — This build is unsigned. Windows SmartScreen may display a warning.
- **macOS** — Rhodium is signed locally and has not been notarized by Apple. Gatekeeper may block it. If you trust the source and verified the download, open System Settings → Privacy & Security, click Open Anyway, then Open to confirm.

### Checksums
- **Windows SHA-256** — `[64 lowercase hexadecimal digits]`
- **macOS SHA-256** — `[64 lowercase hexadecimal digits]`
```

When adding a platform, keep the existing body as an exact prefix. Append a separate `## Windows` or `## macOS` section for that platform only, with its changes since that platform's preceding release, installation, security and checksum. Re-read the current body immediately before patching. If the correct block already exists, skip it. Stop on conflicting checksum lines. Never overwrite simultaneous edits.

For traceability, end each new platform block with an invisible Markdown comment containing the OS, full resolved package commit, normalized input digest and original package SHA-256. Never include local paths, private identities, run markers or credentials in the published body.
