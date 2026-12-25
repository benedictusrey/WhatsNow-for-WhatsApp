# Platform support

WhatsNow is authored and maintained solely by
[@benedictusrey](https://github.com/benedictusrey).

| System | Installer | Engine | Checked for 2.8.0 |
| --- | --- | --- | --- |
| Windows 10/11 x64 | NSIS setup | Rust + Microsoft Edge WebView2 | Windows 11, signed in. Windows 10 not checked |
| macOS 12.1+ (Apple Silicon and Intel) | Universal DMG | Rust + Apple WKWebView | Built and unit-tested on GitHub Actions. Not run by hand |
| Linux x64 | AppImage | Rust + Electron (Chromium) | Arch Linux, up to WhatsApp's login page |

Windows builds are unsigned; macOS builds are not signed or notarized.

## Why each system has its own engine

- **Windows** already has WebView2, which is Chromium. The app stays small.
- **macOS** has no WebView2, so WhatsNow uses the system's own WKWebView.
- **Linux** has no WebView2 either. Its system webview, WebKitGTK, is normally built
  without WebRTC, so WhatsApp calls could never work, and it differs per
  distribution. Since 2.8.0 the Linux app brings Chromium along: calls, screen
  sharing, and media behave the same everywhere. The price is a larger download
  (about 117 MB).

The rules (accounts, app lock, notifications, settings) are one Rust crate, `core/`,
on every system. On Linux, Electron only draws the windows and does what the Rust
program tells it to.

## Limits

- WhatsApp decides which features an account gets, including calls.
- More than one account needs macOS 14 or newer.
- The borderless window strip is for Windows; macOS and Linux keep their own frame.
- Chromium's sandbox needs Linux user namespaces. Where the system blocks them
  (`unshare -Ur true` fails, as on some Ubuntu setups), WhatsNow starts without the
  sandbox.
- On Wayland the desktop decides whether an app may use a global shortcut. If it
  refuses, bind `whatsnow --toggle` in the desktop's keyboard settings.
- The tray icon needs a desktop that shows tray icons. GNOME needs the AppIndicator
  extension; otherwise start WhatsNow again to bring its window back.

Default shortcuts: `Alt+W` (Windows), `Option+W` (macOS), `Ctrl+Alt+W` (Linux).
They can be changed in Settings.
