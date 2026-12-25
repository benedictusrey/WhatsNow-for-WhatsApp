//! Linux desktop integration that needs no window: start at sign-in, and which
//! shortcuts Electron can register.

use std::io;
use std::path::Path;

/// Same file name as the earlier Tauri builds, so an old entry is replaced.
const AUTOSTART_FILE: &str = "WhatsNow.desktop";

fn autostart_entry(command: &[String]) -> String {
    let command: Vec<String> = command.iter().map(|part| quote(part)).collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=WhatsNow\nComment=Starts WhatsNow in the tray\n\
         Exec={} --minimized\nTerminal=false\n",
        command.join(" ")
    )
}

fn quote(part: &str) -> String {
    // Desktop Entry quoting: inside double quotes, escape these four; the string
    // value itself doubles backslashes again, and % starts a field code.
    let mut quoted = String::new();
    for c in part.chars() {
        match c {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    format!("\"{quoted}\"")
}

/// Write or remove the autostart entry. Rewritten on every start, so a moved
/// AppImage keeps working.
pub fn set_autostart(folder: &Path, command: &[String], enabled: bool) -> io::Result<()> {
    let file = folder.join(AUTOSTART_FILE);
    if enabled {
        std::fs::create_dir_all(folder)?;
        return std::fs::write(file, autostart_entry(command));
    }
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Refuse a shortcut Electron cannot register, before it replaces a working one.
pub fn validate_shortcut(keys: &str) -> Result<(), String> {
    const MODIFIERS: [&str; 11] = [
        "cmdorctrl",
        "commandorcontrol",
        "ctrl",
        "control",
        "alt",
        "option",
        "shift",
        "super",
        "meta",
        "cmd",
        "command",
    ];
    const KEYS: [&str; 5] = ["up", "down", "left", "right", "space"];
    let parts: Vec<String> = keys.split('+').map(|p| p.trim().to_lowercase()).collect();
    let (key, modifiers) = parts.split_last().expect("split yields at least one part");
    let function_key = key
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    let letter = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric());
    let known = function_key || ((letter || KEYS.contains(&key.as_str())) && !modifiers.is_empty());
    if known && modifiers.iter().all(|m| MODIFIERS.contains(&m.as_str())) {
        Ok(())
    } else {
        Err(format!("\"{keys}\" is not a valid shortcut"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_from_the_settings_page_are_accepted() {
        for good in [
            "Ctrl+Alt+W",
            "CmdOrCtrl+Shift+9",
            "Super+Up",
            "F8",
            "Alt+Space",
        ] {
            assert!(validate_shortcut(good).is_ok(), "{good}");
        }
        for bad in ["Ctrl+Banana", "W", "", "Ctrl+", "Hyper+W", "F25", "Ctrl+é"] {
            assert!(validate_shortcut(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn autostart_is_written_quoted_and_removed() {
        let entry = autostart_entry(&["/home/a b/100%/$x/W.AppImage".into(), "--flag".into()]);
        assert!(
            entry.contains("Exec=\"/home/a b/100%%/\\\\$x/W.AppImage\" \"--flag\" --minimized\n")
        );

        let folder = std::env::temp_dir().join(format!("whatsnow-start-{}", std::process::id()));
        set_autostart(&folder, &["/x".into()], true).unwrap();
        assert!(folder.join(AUTOSTART_FILE).exists());
        set_autostart(&folder, &[], false).unwrap();
        set_autostart(&folder, &[], false).unwrap();
        assert!(!folder.join(AUTOSTART_FILE).exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
