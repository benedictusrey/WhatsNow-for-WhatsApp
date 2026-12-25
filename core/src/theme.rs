//! Theme colours and the scripts that prepare the Settings pages.

use crate::settings::AppTheme;

pub type Rgb = (u8, u8, u8);

/// Colour shown by an account window before WhatsApp paints (and behind it while
/// resizing). WebView2's default is white, which flashed on every launch in the
/// dark themes. Official Dark/Light use WhatsApp's own base colours; personality
/// themes use their palette (the same values the Settings window starts with).
pub fn account_window_background(theme: AppTheme) -> Rgb {
    match theme {
        AppTheme::System | AppTheme::Dark => (0x0b, 0x14, 0x1a),
        AppTheme::Light => (0xff, 0xff, 0xff),
        other => settings_window_background(other),
    }
}

pub fn settings_window_background(theme: AppTheme) -> Rgb {
    match theme {
        AppTheme::Light => (0xed, 0xf4, 0xf1),
        AppTheme::System | AppTheme::Dark => (0x0b, 0x12, 0x10),
        AppTheme::Midnight => (0x06, 0x10, 0x1d),
        AppTheme::Forest => (0x06, 0x13, 0x0e),
        AppTheme::Graphite => (0x0d, 0x10, 0x13),
        AppTheme::Ocean => (0x06, 0x15, 0x1b),
        AppTheme::Blush => (0xff, 0xf2, 0xf4),
        AppTheme::Lavender => (0xf5, 0xf1, 0xfc),
        AppTheme::Candy => (0xff, 0xf3, 0xf9),
        AppTheme::Aurora => (0xf7, 0xf3, 0xfb),
    }
}

pub fn settings_theme_bootstrap(theme: AppTheme) -> String {
    let choice = serde_json::to_string(&theme).expect("serialize settings theme");
    format!(
        r#"(() => {{
  const choice = {choice};
  const apply = () => {{
    const root = document.documentElement;
    if (!root) return;
    const resolved = choice === "system" ? "dark" : choice;
    root.dataset.theme = resolved;
    root.dataset.themeChoice = choice;
  }};
  apply();
  document.addEventListener("readystatechange", apply, {{ once: true }});
}})();"#
    )
}

// The Settings page's About card and footer show the app version. It is
// injected here from the compiled package version so the displayed version
// can never drift from the binary again (the hardcoded 2.0.1 label was the
// last stale remnant after the 2.5.0 bump). The script fills every element
// marked with data-version-ref; the HTML ships with a neutral placeholder.
pub fn settings_version_bootstrap(version: &str) -> String {
    let version = serde_json::to_string(version).expect("serialize settings version");
    format!(
        r#"(() => {{
  const version = {version};
  const apply = () => {{
    const refs = document.querySelectorAll("[data-version-ref]");
    for (const el of refs) {{
      // Update only text nodes; replacing the container would erase author links.
      for (const node of el.childNodes) {{
        if (node.nodeType === Node.TEXT_NODE) {{
          node.nodeValue = node.nodeValue.replace(/WhatsNow [0-9.]+/, "WhatsNow " + version);
        }}
      }}
    }}
  }};
  apply();
  document.addEventListener("readystatechange", apply, {{ once: true }});
}})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_window_starts_with_the_saved_palette() {
        assert_eq!(
            settings_window_background(AppTheme::Midnight),
            (0x06, 0x10, 0x1d)
        );
        assert!(settings_theme_bootstrap(AppTheme::Candy).contains(r#"const choice = "candy";"#));
        assert_eq!(
            settings_window_background(AppTheme::Aurora),
            (0xf7, 0xf3, 0xfb)
        );
    }

    #[test]
    fn settings_window_injects_the_compiled_version_into_the_about_dialog() {
        // The About card/footer version comes from the compiled package, never
        // from a hardcoded label (the stale 2.0.1 text was the last remnant of
        // the 2.5.0 bump). The injected script must target the data-version-ref
        // elements and rewrite the WhatsNow X.Y.Z token with the real version.
        let script = settings_version_bootstrap("2.6.0");
        assert!(
            script.contains(r#"querySelectorAll("[data-version-ref]")"#),
            "version bootstrap addresses the data-version-ref elements"
        );
        assert!(
            script.contains(r#"WhatsNow " + version"#),
            "version bootstrap rewrites the WhatsNow version token"
        );
        assert!(
            script.contains(r#"const version = "2.6.0";"#),
            "the compiled version reaches the settings page script as a JS string literal"
        );
        // The static HTML must not carry a hardcoded version anymore.
        let html = include_str!("../../settings-ui/index.html");
        assert!(
            html.contains("data-version-ref"),
            "settings HTML marks version slots with data-version-ref"
        );
        assert!(
            !html.contains("WhatsNow 2.0.1") && !html.contains("?v=2.0.1"),
            "no hardcoded 2.0.1 remains in the settings page"
        );
        assert!(
            html.contains(&format!("?v={}", env!("CARGO_PKG_VERSION"))),
            "settings assets cache-bust on the compiled version"
        );
    }
}
