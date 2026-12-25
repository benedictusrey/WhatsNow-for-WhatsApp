# Release WhatsNow

Maintained by [@benedictusrey](https://github.com/benedictusrey).

One release is three installers built from **the same commit**. Only macOS uses
GitHub Actions; its minutes cost ten times a Linux minute.

| Installer | Built | With |
| --- | --- | --- |
| `WhatsNow_<version>_windows_x64-setup.exe` | locally, Windows | `cargo tauri build --bundles nsis --features windows-memory` |
| `WhatsNow_<version>_linux_x86_64.AppImage` | locally, Linux or WSL | `sh scripts/build-linux.sh` |
| `WhatsNow_<version>_macos_universal.dmg` | GitHub Actions | **Build the macOS installer** (manual start only) |

No push, tag, or documentation change starts a workflow.

## 1. Prepare

1. Set the version in `VERSION`, `core/Cargo.toml`, `src-tauri/Cargo.toml`,
   `src-tauri/tauri.conf.json`, `electron-linux/package.json`, the three lock files
   (`core/`, `src-tauri/`, `electron-linux/`), and the Settings cache tokens.
2. Update `CHANGELOG.md`, `RELEASE_NOTES.md`, and `WhatsNow_v<version>.md`. State
   what was not tested.
3. Keep the locked behavior in [AGENTS.md](../AGENTS.md).

## 2. Check locally

```bash
(cd core && cargo fmt --check && cargo test && cargo clippy --all-targets -- -D warnings)
(cd src-tauri && cargo fmt --check && cargo test --features windows-memory,portable-mode)
(cd src-tauri && cargo clippy --all-targets --features windows-memory,portable-mode -- -D warnings)
node --test electron-linux/test.cjs
for test in src-tauri/resources/*.test.mjs settings-ui/*.test.mjs scripts/*.test.mjs; do node "$test" || break; done
node scripts/check-docs.mjs
actionlint
```

Install and try the Windows and Linux builds. The `check` workflow repeats these
checks on every system; it runs by hand or on pull requests that change code.

## 3. Build

1. Commit everything. Every installer comes from this commit.
2. Build Windows and Linux, and copy both files to `dist/release/` under the names
   above. Tauri calls the Windows file `WhatsNow_<version>_x64-setup.exe`: rename it.
3. Push once, then start the macOS build on that branch:

   ```bash
   gh workflow run release.yml --ref <branch>
   gh run list --workflow release.yml --limit 1   # shows the run and its commit
   gh run download <run-id> --dir dist/macos
   ```

4. Copy the DMG to `dist/release/` as well.

## 4. Merge the three installers

```bash
node scripts/merge-release.mjs dist/release
```

It stops unless the folder holds exactly the three installers of this version, and
writes `checksums.sha256`.

## 5. Publish

1. Merge to `main` and confirm it contains the built commit.
2. Create the draft, check it, then publish it:

   ```bash
   gh release create v<version> dist/release/* --draft --target main \
     --title "WhatsNow <version>" --notes-file RELEASE_NOTES.md
   gh release edit v<version> --draft=false
   ```

3. Download the public files once and compare them with `checksums.sha256`.

Never replace a published file or move its tag; ship a new version. Windows builds
are unsigned, and macOS builds are not signed or notarized: say so.
