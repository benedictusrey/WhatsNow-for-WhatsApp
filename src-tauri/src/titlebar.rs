//! The account windows' own title strip.
//!
//! On Windows the account windows have no system frame. `titlebar.js` draws a
//! thin strip inside the page; everything it does or shows is decided here. When
//! no such page is on screen (offline, a page that is not WhatsApp), the system
//! frame comes back, so a window can always be moved and closed. macOS and Linux
//! keep their native frame.

use tauri::WebviewWindow;

/// Whether account windows draw their own strip on this system.
pub const ENABLED: bool = cfg!(target_os = "windows");

const PAGE_SCRIPT: &str = include_str!("../resources/titlebar.js");

/// Part of the account windows' initialization script.
pub fn page_script() -> &'static str {
    if ENABLED {
        PAGE_SCRIPT
    } else {
        ""
    }
}

fn update_script(title: &str, maximized: bool) -> String {
    let state = serde_json::json!({ "title": title, "maximized": maximized });
    format!("window.__whatsnowTitlebar&&window.__whatsnowTitlebar.update({state});")
}

/// Tell the strip the window's current title and state.
pub fn sync(window: &WebviewWindow) {
    if ENABLED {
        let _ = window.eval(update_script(
            &window.title().unwrap_or_default(),
            window.is_maximized().unwrap_or(false),
        ));
    }
}

/// Rename an account window, in the taskbar and in the strip.
pub fn set_title(window: &WebviewWindow, title: &str) {
    let _ = window.set_title(title);
    sync(window);
}

/// Keep the maximize button in step with the window, however it was maximized
/// (button, double-click, Windows key, dragging to the screen edge).
pub fn follow_window_state(window: &WebviewWindow) {
    if !ENABLED {
        return;
    }
    let strip = window.clone();
    let maximized = std::sync::atomic::AtomicBool::new(false);
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Resized(_)) {
            let now = strip.is_maximized().unwrap_or(false);
            if maximized.swap(now, std::sync::atomic::Ordering::AcqRel) != now {
                sync(&strip);
            }
        }
    });
}

/// After a page has loaded or failed: use the strip if the page has one, else
/// the system frame.
pub fn choose_frame(window: &WebviewWindow) {
    if !ENABLED {
        return;
    }
    let target = window.clone();
    let _ = window.eval_with_callback("!!window.__whatsnowTitlebar", move |present| {
        let _ = target.set_decorations(present.trim() != "true");
    });
    sync(window);
}

/// What the buttons may ask for.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
}

impl Action {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "minimize" => Some(Self::Minimize),
            "toggle_maximize" => Some(Self::ToggleMaximize),
            "close" => Some(Self::Close),
            _ => None,
        }
    }
}

/// Run one button. Close goes through the normal close request, so "keep running
/// in the tray" and "lock when hidden" behave as with the system button.
pub fn run(window: &WebviewWindow, action: &Action) -> tauri::Result<()> {
    match action {
        Action::Minimize => {
            // Settings has no taskbar button; give it one while it is minimized,
            // or it could not be brought back.
            if window.label() == "settings" {
                let _ = window.set_skip_taskbar(false);
            }
            window.minimize()
        }
        Action::ToggleMaximize if window.is_maximized()? => window.unmaximize(),
        Action::ToggleMaximize => window.maximize(),
        Action::Close => {
            // Only the Settings page asks for this, after saving its last edits.
            if window.label() == "settings" {
                crate::window::SETTINGS_MAY_CLOSE.store(true, std::sync::atomic::Ordering::Release);
            }
            window.close()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_buttons_are_accepted() {
        assert_eq!(Action::parse("minimize"), Some(Action::Minimize));
        assert_eq!(
            Action::parse("toggle_maximize"),
            Some(Action::ToggleMaximize)
        );
        assert_eq!(Action::parse("close"), Some(Action::Close));
        for other in ["", "Close", "destroy", "maximize"] {
            assert_eq!(Action::parse(other), None);
        }
    }

    #[test]
    fn a_title_cannot_break_out_of_the_script() {
        let script = update_script("WhatsNow — \"); alert(1); (\"", true);
        assert!(script.contains(r#"\"); alert(1); (\""#));
        assert!(script.contains(r#""maximized":true"#));
    }

    #[test]
    fn the_strip_only_mounts_on_whatsapp_and_leaves_room_for_the_page() {
        assert!(PAGE_SCRIPT.contains(r#"window.location.origin !== "https://web.whatsapp.com""#));
        assert!(PAGE_SCRIPT.contains("#app{top:32px!important;height:calc(100% - 32px)!important}"));
        assert!(PAGE_SCRIPT.contains(r#"invoke("window_control""#));
    }
}
