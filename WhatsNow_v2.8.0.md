# WhatsNow v2.8.0 — record of revisions

_2026-12-25 · Created and maintained by Benedictus Reynaldo Hartanto ([@benedictusrey](https://github.com/benedictusrey))._

What changed for users is in [CHANGELOG.md](CHANGELOG.md), locked behavior in
[AGENTS.md](AGENTS.md), and the plans in docs/superpowers/plans:
[app](docs/superpowers/plans/2026-12-25-whatsnow-2.8.0.md) and
[release](docs/superpowers/plans/2026-12-25-whatsnow-2.8.0-release.md).

## Decisions

- One engine per system: WebView2 on Windows, WKWebView on macOS, Chromium through
  Electron on Linux, because WebKitGTK has no call support. The rules are one Rust
  crate, `core/`. See [Platform support](docs/PLATFORM_SUPPORT.md).
- Linux accounts, settings and the app lock carry over; the WhatsApp login does not.
- Windows and Linux are built locally, macOS on GitHub Actions, from one commit.
- Borderless is for Windows. macOS and Linux keep their native frame.
- Call windows and WhatsApp's link popup keep the system frame.
- The strip is part of the page. Without a WhatsApp page (offline, error page) Rust
  puts the system frame back, so a window can always be moved and closed.
- Settings gets a taskbar button only while it is minimized.
- Idle auto-lock waits while a call window is open.
- Files are attached only to the chat they were dropped on.

## Tests

| Check | Result |
| --- | --- |
| Rust unit tests | 151 passed: 74 shared rules, 15 Linux backend, 62 Windows and macOS app |
| JavaScript suites | 19 passed, 3 of them new (`titlebar`, `settings-close`, `merge-release`), and 5 Linux host tests |
| Windows 11, isolated test copy | start, reveal, Minimize, Maximize, Restore, Close to tray, reopen, offline frame, theme change, Settings buttons, lock, wrong password, unlock, lock while Settings opens, Alt+F4 in Settings with an unsaved or rejected value |
| Windows 11, installed and signed in | the maintainer used an earlier 2.8.0 build and confirmed it works well |
| Linux (Arch, no visible screen) | start, login page, WebRTC present, theme, Settings, accounts and separate profiles, call window opens and closes, download, lock, wrong password, unlock, lock window cannot be closed, close to tray, `--toggle`, `--settings`, `--minimized`, full reset, clean quit, recovery after an offline start and after a page crash |
| Linux AppImage | starts hidden on a real display with the sandbox on; `install-linux.sh` installs it with icon and menu entry |
| macOS (GitHub Actions, Intel Mac) | 148 Rust tests passed; the universal DMG was built and holds both Intel and Apple Silicon code |

Not verified:

- **Linux:** a signed-in account, a real call, screen sharing, notifications and tray
  menu on a desktop, the shortcut on Wayland, polkit unlock, other distributions.
- **macOS:** nobody has run this build by hand.
- **Windows:** several monitors, and a full reset with a real session.
