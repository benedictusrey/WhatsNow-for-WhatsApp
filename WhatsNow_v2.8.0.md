# WhatsNow v2.8.0 — record of revisions

_2026-12-25 · Created and maintained by Benedictus Reynaldo Hartanto ([@benedictusrey](https://github.com/benedictusrey))._

Not released yet: this records the work on the local branch `v2.8.0`. The user-facing
list is in [CHANGELOG.md](CHANGELOG.md), locked behavior in [AGENTS.md](AGENTS.md), and
the plan in [docs/superpowers/plans](docs/superpowers/plans/2026-12-25-whatsnow-2.8.0.md).

## Decisions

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
| Rust unit tests (`cargo test --lib`) | 133 passed |
| JavaScript suites | 18 passed, 2 of them new (`titlebar`, `settings-close`) |
| Live, Windows 11, isolated test copy | start, reveal, Minimize, Maximize, Restore, Close to tray, reopen, offline frame, theme change, Settings buttons, lock, wrong password, unlock, lock while Settings opens, Alt+F4 in Settings with an unsaved or rejected value |
| Live login page | strip, layout and theme checked; no "download the app" prompt |

Not verified: a signed-in account with the new strip (chat list, photo viewer, drag and
drop), a real call, Windows Hello, a full reset on a machine with a real session, and any
macOS or Linux build. These need a check before the release.
