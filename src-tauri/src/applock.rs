//! The app-lock file and the reset. The rules live in `whatsnow_core`.

use tauri::{AppHandle, Manager};
pub use whatsnow_core::applock::*;

pub fn load(app: &AppHandle) -> AppLockConfig {
    app.path()
        .app_config_dir()
        .map(|config| load_from(&config))
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, c: &AppLockConfig) -> tauri::Result<()> {
    Ok(save_to(&app.path().app_config_dir()?, c)?)
}

pub fn request_reset(app: &AppHandle) -> Result<(), String> {
    request_reset_in(&app.path().app_config_dir().map_err(|e| e.to_string())?)
}

/// Finish a requested reset before any webview exists. Returns true while it is
/// still incomplete, so the app must start locked.
///
/// macOS keeps web sessions in system-managed stores, not in these folders; a
/// reset there may leave a session signed in (not verified on a Mac).
pub fn finish_pending_reset(app: &AppHandle) -> bool {
    let path = app.path();
    let (Ok(config), Ok(data), Ok(local)) = (
        path.app_config_dir(),
        path.app_data_dir(),
        path.app_local_data_dir(),
    ) else {
        return false;
    };
    finish_reset_in(&config, &data, &local)
}
