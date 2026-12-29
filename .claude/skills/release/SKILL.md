---
name: release
description: Raise the version of Eomara AI everywhere, and after the merge push the tag that publishes the installers.
argument-hint: "[version, such as 1.2.1]"
disable-model-invocation: true
---

# Release $ARGUMENTS

Read “A new release” in `docs/STATUS.md` first. If it differs from this file, it wins.

## 1. Raise the version, in a pull request

The same number goes into:

- `Cargo.toml`
- `crates/eomara-daemon/Cargo.toml`, in the line of `eomara-core`
- `apps/desktop/package.json`
- `apps/desktop/src-tauri/Cargo.toml`
- `apps/desktop/src-tauri/tauri.conf.json`
- `apps/vscode/package.json`

Then renew the lock files: `cargo check --workspace`, `cargo check` in `apps/desktop/src-tauri`, and `npm install --package-lock-only --ignore-scripts` in `apps/desktop` and `apps/vscode`. The diff of the lock files must show our own version only. Search for the old number, run the skill `check` with `all`, and stop for the review and the merge of the person.

## 2. Build macOS locally, push the tag, and optionally trigger Windows

1. `git fetch origin`. Check that `origin/main` has the new version and your local checkout is clean at `origin/main`.
2. Show the commit and the number, and ask. Publishing a release makes it visible to everyone: installed desktop apps find it within six hours.
3. After a yes, build, verify, tag, push, and publish macOS (`EomaraAI-macOS-arm64.dmg`), `EomaraAI-VSCode.vsix`, and `SHA256SUMS.txt` from this Mac:

   ```bash
   sh scripts/release-mac.sh
   ```

   (Pass `--draft` if you want to keep the release as a draft until the Windows build finishes.)

4. To build and attach the Windows installer (`EomaraAI-Windows-x64-setup.exe`) on demand, trigger the manual Windows workflow on the pushed tag:

   ```bash
   gh workflow run installers.yml --ref X.Y.Z
   ```

5. Check that the GitHub Release has the expected installers, `EomaraAI-VSCode.vsix`, and `SHA256SUMS.txt`.

Never move a tag or replace a published file. When a Windows run fails for a reason outside the code, use `gh run rerun <id> --failed` or `gh workflow run installers.yml --ref X.Y.Z`. When the code is wrong, raise the version again.
