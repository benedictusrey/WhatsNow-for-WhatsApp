# WhatsNow 2.8.0 — borderless windows, new Settings, a new Linux app

A design and reliability update. Created and maintained by
[@benedictusrey](https://github.com/benedictusrey).

## What's new

### Added

- **Borderless windows on Windows.** Account windows have no system frame. A thin
  strip in WhatsApp's own colours holds the title and Minimize, Maximize and Close.
  Dragging, double-click, screen-edge snapping by dragging and the system menu are
  Windows' own. If WhatsApp cannot load, the normal Windows frame comes back.
- **A new Linux app.** Linux now brings its own Chromium (Electron), so calls and
  screen sharing are possible and WhatsNow behaves the same on every distribution.
  WebKitGTK is no longer needed. Accounts, settings and the app lock are kept; every
  account must link the phone once more. The download is larger (about 125 MB).
- Settings has Minimize and Maximize next to Close.

### Changed

- **Settings, About and the lock screen are redesigned.** One layout for every
  panel, switches instead of checkboxes, a Focus panel that shows the time left,
  and theme previews drawn with the colours each chat theme really uses. All
  options, themes and rules are the same.
- The rules for accounts, app lock, notifications and settings are one Rust crate used
  by all three systems.
- Settings no longer shifts: saving messages and the scrollbar have their own
  space, and a theme change fades the whole window at once.
- The auto-lock timer waits while a call window is open, and does not raise the
  password window over other work when WhatsNow sits in the tray.
- Links that WhatsApp opens in its own popup now use the account that opened them.

### Fixed

- **First launch.** One reveal path: no white or empty window, no jump, and a
  window that was maximized comes back maximized without flashing its small size.
- **First login.** The theme is applied before the first paint instead of after it.
- **"Get WhatsApp for Windows" prompts** are hidden before they are drawn, and the
  cleanup can no longer hide a chat whose name or message mentions the app.
- **App lock.** A window that finishes loading while the app is locked stays hidden.
  Locking within four seconds of opening Settings no longer brings Settings back on
  top of the lock screen. The password field works while Windows Hello is open.
- **Calls.** The call window starts in the right theme, shows its connecting screen
  even on a slow start, and stays open while the call is in picture-in-picture.
- **Notifications.** No alerts for old chats that appear while history loads, when
  scrolling, or after a search or filter. Clicking several alerts opens them one by
  one and gives up after 8 seconds instead of jumping later.
- **Removing an account or resetting the app** now really deletes the stored
  WhatsApp session, and finishes at the next start if a file was still in use.
- Settings saves what you are typing before it closes (also with Alt+F4), shows a
  failed save instead of closing over it, no longer reads an emptied
  auto-lock field as "off", and keeps the keyboard focus when accounts refresh.
- Settings opens in front when chat windows are kept on top.

### Security

- Settings and the lock screen hold only the window permissions they use, and the
  unused `get_theme` command is gone.

### Removed

- Unused and duplicate page scripts, styles and helper code.

## Installation and compatibility

One installer per operating system: `WhatsNow_2.8.0_windows_x64-setup.exe`
(Windows), `WhatsNow_2.8.0_macos_universal.dmg` (macOS, Apple Silicon and Intel in
one), and `WhatsNow_2.8.0_linux_x86_64.AppImage` (Linux; run `chmod +x` once).

Fully quit WhatsNow from the tray before upgrading. On Linux, link your phone again
after the update and remove the old entry under Linked devices. Verify your download against
`checksums.sha256`. Windows builds are unsigned; macOS builds are not Developer ID
signed or notarized. What was tested, and what was not, is in the
[2.8.0 record](https://github.com/benedictusrey/WhatsNow-for-WhatsApp/blob/main/WhatsNow_v2.8.0.md).
