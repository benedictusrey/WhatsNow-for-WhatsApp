use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Runtime lock state. `unlocked == false` means the app is locked.
pub struct LockState {
    pub unlocked: Mutex<bool>,
    /// Labels of windows hidden by `lock_now`, to re-show on `unlock`.
    pub hidden: Mutex<Vec<String>>,
    /// Consecutive wrong passwords and the moment further attempts are allowed.
    pub attempts: Mutex<(u32, Option<Instant>)>,
}

impl LockState {
    pub fn new(unlocked: bool) -> Self {
        Self {
            unlocked: Mutex::new(unlocked),
            hidden: Mutex::new(Vec::new()),
            attempts: Mutex::new((0, None)),
        }
    }
}

/// Seconds to wait after `failures` consecutive wrong passwords: none for the
/// first four, then 1, 2, 4 ... capped at 30. Pure and unit-tested.
pub fn backoff_secs(failures: u32) -> u64 {
    if failures < 5 {
        0
    } else {
        (1u64 << (failures - 5).min(5)).min(30)
    }
}

/// Seconds still to wait before another password attempt is accepted.
pub fn lockout_remaining_secs(app: &AppHandle) -> Option<u64> {
    let state = app.try_state::<LockState>()?;
    let attempts = state.attempts.lock().unwrap_or_else(|e| e.into_inner());
    let until = attempts.1?;
    let remaining = until.checked_duration_since(Instant::now())?;
    Some(remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0))
}

pub fn record_unlock_failure(app: &AppHandle) {
    if let Some(state) = app.try_state::<LockState>() {
        let mut attempts = state.attempts.lock().unwrap_or_else(|e| e.into_inner());
        attempts.0 = attempts.0.saturating_add(1);
        let wait = backoff_secs(attempts.0);
        attempts.1 = (wait > 0).then(|| Instant::now() + Duration::from_secs(wait));
    }
}

pub fn record_unlock_success(app: &AppHandle) {
    if let Some(state) = app.try_state::<LockState>() {
        *state.attempts.lock().unwrap_or_else(|e| e.into_inner()) = (0, None);
    }
}

/// Whether a window label should be hidden behind the lock screen. Pure, unit-tested.
/// The lock window itself is never hidden; everything user-facing (`wa-*` + settings) is.
pub fn should_hide(label: &str) -> bool {
    label != "lock" && (label.starts_with("wa-") || label == "settings")
}

/// Pure predicate behind the lock-window IPC guard.
pub fn is_lock_label(label: &str) -> bool {
    label == "lock"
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

/// What the idle watcher should do. A running call is in use even when nobody
/// touches the mouse, and an app that sits in the tray must not put its password
/// prompt over whatever the user is watching. Pure and unit-tested.
#[derive(Debug, PartialEq, Eq)]
pub enum IdleLock {
    Wait,
    Quiet,
    Prompt,
}

pub fn idle_lock_decision(call_open: bool, on_screen: bool) -> IdleLock {
    match (call_open, on_screen) {
        (true, _) => IdleLock::Wait,
        (false, false) => IdleLock::Quiet,
        (false, true) => IdleLock::Prompt,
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
        .initialization_script(crate::window::settings_theme_bootstrap(theme))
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
        let _ = win.set_theme(theme.native_theme());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_covers_accounts_and_settings() {
        assert!(should_hide("wa-default"));
        assert!(should_hide("wa-acct-3"));
        assert!(should_hide("settings"));
    }

    #[test]
    fn should_hide_never_hides_the_lock_window() {
        assert!(!should_hide("lock"));
        assert!(!should_hide("some-future-internal-panel"));
    }

    #[test]
    fn backoff_grows_after_five_failures_and_is_capped() {
        for failures in 0..5 {
            assert_eq!(backoff_secs(failures), 0);
        }
        assert_eq!(backoff_secs(5), 1);
        assert_eq!(backoff_secs(6), 2);
        assert_eq!(backoff_secs(7), 4);
        assert_eq!(backoff_secs(8), 8);
        assert_eq!(backoff_secs(9), 16);
        assert_eq!(backoff_secs(10), 30);
        assert_eq!(backoff_secs(u32::MAX), 30);
    }

    #[test]
    fn idle_lock_waits_for_calls_and_stays_quiet_in_the_tray() {
        assert_eq!(idle_lock_decision(true, true), IdleLock::Wait);
        assert_eq!(idle_lock_decision(true, false), IdleLock::Wait);
        assert_eq!(idle_lock_decision(false, false), IdleLock::Quiet);
        assert_eq!(idle_lock_decision(false, true), IdleLock::Prompt);
    }

    #[test]
    fn is_lock_label_matches_only_lock() {
        assert!(is_lock_label("lock"));
        assert!(!is_lock_label("settings"));
        assert!(!is_lock_label("wa-default"));
    }
}
