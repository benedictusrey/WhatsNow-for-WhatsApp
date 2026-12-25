//! The rules WhatsNow follows on every system: settings, accounts, the app lock,
//! notifications and links. No window toolkit here. Windows and macOS use it from
//! `src-tauri`; on Linux the `whatsnow-backend` program uses it for Electron.
//!
//! Authored and maintained solely by @benedictusrey.

pub mod accounts;
pub mod applock;
pub mod dlog;
pub mod links;
pub mod lock;
pub mod menu;
pub mod notify;
pub mod settings;
pub mod theme;
