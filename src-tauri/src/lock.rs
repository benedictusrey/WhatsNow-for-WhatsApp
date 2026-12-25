use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
pub use whatsnow_core::lock::*;

/// Runtime lock state. `unlocked == false` means the app is locked.
pub struct LockState {
    pub unlocked: Mutex<bool>,
    /// Labels of windows hidden by `lock_now`, to re-show on `unlock`.
    pub hidden: Mutex<Vec<String>>,
    pub attempts: Mutex<Attempts>,
}

impl LockState {
    pub fn new(unlocked: bool) -> Self {
        Self {
            unlocked: Mutex::new(unlocked),
            hidden: Mutex::new(Vec::new()),
            attempts: Mutex::default(),
        }
    }
}

/// Seconds still to wait before another password attempt is accepted.
pub fn lockout_remaining_secs(app: &AppHandle) -> Option<u64> {
    let state = app.try_state::<LockState>()?;
    let attempts = state.attempts.lock().unwrap_or_else(|e| e.into_inner());
    attempts.remaining_secs()
}

pub fn record_unlock_failure(app: &AppHandle) {
    if let Some(state) = app.try_state::<LockState>() {
        state
            .attempts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record_failure();
    }
}

pub fn record_unlock_success(app: &AppHandle) {
    if let Some(state) = app.try_state::<LockState>() {
        *state.attempts.lock().unwrap_or_else(|e| e.into_inner()) = Attempts::default();
    }
}

pub fn is_lock_window(window: &tauri::Window) -> bool {
    is_lock_label(window.label())
}

/// Read the current unlocked flag. Defaults to `true` (unlocked) when the state is
/// not yet managed, so nothing is accidentally gated before setup runs.
pub fn is_unlocked(app: &AppHandle) -> bool {
    app.try_state::<LockState>()
        .map(|s| *s.unlocked.lock().unwrap_or_else(|e| e.into_inner()))
        .unwrap_or(true)
}

/// IPC guard for sensitive commands.
pub fn require_unlocked(app: &AppHandle) -> Result<(), String> {
    if is_unlocked(app) {
        Ok(())
    } else {
        Err("locked".into())
    }
}

/// Lock the app: mark locked, hide every user-facing window (recording which were
/// visible), and show the lock screen.
fn lock_with_visibility(app: &AppHandle, show_lock: bool) {
    let state = match app.try_state::<LockState>() {
        Some(s) => s,
        None => return, // not yet set up — bail
    };
    // Idempotent: if already locked, just ensure the lock screen is up — do NOT
    // re-hide windows or clobber the recorded `hidden` list (which unlock restores).
    if !*state.unlocked.lock().unwrap_or_else(|e| e.into_inner()) {
        if show_lock {
            show_lock_window(app);
        }
        return;
    }
    *state.unlocked.lock().unwrap_or_else(|e| e.into_inner()) = false;
    let mut hidden = Vec::new();
    for (label, w) in app.webview_windows() {
        if should_hide(&label) && w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            hidden.push(label);
        }
    }
    *state.hidden.lock().unwrap_or_else(|e| e.into_inner()) = hidden;
    if show_lock {
        show_lock_window(app);
    } else if let Some(window) = app.get_webview_window("lock") {
        let _ = window.hide();
    }
}

pub fn lock_now(app: &AppHandle) {
    lock_with_visibility(app, true);
}

/// Lock while minimizing to the tray. The unlock prompt is deferred until the
/// user deliberately restores WhatsNow.
pub fn lock_to_tray(app: &AppHandle) {
    lock_with_visibility(app, false);
}

/// Show this window again once the user unlocks (its page finished loading while
/// the app was locked).
pub fn show_after_unlock(app: &AppHandle, label: &str) {
    if let Some(state) = app.try_state::<LockState>() {
        let mut hidden = state.hidden.lock().unwrap_or_else(|e| e.into_inner());
        if !hidden.iter().any(|known| known == label) {
            hidden.push(label.to_string());
        }
    }
}

/// Lock because the computer was idle.
pub fn lock_when_idle(app: &AppHandle) {
    let windows = app.webview_windows();
    let call_open = windows
        .keys()
        .any(|label| label.starts_with(crate::call_window::LABEL_PREFIX));
    let on_screen = windows.iter().any(|(label, window)| {
        should_hide(label)
            && window.is_visible().unwrap_or(false)
            && !window.is_minimized().unwrap_or(false)
    });
    match idle_lock_decision(call_open, on_screen) {
        IdleLock::Wait => {}
        IdleLock::Quiet => lock_to_tray(app),
        IdleLock::Prompt => lock_now(app),
    }
}

/// Unlock the app: mark unlocked, destroy the lock window, and restore the windows
/// that were visible when we locked (or fall back to the active account).
pub fn unlock(app: &AppHandle) {
    let state = match app.try_state::<LockState>() {
        Some(s) => s,
        None => return, // not yet set up — bail
    };
    *state.unlocked.lock().unwrap_or_else(|e| e.into_inner()) = true;
    if let Some(w) = app.get_webview_window("lock") {
        let _ = w.destroy();
    }
    let hidden = std::mem::take(&mut *state.hidden.lock().unwrap_or_else(|e| e.into_inner()));
    // Bring back what was open, then raise one window instead of all in turn.
    for label in &hidden {
        if let Some(window) = app.get_webview_window(label) {
            crate::window::present(&window);
        }
    }
    crate::window::show_active(app);
    if hidden.iter().any(|label| label == "settings") {
        if let Some(settings) = app.get_webview_window("settings") {
            let _ = settings.set_focus();
        }
    }
}

/// Create-or-show the dedicated lock window. `content_protected` blocks screen
/// capture of the lock screen; `prevent_close` while locked stops the X from
/// relaunching into an unlocked state.
pub fn show_lock_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("lock") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let theme = crate::settings::load(app).theme;
    let built = WebviewWindowBuilder::new(app, "lock", WebviewUrl::App("lock.html".into()))
        .title("WhatsNow — Locked")
        // Start in the saved theme: the page used to open in default Dark and
        // switch after an async IPC round trip, and the webview showed white
        // until its first paint.
        .initialization_script(whatsnow_core::theme::settings_theme_bootstrap(theme))
        .background_color(crate::window::settings_window_background(theme))
        .inner_size(420.0, 540.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .content_protected(true)
        .center()
        .focused(true)
        .build();

    if let Ok(win) = built {
        let _ = win.set_theme(crate::settings::native_theme(theme));
        let app_handle = app.clone();
        win.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if !is_unlocked(&app_handle) {
                    api.prevent_close();
                }
            }
        });
    }
}
