//! The `whatsapp://` URI scheme handler (Windows).
//!
//! WhatsApp's own apps and web share sheets emit deep links in the
//! `whatsapp://send?phone=...&text=...` form. Registering the scheme lets
//! WhatsNow receive those links: Windows launches (or focuses) WhatsNow with
//! the raw URI on the command line, the URI is normalized to a
//! `web.whatsapp.com` URL, and the chat window is shown and navigated in
//! place — the same path as the user's listed wa.me/chat.whatsapp.com links.
//!
//! Design constraints (mirroring `aumid.rs`):
//! - Per-user HKCU registration only: never needs elevation, mirrors how the
//!   toast AUMID is already registered at every launch.
//! - `portable-mode` builds skip registration entirely: a portable executable
//!   must not modify the system's protocol associations (and its exe path may
//!   live on removable media).
//! - Every launch re-writes the command, so a moved/updated executable is
//!   picked up automatically; nothing stale survives an uninstall except a
//!   single HKCU key (documented in TROUBLESHOOTING.md).
//!
//! Windows gives non-browser applications no way to claim per-host `https://`
//! routing, so `https://wa.me/...` links clicked in OTHER apps keep flowing
//! to the default browser; only `whatsapp://` URIs reach WhatsNow from
//! outside. Inside WhatsNow, all eight listed hosts are handled by
//! `window.rs` (`whatsapp_family_host`).

pub use whatsnow_core::links::{deep_link_in_args, deep_link_url};

/// Register (or refresh) the `whatsapp://` protocol handler for the current
/// user. Windows-only; a no-op on every other platform. Portable builds skip
/// registration by design (see the module docs).
pub fn register() {
    #[cfg(all(windows, not(feature = "portable-mode")))]
    win::register();
}

#[cfg(all(windows, not(feature = "portable-mode")))]
mod win {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    /// UTF-16, NUL-terminated — suitable for `PCWSTR` args and `REG_SZ` data.
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Registry values under `HKCU\Software\Classes\whatsapp`:
    /// - `(Default)  = URL:WhatsNow Protocol`
    /// - `URL Protocol = ""` (empty REG_SZ marks this key as a protocol handler)
    /// - `shell\open\command (Default) = "...WhatsNow.exe" "%1"`
    ///
    /// `%1` is replaced by Windows with the full URI, which
    /// `deep_link_in_args` picks up in both the single-instance and the
    /// cold-start paths (lib.rs).
    pub fn register() {
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(error) => {
                crate::dlog::log(&format!("protocol: current_exe unavailable: {error}"));
                return;
            }
        };
        // Quote the executable path: spaces (e.g. "Program Files") would
        // otherwise split the command. `%1` must stay unquoted-by-us and
        // quoted in the template so Windows passes one argument.
        let command = format!("\"{}\" \"%1\"", exe.display());
        if let Err(error) = write_protocol_key(&command) {
            crate::dlog::log(&format!(
                "protocol: whatsapp:// registration FAILED: {error:?}"
            ));
            return;
        }
        crate::dlog::log(&format!(
            "protocol: whatsapp:// registered for {}",
            exe.display()
        ));
    }

    fn write_protocol_key(command: &str) -> windows::core::Result<()> {
        unsafe {
            let key = create_key("Software\\Classes\\whatsapp")?;
            set_string(&key, None, "URL:WhatsNow Protocol")?;
            set_string(&key, Some("URL Protocol"), "")?;
            let _ = windows::Win32::System::Registry::RegCloseKey(key);

            let shell = create_key("Software\\Classes\\whatsapp\\shell")?;
            let _ = windows::Win32::System::Registry::RegCloseKey(shell);
            let open = create_key("Software\\Classes\\whatsapp\\shell\\open")?;
            let _ = windows::Win32::System::Registry::RegCloseKey(open);

            let cmd = create_key("Software\\Classes\\whatsapp\\shell\\open\\command")?;
            let result = set_string(&cmd, None, command);
            let _ = windows::Win32::System::Registry::RegCloseKey(cmd);
            result
        }
    }

    unsafe fn create_key(subkey: &str) -> windows::core::Result<HKEY> {
        let subkey_wide = wide(subkey);
        let mut key = HKEY::default();
        let status = windows::Win32::System::Registry::RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_wide.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        );
        if status.is_err() {
            return Err(windows::core::Error::from_win32());
        }
        Ok(key)
    }

    unsafe fn set_string(
        key: &HKEY,
        value_name: Option<&str>,
        data: &str,
    ) -> windows::core::Result<()> {
        let name_wide = value_name.map(wide).unwrap_or_default();
        let data_wide = wide(data);
        let status = windows::Win32::System::Registry::RegSetValueExW(
            *key,
            PCWSTR(if name_wide.is_empty() {
                std::ptr::null()
            } else {
                name_wide.as_ptr()
            }),
            None,
            REG_SZ,
            Some(std::slice::from_raw_parts(
                data_wide.as_ptr() as *const u8,
                data_wide.len() * std::mem::size_of::<u16>(),
            )),
        );
        if status.is_err() {
            return Err(windows::core::Error::from_win32());
        }
        Ok(())
    }
}
