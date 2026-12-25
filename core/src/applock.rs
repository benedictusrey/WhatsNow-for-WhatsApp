use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Persisted app-lock configuration. Stored in its own `app-lock.json` (NOT in
/// settings.json) so the password hash never rides along with the general settings
/// blob and is never serialized to the frontend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppLockConfig {
    pub enabled: bool,
    /// Argon2id PHC string (salt embedded). `None` when the lock is disabled.
    pub password_phc: Option<String>,
    pub biometric_enabled: bool,
    pub lock_on_launch: bool,
    pub lock_on_hide: bool,
    /// Idle auto-lock threshold in seconds. 0 == off.
    pub idle_secs: u32,
}

impl Default for AppLockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            password_phc: None,
            biometric_enabled: false,
            lock_on_launch: true,
            lock_on_hide: false,
            idle_secs: 0,
        }
    }
}

impl AppLockConfig {
    /// The lock is only truly active when it is enabled AND a password exists. A
    /// bare `enabled` with no hash can never lock the user out.
    pub fn is_active(&self) -> bool {
        self.enabled && self.password_phc.is_some()
    }
}

const FILE: &str = "app-lock.json";

pub fn load_from(config: &Path) -> AppLockConfig {
    std::fs::read_to_string(config.join(FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_to(config: &Path, c: &AppLockConfig) -> std::io::Result<()> {
    crate::settings::save_json(config, FILE, c)
}

/// Hash a passcode into an Argon2id PHC string. `Argon2::default()` is Argon2id,
/// version 0x13, with OWASP-baseline parameters. The random salt is embedded in the
/// returned PHC string, so nothing else needs storing.
pub fn hash_password(password: &str) -> Result<String, String> {
    use argon2::password_hash::rand_core::OsRng;
    use argon2::password_hash::{PasswordHasher, SaltString};
    use argon2::Argon2;
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

/// Verify a passcode against a stored PHC string. Returns false on any parse/verify
/// error (never panics, never leaks which step failed).
pub fn verify_password(password: &str, phc: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    use argon2::Argon2;
    match PasswordHash::new(phc) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

fn check_new_password(new: &str, confirm: &str) -> Result<String, String> {
    if new != confirm {
        return Err("passwords do not match".into());
    }
    if new.chars().count() < 4 {
        return Err("password must be at least 4 characters".into());
    }
    hash_password(new)
}

fn check_current_password(c: &AppLockConfig, current: &str) -> Result<(), String> {
    let phc = c.password_phc.as_ref().ok_or("app lock is not enabled")?;
    if verify_password(current, phc) {
        Ok(())
    } else {
        Err("current password is incorrect".into())
    }
}

/// Turn the lock on by choosing its first password.
pub fn enable(config: &Path, new: &str, confirm: &str) -> Result<(), String> {
    let mut c = load_from(config);
    if c.is_active() {
        return Err("app lock is already enabled".into());
    }
    c.password_phc = Some(check_new_password(new, confirm)?);
    c.enabled = true;
    save_to(config, &c).map_err(|e| e.to_string())
}

pub fn change_password(
    config: &Path,
    current: &str,
    new: &str,
    confirm: &str,
) -> Result<(), String> {
    let mut c = load_from(config);
    check_current_password(&c, current)?;
    c.password_phc = Some(check_new_password(new, confirm)?);
    save_to(config, &c).map_err(|e| e.to_string())
}

/// Turn the lock off: no password, no biometric unlock, default triggers.
pub fn disable(config: &Path, current: &str) -> Result<(), String> {
    check_current_password(&load_from(config), current)?;
    save_to(config, &AppLockConfig::default()).map_err(|e| e.to_string())
}

const RESET_MARKER: &str = "reset-pending";

/// What a reset deletes, in order: every signed-in session first, the accounts
/// and the lock only afterwards. `local_data` holds the default account on
/// Windows (`EBWebView`), `data` holds it on Linux, and `data/profiles` holds the
/// other accounts. All three folders belong to WhatsNow alone.
fn reset_targets(config: &Path, data: &Path, local_data: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    (
        vec![data.join("profiles"), local_data.to_path_buf()],
        vec![
            config.join("accounts.json"),
            config.join("app-lock.json"),
            data.to_path_buf(),
            config.join(RESET_MARKER),
        ],
    )
}

fn remove_path(path: &Path) -> bool {
    let _ = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    !path.exists()
}

/// Delete everything a reset covers. Returns false, keeping the lock, when a
/// session could not be deleted: without it anyone could read those chats.
fn run_reset(config: &Path, data: &Path, local_data: &Path, attempts: u32) -> bool {
    let (sessions, rest) = reset_targets(config, data, local_data);
    for attempt in 0..attempts {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        if sessions.iter().all(|path| remove_path(path)) {
            for path in rest {
                remove_path(&path);
            }
            return true;
        }
    }
    false
}

/// Forgot-password reset, first half: record it. The engine holds every session
/// file open while WhatsNow runs, so the deletion happens at the next start.
pub fn request_reset_in(config: &Path) -> Result<(), String> {
    std::fs::write(config.join(RESET_MARKER), b"").map_err(|e| e.to_string())
}

/// Second half, before any page exists. Returns true while a requested reset is
/// still incomplete, so the app must start locked.
pub fn finish_reset_in(config: &Path, data: &Path, local_data: &Path) -> bool {
    if !config.join(RESET_MARKER).exists() {
        return false;
    }
    let done = run_reset(config, data, local_data, 20);
    crate::dlog::log(if done {
        "reset: all accounts signed out"
    } else {
        "reset: session files still in use, app stays locked"
    });
    !done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let c = AppLockConfig::default();
        assert!(!c.enabled);
        assert!(c.password_phc.is_none());
        assert!(!c.biometric_enabled);
        assert!(c.lock_on_launch);
        assert!(!c.lock_on_hide); // user decision: hide-to-tray lock ships OFF
        assert_eq!(c.idle_secs, 0);
    }

    #[test]
    fn is_active_requires_enabled_and_hash() {
        let mut c = AppLockConfig::default();
        assert!(!c.is_active());
        c.enabled = true;
        assert!(!c.is_active(), "enabled without a hash must not be active");
        c.password_phc = Some("x".into());
        assert!(c.is_active());
    }

    #[test]
    fn partial_json_fills_defaults() {
        let c: AppLockConfig = serde_json::from_str(r#"{"enabled": true}"#).unwrap();
        assert!(c.enabled);
        assert!(c.lock_on_launch);
        assert!(!c.lock_on_hide);
        assert_eq!(c.idle_secs, 0);
    }

    #[test]
    fn empty_json_is_all_defaults() {
        let c: AppLockConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(c, AppLockConfig::default());
    }

    #[test]
    fn roundtrip() {
        let c = AppLockConfig {
            enabled: true,
            idle_secs: 300,
            ..Default::default()
        };
        let json = serde_json::to_string(&c).unwrap();
        let back: AppLockConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn hash_then_verify_roundtrips() {
        let phc = hash_password("correct horse").unwrap();
        assert!(phc.starts_with("$argon2id$"), "must be Argon2id: {phc}");
        assert!(verify_password("correct horse", &phc));
    }

    #[test]
    fn wrong_password_fails() {
        let phc = hash_password("secret").unwrap();
        assert!(!verify_password("nope", &phc));
    }

    #[test]
    fn verify_rejects_garbage_phc() {
        assert!(!verify_password("anything", "not-a-phc-string"));
    }

    #[test]
    fn a_reset_signs_out_every_account_and_only_then_removes_the_lock() {
        let root = std::env::temp_dir().join(format!("whatsnow-reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Windows layout: settings and profiles in Roaming, the default account in Local.
        let (roaming, local) = (root.join("roaming"), root.join("local"));
        std::fs::create_dir_all(roaming.join("profiles/acct-1/EBWebView")).unwrap();
        std::fs::create_dir_all(local.join("EBWebView")).unwrap();
        std::fs::write(roaming.join("app-lock.json"), "{}").unwrap();
        std::fs::write(roaming.join(RESET_MARKER), "").unwrap();

        // A session file that is still open keeps the lock in place.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let held = std::fs::OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .share_mode(0)
                .open(local.join("EBWebView/Cookies"))
                .unwrap();
            assert!(!run_reset(&roaming, &roaming, &local, 1));
            assert!(roaming.join("app-lock.json").exists(), "still locked");
            assert!(roaming.join(RESET_MARKER).exists(), "tried again later");
            drop(held);
        }

        assert!(run_reset(&roaming, &roaming, &local, 1));
        assert!(!local.exists(), "default account signed out");
        assert!(!roaming.exists(), "other accounts and the lock are gone");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn passwords_are_checked_before_anything_is_saved() {
        let dir = std::env::temp_dir().join(format!("whatsnow-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(enable(&dir, "abcd", "abce").is_err());
        assert!(enable(&dir, "abc", "abc").is_err(), "too short");
        assert!(!load_from(&dir).is_active());

        enable(&dir, "abcd", "abcd").unwrap();
        assert!(enable(&dir, "other", "other").is_err(), "already on");
        assert!(change_password(&dir, "wrong", "efgh", "efgh").is_err());
        assert!(disable(&dir, "wrong").is_err());
        change_password(&dir, "abcd", "efgh", "efgh").unwrap();
        assert!(disable(&dir, "abcd").is_err(), "the old password is gone");
        disable(&dir, "efgh").unwrap();
        assert_eq!(load_from(&dir), AppLockConfig::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
