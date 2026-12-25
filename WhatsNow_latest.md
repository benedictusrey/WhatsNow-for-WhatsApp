# WhatsNow — current feature guide

_v2.8.0 · 2026-12-25 · Created and maintained by Benedictus Reynaldo Hartanto ([@benedictusrey](https://github.com/benedictusrey))._

---

WhatsNow brings the official WhatsApp Web experience into a dedicated desktop
workspace, with account management, Focus tools, local App Lock, native alerts,
and personalized appearance. It is an independent project, not an official
WhatsApp or Meta product.

**“Latest” here means the current documented version**, not a guarantee of
validation on every platform. Download only assets
actually attached to the [official releases](https://github.com/benedictusrey/WhatsNow-for-WhatsApp/releases).
See the [changelog](CHANGELOG.md) and [what was tested](WhatsNow_v2.8.0.md).

The Windows build retains NORMAL memory priority for background account/call
webviews. Ongoing sound is not deliberately silenced by tray hiding or App Lock.
Manual pause/mute and OS controls remain in force; background RAM may increase.
Extended live WhatsApp playback remains unverified. A real call was checked on Windows with 2.7.0: its window opens and closes together with the call.
Owned Windows audio sessions also receive WhatsNow's name, existing icon, and
app-specific mixer grouping. WhatsNow clears Windows' saved mute on its own audio sessions so it is never muted. This does not install an audio driver,
or establish independent persisted-mute behavior without two-app live testing.

## 💬 Messaging and media

![Illustrated overview of WhatsNow desktop tools](docs/assets/WhatsNow%20features.png)

*Concept artwork; controls and service availability depend on the actual build/platform.
See [artwork notes](docs/assets/README.md) for interpretation limits.*

- Use WhatsApp Web's linked-device login, chats, groups, communities, reactions,
  replies, search, and other features that the service exposes to your account
- Send files through the native attachment confirmation flow
- Drag files into the active chat without opening the Attach menu or file picker
- Process file batches with bounded file-count/size validation and chunked transfer
- Cancel an attachment transfer without intentionally navigating away from the chat
- Open ordinary HTTP/HTTPS links in the operating system's browser flow
- Keep supported WhatsApp-family content in the app's reusable content window
- Use a profile-based window title such as `WhatsNow — Ben`

WhatsApp controls service availability and media encoding. WhatsNow does not
guarantee that every high-resolution image will be offered or transmitted as HD;
use WhatsApp's own available quality/document options. Calls, channels, status,
and other service features can vary by account, rollout, webview, and platform.

## 👥 Accounts and desktop controls

Add, open, rename, mute/unmute, and remove named account spaces through
**Settings → Accounts**. Every surface (tray menu, Settings, toasts, window title)
shows the name you typed in Rename; when none is set, it shows the detected
WhatsApp profile name. Leave Rename empty to go back to the profile name.
WhatsNow also adds a small button in WhatsApp's chat-list header, next to the ⋮
menu, that opens WhatsNow Settings. Sessions use isolated webview profiles where supported; multiple isolated
accounts on macOS require macOS 14 or later.

Desktop preferences include close-to-tray, start minimized, launch at sign-in,
always-on-top chat windows, and a configurable global show/hide shortcut.
Fresh settings enable startup launch and close-to-tray; existing saved settings
remain authoritative. Startup integration depends on OS policy/permission.

| Platform | Default global shortcut |
| --- | --- |
| Windows | `Alt+W` |
| macOS | `Option+W` |
| Linux | `Ctrl+Alt+W` |

Settings offers shortcut recording and presets. A conflicting shortcut or desktop
environment may require choosing another combination. **Quit** from the tray to
stop background accounts; closing the window with close-to-tray enabled is not Quit.

## 🎯 Focus and notifications

Focus pauses native alerts without intentionally disconnecting chats. Choose
15, 30, or 45 minutes; 1, 2, or 4 hours; or a custom interval from 1 minute to
24 hours. Account-level mute and global notification preferences are separate.

Native alerts support message previews or generic private text, a test button,
and sender-chat activation. The bridge retains group/community routing metadata
and can highlight a matching message when its identifier and rendered history
are available. Startup history/replayed messages are filtered rather than treated
as new incoming messages. Active-chat foreground suppression, Focus, and App Lock
participate in notification policy.

On Windows, previews use compact native toast notifications, not a separate
floating window. The preferred preview duration defaults to **2 seconds**, with
a 2–30-second setting. **Exact visible duration is not guaranteed**: Windows
controls banner timing, accessibility behavior, and notification history. A missed
notification can remain in the notification center after its banner disappears.
Linux/macOS notification behavior depends on their native service.

The tray icon remains the WhatsNow icon without a numeric tray overlay. Unread
state is still used for account/desktop indicators where the platform supports it.
Portable Windows builds skip installer-style protocol and notification-identity
registration; prefer an installed build for the most reliable desktop integration.

## ⚙️ Appearance and Settings

| Theme family | Choices | Wallpaper behavior |
| --- | --- | --- |
| Official | Dark, Light | WhatsApp doodles retained |
| Dark personality | Graphite, Midnight, Forest, Ocean | Doodles suppressed |
| Light/pastel personality | Blush, Lavender, Candy, Aurora | Doodles suppressed |

Aurora provides the soft pastel-spectrum option. The legacy stored `system`
choice corresponds to the UI's official Dark option, not an additional
OS-following theme. There is no independent doodle switch: the selected theme
determines the behavior. Theme changes are applied without visible profile-menu
navigation or document refresh. Existing composer/emoji protections are retained.

Settings has Overview, Accounts, Focus, Appearance, Notifications, Preferences,
Security, and About sections. Overview provides account, Focus, and appearance
shortcuts. The frameless window reveals after initial paint and can close after
30 seconds of inactivity. It has Minimize, Maximize, and Close, and every change
saves by itself. About and the footer use the concise **Benedictus RH** identity,
with `@benedictusrey` linking to the author's GitHub profile.

## 🔗 Phone links and calling windows

Installed Windows builds register `whatsapp://send` handoff support. An external
HTTPS `wa.me` link first opens in a browser; choose **Open WhatsApp** there.
The current implementation selects a matching visible chat or uses native
New chat search without reloading. Prefilled text is draft-only; existing drafts
are protected. Escape cancels lookup and a newer link supersedes an older one.
An open user editing panel can deliberately block automatic lookup.

This routing relies on WhatsApp's changing UI, not a stable public navigation
API. Controlled regressions pass, but final installed live acceptance is still
pending. Portable mode does not register protocol associations, and this release
does not add macOS/Linux protocol registration.

Supported call-stage URLs open a separate native window with resize, minimize,
maximize, opener-session continuity, and monitor/DPI-aware initial geometry.
Calling itself remains dependent on WhatsApp Web, OS permissions, hardware, and
account eligibility. In 2.6.2, the maintainer confirmed working Windows calling
after the popup/opener repair. The camera prefers full-frame capture where
supported; the receiving phone controls display cropping. Native fixtures cover
maximize, restore, and resize; calling on macOS and Linux remains unconfirmed.

## 🔐 Privacy and local protection

WhatsNow does not add a project-operated chat relay, analytics SDK, or advertising
SDK in the reviewed source. **This does not mean no data is stored or transmitted**:
WhatsApp Web communicates with WhatsApp, and local webview profiles retain session
data. Account labels, settings, lock configuration, and bounded diagnostic logs
also live locally. Review files before sharing them.

App Lock offers a locally hashed password, lock on launch/hide, idle locking,
and optional OS-backed biometric verification where supported. Passwords use
Argon2id with a random salt. App Lock is a window-access barrier, **not disk
encryption**; use full-disk encryption for at-rest protection. Native notification
previews may be retained by the OS, including on the lock screen.

On Windows, chat windows have no system frame: a thin strip in WhatsApp's colours
holds the title and window buttons.

The remote WhatsApp page may call only a few commands; Settings and lock
commands are separately scoped. External links are validated, remote `file://`
navigation is blocked, and attachment transfers have resource limits. These
are defensive boundaries, not a security certification or a malware-free guarantee.
Read [Privacy](PRIVACY.md) and [Security](SECURITY.md).

## 📦 Platforms and installation

| Platform | Installer | Engine |
| --- | --- | --- |
| Windows x64 | Setup EXE | Microsoft Edge WebView2 |
| macOS (Apple Silicon and Intel) | Universal DMG | Apple WKWebView |
| Linux x64 | AppImage | Chromium, included through Electron |

Keep the system updated. [Platform support](docs/PLATFORM_SUPPORT.md) explains the
engines and lists what was checked; [Installation](docs/INSTALLATION.md) has the steps.
 an executable normally preserves per-user sessions; it is not a clean
data reset. Verify the exact package checksum and inspect its signature status.
The currently prepared Windows files are unsigned; do not disable antivirus or
add broad exclusions to run a package you have not verified.

## ⚡ Performance expectations and support

The Windows build keeps all account/call webviews at NORMAL memory
priority while visible, unfocused, minimized, tray-hidden, or App Locked.
This reliability-first policy may increase background RAM. Background scripts
and connections are not deliberately suspended. Multiple engine processes are expected.

There is **no fixed RAM promise**, no single-process trick, and no verified
universal advantage over Microsoft's official client. Measure the complete
WhatsNow process tree, including WebView2, under comparable account/workload
conditions—not just the small Rust host executable. See [Windows notes](docs/WINDOWS.md).

Report reproducible problems through the repository, omitting phone numbers,
messages, session data, and private screenshots. Use the private reporting route
in [Security](SECURITY.md) for vulnerabilities. The app and accompanying code
are provided under [MIT](LICENSE), with [retained notices](THIRD_PARTY_NOTICES).
