//! The accounts file and the stored sessions. The rules live in `whatsnow_core`.

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
pub use whatsnow_core::accounts::*;

/// Per-account unread counts, keyed by account id. Managed app state.
pub type UnreadMap = Mutex<std::collections::HashMap<String, u32>>;
/// Window label of the last-focused account window (e.g. `wa-default`). Managed app state.
pub type ActiveAccount = Mutex<String>;

pub fn load(app: &AppHandle) -> AccountsFile {
    app.path()
        .app_config_dir()
        .map(|config| load_from(&config))
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, f: &AccountsFile) -> tauri::Result<()> {
    Ok(save_to(&app.path().app_config_dir()?, f)?)
}

fn profiles_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join("profiles"))
}

/// The on-disk profile directory for an account (Windows data_directory).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn profile_dir(app: &AppHandle, id: &str) -> tauri::Result<PathBuf> {
    Ok(profiles_dir(app)?.join(id))
}

/// Delete the stored session of a removed account. macOS keeps the store itself
/// (`data_store_identifier`), nothing to delete.
pub fn delete_profile(app: &AppHandle, id: &str) {
    if cfg!(target_os = "macos") {
        return;
    }
    if let Ok(profiles) = profiles_dir(app) {
        delete_profile_in(profiles, id);
    }
}

/// Finish account removals from the previous run. Call before building windows.
pub fn finish_pending_deletions(app: &AppHandle) {
    let (Ok(profiles), Ok(data)) = (profiles_dir(app), app.path().app_local_data_dir()) else {
        return;
    };
    finish_deletions_in(&profiles, &default_store(&data, cfg!(windows)));
}
