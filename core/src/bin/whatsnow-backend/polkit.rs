//! Unlocking with the system's own password prompt (polkit).

#[cfg(target_os = "linux")]
mod platform {
    use std::collections::HashMap;
    use zbus::blocking::Connection;
    use zbus_polkit::policykit1::{AuthorityProxyBlocking, CheckAuthorizationFlags, Subject};

    const ACTION: &str = "app.whatsnow.desktop.unlock";
    /// polkit refuses actions it does not know, so the policy file must be there.
    /// An AppImage cannot install it; `scripts/install-linux.sh` explains how.
    const POLICY: &str = "/usr/share/polkit-1/actions/app.whatsnow.desktop.policy";

    pub fn available() -> bool {
        std::path::Path::new(POLICY).exists()
            && Connection::system()
                .and_then(|c| AuthorityProxyBlocking::new(&c))
                .is_ok()
    }

    pub fn authenticate() -> Result<bool, String> {
        let check = || -> Result<bool, Box<dyn std::error::Error>> {
            let connection = Connection::system()?;
            let subject = Subject::new_for_owner(std::process::id(), None, None)?;
            let result = AuthorityProxyBlocking::new(&connection)?.check_authorization(
                &subject,
                ACTION,
                &HashMap::new(),
                CheckAuthorizationFlags::AllowUserInteraction.into(),
                "",
            )?;
            Ok(result.is_authorized)
        };
        check().map_err(|e| e.to_string())
    }
}

/// Lets the crate build and test on other systems; nothing there calls it.
#[cfg(not(target_os = "linux"))]
mod platform {
    pub fn available() -> bool {
        false
    }

    pub fn authenticate() -> Result<bool, String> {
        Ok(false)
    }
}

pub use platform::{authenticate, available};
