# Install WhatsNow

WhatsNow is authored and maintained solely by
[@benedictusrey](https://github.com/benedictusrey).

Copyright (c) 2026 @benedictusrey. Released under the
[MIT License](../LICENSE).

## Choose a package

Download files from the
[latest WhatsNow release](https://github.com/benedictusrey/WhatsNow-for-WhatsApp/releases/latest).

Each release has exactly one installer per operating system:

| Platform | Package | Notes |
| --- | --- | --- |
| Windows 10/11 (x64) | `WhatsNow_<version>_windows_x64-setup.exe` | Start menu integration, shortcuts, native notifications, and an uninstaller |
| macOS 12.1+ | `WhatsNow_<version>_macos_universal.dmg` | One DMG for Apple silicon and Intel Macs |
| Linux x64 | `WhatsNow_<version>_linux_x86_64.AppImage` | Runs on any mainstream distribution; run `chmod +x` once after downloading |

`checksums.sha256` lists the SHA-256 of all three. The MSI, portable
executable, and per-architecture macOS packages are not attached to releases;
build them yourself with `scripts/build-windows.ps1` or `cargo tauri build`.

GitHub lists a SHA-256 digest beside each release asset. Compare that digest
before you run a downloaded package. Windows users should also verify the
Authenticode publisher.

## Windows

### NSIS setup

1. Download the x64 setup executable.
2. Check the SHA-256 checksum and inspect **Properties > Digital Signatures**
   when a signature is present. The Windows release packages are unsigned;
   a missing signature must not be described as a verified publisher.
3. Run the setup and start WhatsNow from the Start menu.

PowerShell can display the signature and hash:

```powershell
Get-AuthenticodeSignature .\WhatsNow_2.8.0_windows_x64-setup.exe |
  Format-List Status,StatusMessage,SignerCertificate
Get-FileHash .\WhatsNow_2.8.0_windows_x64-setup.exe -Algorithm SHA256
```

The repository installer accepts a local package:

```powershell
.\scripts\install-windows.ps1 `
  -Source .\WhatsNow_2.8.0_windows_x64-setup.exe `
  -ExpectedSha256 'RELEASE_SHA256'
```

It can also select the newest compatible GitHub release:

```powershell
.\scripts\install-windows.ps1 -Repository 'benedictusrey/WhatsNow-for-WhatsApp'
```

### MSI (built locally)

The MSI is not attached to releases; build it with `scripts/build-windows.ps1`.
Use it for managed deployment:

```powershell
msiexec.exe /i .\WhatsNow_2.8.0_windows_x64_en-US.msi
```

Your deployment system can pass its normal `msiexec` user-interface and logging
options.

### Portable (built locally)

The portable executable is not attached to releases; build it with
`scripts/build-windows.ps1`. The build output may include the version in its filename. You can keep that
name or rename it to `WhatsNow.exe`.

Run it in place, or install it with shortcuts:

```powershell
.\scripts\install-windows.ps1 `
  -Source .\WhatsNow.exe `
  -Portable `
  -InstallDir "$env:LOCALAPPDATA\Programs\WhatsNow"
```

Portable mode stores account sessions and Settings in Windows per-user
application-data directories. Replacing the executable does not remove your
sessions.

Portable builds skip installer-style Windows notification identity and protocol
registration. Native notification reliability depends on the OS's existing
identity state; use NSIS/MSI for desktop integration. WhatsNow does not create
a separate notification window.

### Windows requirement

WhatsNow needs Microsoft Edge WebView2. Windows 11 includes it. The installer
warns when it cannot detect the Evergreen runtime.

## macOS

WhatsNow requires macOS 12.1 or newer. Multiple isolated accounts require
macOS 14.

Install a downloaded DMG:

```bash
sh ./scripts/install-macos.sh \
  --source ./WhatsNow_2.8.0_macos_universal.dmg \
  --sha256 RELEASE_SHA256
```

Select the latest release:

```bash
sh ./scripts/install-macos.sh --repository benedictusrey/WhatsNow-for-WhatsApp
```

The script validates the `app.whatsnow.desktop` bundle identifier and installs
`WhatsNow.app` under `~/Applications` unless you pass `--install-dir`.

If macOS warns about an unsigned local development build, use a signed release.
Do not remove quarantine metadata from an unverified download.

## Linux

The AppImage runs on any 64-bit desktop distribution and brings its own Chromium.
Make it executable and start it:

```bash
chmod +x WhatsNow_2.8.0_linux_x86_64.AppImage
./WhatsNow_2.8.0_linux_x86_64.AppImage
```

If your system has no FUSE, add `--appimage-extract-and-run`.

**Coming from 2.7.0?** Accounts, settings, and the app lock stay, but every account
must link the phone once more: the new engine cannot read the old login. Remove the old entry under **Linked
devices** on your phone; its data on this computer goes when you reset WhatsNow.

Install it with a menu entry and the `whatsnow` command:

```bash
sh ./scripts/install-linux.sh \
  --source ./WhatsNow_2.8.0_linux_x86_64.AppImage \
  --sha256 RELEASE_SHA256
```

Select the latest release:

```bash
sh ./scripts/install-linux.sh --repository benedictusrey/WhatsNow-for-WhatsApp
```

The AppImage installer creates:

- `~/.local/opt/WhatsNow/WhatsNow.AppImage`
- `~/.local/bin/whatsnow`
- a desktop entry under `~/.local/share/applications`

To unlock with your system password or fingerprint, install the polkit rule once
(an AppImage cannot do this itself), then turn it on in **Settings > Security**:

```bash
./WhatsNow_2.8.0_linux_x86_64.AppImage --appimage-extract 'resources/*.policy'
sudo cp squashfs-root/resources/app.whatsnow.desktop.policy /usr/share/polkit-1/actions/
```

## Update

Close WhatsNow before replacing a portable executable or app bundle. Run the
new installer over the existing version for NSIS, MSI, or DMG updates, and replace the AppImage on Linux.
The installer keeps your per-user account data.

Back up your WhatsApp sessions through WhatsApp's supported account tools.
WhatsNow does not provide a portable export of browser cookies or authentication
tokens.

## Uninstall

### Windows installer

Open **Settings > Apps > Installed apps > WhatsNow > Uninstall**.

### Windows portable

Exit WhatsNow from the tray, then remove the portable executable and any
shortcuts you created.

### macOS

Quit WhatsNow and move `WhatsNow.app` from `~/Applications` to Trash.

### Linux AppImage

Remove the AppImage, launcher, and desktop entry created by the installer:

```bash
rm "$HOME/.local/opt/WhatsNow/WhatsNow.AppImage"
rm "$HOME/.local/bin/whatsnow"
rm "$HOME/.local/share/applications/whatsnow.desktop"
```

Uninstalling the application can leave per-user sessions and Settings so an
update or reinstall can reuse them. Read [Privacy](../PRIVACY.md) before deleting
application data. Removing those directories logs accounts out and cannot be
undone.

## Need help?

Read [Troubleshooting](TROUBLESHOOTING.md) or open a report through
[Support](../SUPPORT.md). Send security problems through the private route in
[SECURITY.md](../SECURITY.md).
