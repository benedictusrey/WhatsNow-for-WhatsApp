//! Per-platform desktop biometric / local-auth. The default ("password-only") account
//! never touches this; it's an optional unlock shortcut. Every backend returns a plain
//! yes/no — no key material — so it can gate the UI but cannot decrypt anything.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Usable now (Hello configured / Touch ID enrolled).
    Available,
    /// The mechanism exists but isn't set up (no enrolled print, etc.).
    NotConfigured,
    /// Not supported on this OS / version.
    Unsupported,
}

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;

pub fn availability() -> Availability {
    platform::availability()
}

/// Blocking. `reason` must be non-empty (macOS aborts on an empty reason).
pub fn authenticate(app: &tauri::AppHandle, reason: &str) -> Result<bool, String> {
    platform::authenticate(app, reason)
}

pub fn label() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Windows Hello"
    }
    #[cfg(target_os = "macos")]
    {
        "Touch ID"
    }
}
