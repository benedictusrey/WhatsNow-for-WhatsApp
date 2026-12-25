//! The settings file and its side effects. The rules live in `whatsnow_core`.

use tauri::{AppHandle, Manager};
pub use whatsnow_core::settings::*;

pub fn load(app: &AppHandle) -> Settings {
    app.path()
        .app_config_dir()
        .map(|config| load_from(&config))
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, s: &Settings) -> tauri::Result<()> {
    Ok(save_to(&app.path().app_config_dir()?, s)?)
}

pub fn set_focus_for(app: &AppHandle, minutes: u32) -> tauri::Result<Settings> {
    Ok(set_focus_in(&app.path().app_config_dir()?, minutes)?)
}

pub fn native_theme(theme: AppTheme) -> Option<tauri::Theme> {
    Some(if theme.is_light() {
        tauri::Theme::Light
    } else {
        tauri::Theme::Dark
    })
}

/// Parse a shortcut string without touching any registration, so a typo can be
/// rejected before it replaces a working shortcut.
#[cfg(desktop)]
pub fn parse_hotkey(hotkey: &str) -> Result<tauri_plugin_global_shortcut::Shortcut, String> {
    use std::str::FromStr;
    tauri_plugin_global_shortcut::Shortcut::from_str(hotkey.trim())
        .map_err(|error| format!("\"{}\" is not a valid shortcut ({error})", hotkey.trim()))
}

/// `Err` when the settings carry an enabled but unparseable shortcut.
pub fn validate_hotkey(s: &Settings) -> Result<(), String> {
    #[cfg(desktop)]
    if s.hotkey_enabled && !s.hotkey.trim().is_empty() {
        parse_hotkey(&s.hotkey)?;
    }
    let _ = s;
    Ok(())
}

/// Apply the side effects of settings (autostart, global shortcut, native theme,
/// always-on-top, chat appearance). Only what differs from `prev` is touched,
/// which keeps instant-apply cheap; `prev == None` (startup) applies everything.
/// Returns warnings joined as `Some(msg)`, or `None` when everything applied.
pub fn apply(app: &AppHandle, prev: Option<&Settings>, s: &Settings) -> Option<String> {
    #[cfg(desktop)]
    {
        let mut warnings = Vec::new();

        if prev.is_none_or(|p| p.autostart != s.autostart) {
            use tauri_plugin_autostart::ManagerExt;
            let autostart = app.autolaunch();
            match autostart.is_enabled() {
                Ok(enabled) if s.autostart && !enabled => {
                    if let Err(error) = autostart.enable() {
                        warnings.push(format!("autostart could not be enabled: {error}"));
                    }
                }
                Ok(enabled) if !s.autostart && enabled => {
                    if let Err(error) = autostart.disable() {
                        warnings.push(format!("autostart could not be disabled: {error}"));
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    warnings.push(format!("autostart status could not be read: {error}"));
                }
            }
        }

        if prev.is_none_or(|p| {
            p.hotkey_enabled != s.hotkey_enabled || p.hotkey.trim() != s.hotkey.trim()
        }) {
            if let Some(message) = apply_hotkey(app, prev, s) {
                warnings.push(message);
            }
        }

        let theme_changed = prev.is_none_or(|p| p.theme != s.theme);
        let on_top_changed = prev.is_none_or(|p| p.always_on_top != s.always_on_top);
        if theme_changed || on_top_changed {
            for (label, window) in app.webview_windows() {
                if theme_changed {
                    if let Err(error) = window.set_theme(native_theme(s.theme)) {
                        warnings.push(format!(
                            "{label} window theme could not be applied: {error}"
                        ));
                    }
                }
                // Call windows (`wa-call-*`) and the content popup are not
                // account windows: always-on-top and chat appearance belong to
                // account windows only.
                if !crate::accounts::is_account_label(&label) {
                    continue;
                }
                if theme_changed {
                    crate::window::apply_native_theme(&window, s.theme);
                }
                if on_top_changed {
                    if let Err(error) = window.set_always_on_top(s.always_on_top) {
                        warnings.push(format!(
                            "{label} always-on-top could not be applied: {error}"
                        ));
                    }
                }
                if theme_changed {
                    // Log the appearance decision so theme/doodle complaints can
                    // be verified from the log: theme -> doodles on/off is a FIXED
                    // mapping (official System/Light/Dark -> ON, personality -> OFF).
                    crate::dlog::log(&format!(
                        "appearance: theme={:?} doodles={}",
                        s.theme,
                        crate::window::caption_colors(s.theme).is_none(),
                    ));
                    if let Err(error) = window.eval(chat_appearance_script(s.theme, s.chat_doodles))
                    {
                        warnings.push(format!(
                            "{label} chat appearance could not be applied: {error}"
                        ));
                    }
                }
            }
        }

        if on_top_changed {
            // Last, so an open Settings window ends above the topmost chat window.
            if let Some(window) = app.get_webview_window("settings") {
                let _ = window.set_always_on_top(s.always_on_top);
            }
        }

        (!warnings.is_empty()).then(|| warnings.join("; "))
    }
    #[cfg(not(desktop))]
    {
        let _ = (app, prev, s);
        None
    }
}

/// Swap the registered global shortcut. The new string was already validated, so
/// the only remaining failure is a conflict with another application; in that
/// case the previous shortcut is put back so the user is never left without one.
#[cfg(desktop)]
fn apply_hotkey(app: &AppHandle, prev: Option<&Settings>, s: &Settings) -> Option<String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    let previous = prev
        .filter(|p| p.hotkey_enabled && !p.hotkey.trim().is_empty())
        .and_then(|p| parse_hotkey(&p.hotkey).ok());
    match prev {
        None => {
            let _ = gs.unregister_all();
        }
        Some(_) => {
            if let Some(old) = previous {
                let _ = gs.unregister(old);
            }
        }
    }
    if !(s.hotkey_enabled && !s.hotkey.trim().is_empty()) {
        return None;
    }
    let shortcut = match parse_hotkey(&s.hotkey) {
        Ok(shortcut) => shortcut,
        Err(error) => return Some(error),
    };
    match gs.register(shortcut) {
        Ok(()) => None,
        Err(error) => {
            if let Some(old) = previous {
                let _ = gs.register(old);
            }
            Some(format!("shortcut could not be registered: {error}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{native_theme, AppTheme, Settings};

    #[test]
    fn decorative_dark_themes_use_dark_native_chrome() {
        assert_eq!(native_theme(AppTheme::System), Some(tauri::Theme::Dark));
        assert_eq!(native_theme(AppTheme::Light), Some(tauri::Theme::Light));
        assert_eq!(native_theme(AppTheme::Midnight), Some(tauri::Theme::Dark));
        assert_eq!(native_theme(AppTheme::Forest), Some(tauri::Theme::Dark));
        assert_eq!(native_theme(AppTheme::Graphite), Some(tauri::Theme::Dark));
        assert_eq!(native_theme(AppTheme::Ocean), Some(tauri::Theme::Dark));
        assert_eq!(native_theme(AppTheme::Blush), Some(tauri::Theme::Light));
        assert_eq!(native_theme(AppTheme::Lavender), Some(tauri::Theme::Light));
        assert_eq!(native_theme(AppTheme::Candy), Some(tauri::Theme::Light));
        assert_eq!(native_theme(AppTheme::Aurora), Some(tauri::Theme::Light));
    }

    #[test]
    fn invalid_shortcut_is_rejected_before_it_can_be_saved() {
        let bad = Settings {
            hotkey: "Ctrl+Banana".into(),
            ..Default::default()
        };
        assert!(super::validate_hotkey(&bad).is_err());
        let disabled = Settings {
            hotkey_enabled: false,
            hotkey: "Ctrl+Banana".into(),
            ..Default::default()
        };
        assert!(super::validate_hotkey(&disabled).is_ok());
        assert!(super::validate_hotkey(&Settings::default()).is_ok());
    }
}
