---
name: kbb-go
description: Release Rhodium to GitHub for this Mac or Windows PC and update its system-wide installation. Use only on explicit invocation of Go or $kbb-go. Editing, inspecting or discussing this skill grants no release authority.
---

# Go

An explicit invocation authorizes reviewing, committing and pushing intended work to main, publishing the host platform and updating its local installation. Complete those steps without routine prompts, subject to the large-file approval below. Respect required OS and sandbox approvals. Stop for conflicting ownership, unsafe content or an irreconcilable release state. Preserve a precise resume point.

## Establish scope

1. Read applicable AGENTS.md instructions, including inherited ones. Work at the Git root on `main`. No branches, worktrees, pull requests, force pushes, tag rewrites, repository visibility or CI changes. Inspect branch, upstream, remote fetch **and push** URLs, staged, unstaged, untracked and unpushed work. Require the intended GitHub repository `psykadel/rhodium` and verify the authenticated identity, default branch and write access. Follow [Git and release procedure](references/release.md).
2. Detect the actual host OS and CPU. Darwin on Apple Silicon or Intel builds **macOS Universal**. Windows with x64 support builds **Windows x64**. Reject other hosts. Never wait for or publish a second platform. Read [macOS](references/macos.md) or [Windows](references/windows.md) as applicable. Never ship a diagnostic stub.
3. Keep private work under a fresh ignored `target/kbb-go/` run directory, outside the clean export. Store a small recoverable journal under the Git common directory, keyed by repository ID, host platform and tag. Serialize writers. Record intent before mutations and outcomes after, including original asset hash and size, immutable commit IDs, release and asset IDs, existing notes and installation state. Never store credentials. On resumption verify remote state first. Treat local state as a hint. If publication succeeded but installation failed, retry only the verified installation. Preserve incomplete rollback data.

## Large files in Git history

Before committing, check the final temporary-index tree against `HEAD`. Also check every commit in `git rev-list origin/main..HEAD`. For a first push to an empty repository, check the entire outgoing history, including the root tree. Repeat the history check on the exact tip immediately before each push, even when there is no new commit. Include intermediate versions later deleted or replaced. A net diff alone can miss them.

- Compare each commit’s tree to its first parent’s tree (empty tree for a root). Use `git diff-tree -r --raw -z --no-abbrev --no-renames --diff-filter=AMT OLD_TREE NEW_TREE` and `git cat-file --batch-check` on the new blob IDs, or equivalent. Measure uncompressed bytes. Skip unchanged blobs at the same path, deletions, and files outside the outgoing history. Stop if the check cannot be completed.
- For any file **over 10 MB** (strictly more than 10,000,000 bytes), list the repository and branch, each path, exact size and a short blob ID for each version. Ask once for the listed files and **wait for explicit user approval**. Invoking the skill or asking to push does not grant this approval. If approval is missing, partial or declined, pause without pushing or rewriting history.
- After a wait, recheck the destination, base and outgoing changes. Reuse approval only for the same destination, paths and blob IDs in this operation. Ask again for new or changed large files. If none need approval, continue without prompting.

This check applies only to Git history. GitHub Release uploads, including verification drafts and installers, follow the existing release checks without a size prompt.

## Deliver

- Use the release procedure to choose reuse, an addition to a matching tag, or a new global SemVer. Review actual platform changes and packaging since that platform's previous stable version. Prepare version and portability edits **before** the release commit. Preserve unrelated work, including staged hunks. Commit and push intended changes even if the app is unchanged. Verify remote main.
- Use [content review](references/content.md) before committing and before any upload, including temporary drafts. Limit validation to content safety, installer integrity, architecture, version, signatures and SHA-256. No test suites, self-tests, launches, smoke checks, or CI waits. Reopening an app that had been running is part of installation.
- For a new package build locally only from an empty export of the exact verified pushed commit, or the matching immutable tag commit for an addition. Include the icon, runtime, license and notices. Package as `Rhodium-vX.Y.Z-macOS-Universal.dmg` or `Rhodium-vX.Y.Z-Windows-x64.zip`. Never repackage an existing local build.
- Apply the [notes format](references/notes.md). Use the [publication and recovery procedure](references/release.md) to verify fresh downloads before and after publication. Never overwrite published bytes, change an existing tag, touch unrelated drafts or promote an older release over a newer stable one.
- Follow [installation and rollback](references/install.md) with the verified published download. Never substitute a local build or another destination. Keep the published release intact if installation fails.

Report the release link, version, platform, pushed commit (and package commit if different), verification outcome including SHA-256, exact path and status (installed, updated, identical, newer retained, rolled back or pending). Say whether a running app was restored. On partial completion identify exactly what remains. Do not claim signing implies notarization.
