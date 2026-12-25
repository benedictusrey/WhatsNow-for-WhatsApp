# Publish WhatsNow

Maintained by [@benedictusrey](https://github.com/benedictusrey).

The whole routine, from version number to public release, is in
[Release WhatsNow](RELEASING.md). To commit and push with a window instead of
commands, see [GitHub Desktop](GITHUB_DESKTOP_PUBLISHING.md).

A release holds exactly four files:

- `WhatsNow_<version>_windows_x64-setup.exe`
- `WhatsNow_<version>_macos_universal.dmg` (Apple Silicon and Intel)
- `WhatsNow_<version>_linux_x86_64.AppImage`
- `checksums.sha256`

The source archives GitHub adds are not installers. Session profiles, credentials,
backups, caches, and installers never belong in a commit.
