use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A single WhatsApp account.
///
/// `store_uuid` is `Some` only for non-default accounts (used on macOS >= 14 as the
/// `WKWebsiteDataStore` identifier). It is persisted so the identifier is stable
/// across launches. The `default` account keeps `None` so it uses the default
/// webview store (preserving the pre-multi-account login).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    /// The label the user typed (Add account / Rename). Empty means "not set":
    /// every surface then shows WhatsApp's own profile name (see `display_name`).
    /// A typed label is persisted until the account is removed.
    #[serde(default)]
    pub name: String,
    /// WhatsApp's own Profile > Name value, discovered read-only by the page bridge.
    /// It is the display name until the user types a label of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    pub order: u32,
    #[serde(default)]
    pub store_uuid: Option<[u8; 16]>,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
}

/// The persisted accounts file. `next_seq` is a monotonic counter so a removed-then
/// re-added account never reuses a stale id (and thus never collides with a stale
/// profile directory).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountsFile {
    pub accounts: Vec<Account>,
    pub next_seq: u32,
}

impl Default for AccountsFile {
    fn default() -> Self {
        Self {
            accounts: vec![Account {
                id: "default".to_string(),
                name: String::new(),
                profile_name: None,
                order: 0,
                store_uuid: None,
                notifications_enabled: true,
            }],
            next_seq: 1,
        }
    }
}

// ---------------------------------------------------------------------------
// Pure mutations (no I/O) — unit-tested.
// ---------------------------------------------------------------------------

/// Append a new account. Allocates `acct-{next_seq}`, bumps `next_seq`, places it
/// after the current highest `order`, and gives it a fresh persisted store UUID.
pub fn add(f: &mut AccountsFile, name: &str) -> Account {
    let id = format!("acct-{}", f.next_seq);
    f.next_seq += 1;
    let order = f
        .accounts
        .iter()
        .map(|a| a.order)
        .max()
        .map_or(0, |m| m + 1);
    let acct = Account {
        id,
        name: name.to_string(),
        profile_name: None,
        order,
        store_uuid: Some(gen_store_uuid()),
        notifications_enabled: true,
    };
    f.accounts.push(acct.clone());
    acct
}

/// Remove an account by id. Refuses to remove the last remaining account, and
/// errors if the id is unknown. Returns the removed account on success.
pub fn remove(f: &mut AccountsFile, id: &str) -> Result<Account, String> {
    if f.accounts.len() <= 1 {
        return Err("cannot remove the last account".into());
    }
    let Some(pos) = f.accounts.iter().position(|a| a.id == id) else {
        return Err(format!("unknown account: {id}"));
    };
    Ok(f.accounts.remove(pos))
}

/// Rename an account by id. Errors if the id is unknown.
pub fn rename(f: &mut AccountsFile, id: &str, name: &str) -> Result<(), String> {
    let Some(acct) = f.accounts.iter_mut().find(|a| a.id == id) else {
        return Err(format!("unknown account: {id}"));
    };
    acct.name = name.to_string();
    Ok(())
}

/// Store WhatsApp's own display name for the account. Returns whether it changed.
pub fn set_profile_name(
    f: &mut AccountsFile,
    id: &str,
    profile_name: &str,
) -> Result<bool, String> {
    let Some(account) = f.accounts.iter_mut().find(|account| account.id == id) else {
        return Err(format!("unknown account: {id}"));
    };
    if account.profile_name.as_deref() == Some(profile_name) {
        return Ok(false);
    }
    account.profile_name = Some(profile_name.to_string());
    Ok(true)
}

/// What every surface (tray menu, Settings, toasts, window title) calls an
/// account: the label the user typed, else WhatsApp's own profile name, else the
/// product name until the profile has been discovered. Pure and unit-tested.
pub fn display_name(account: &Account) -> &str {
    let label = account.name.trim();
    if !label.is_empty() {
        return label;
    }
    account
        .profile_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(FALLBACK_DISPLAY_NAME)
}

/// Shown only until WhatsApp's profile name has been read for the account.
pub const FALLBACK_DISPLAY_NAME: &str = "WhatsApp";

/// Older builds stored "WhatsApp" as the default account's label, which the user
/// never typed. Treat it as "no label" so the profile name can show. Returns
/// whether anything changed. Runs on load; the file is rewritten on the next save.
pub fn migrate_legacy_labels(f: &mut AccountsFile) -> bool {
    let mut changed = false;
    for account in &mut f.accounts {
        if account.id == "default" && account.name == FALLBACK_DISPLAY_NAME {
            account.name.clear();
            changed = true;
        }
    }
    changed
}

pub fn set_notifications_enabled(
    f: &mut AccountsFile,
    id: &str,
    enabled: bool,
) -> Result<(), String> {
    let Some(account) = f.accounts.iter_mut().find(|account| account.id == id) else {
        return Err(format!("unknown account: {id}"));
    };
    account.notifications_enabled = enabled;
    Ok(())
}

/// Sum of unread across all accounts.
pub fn aggregate_unread(map: &HashMap<String, u32>) -> u32 {
    map.values().copied().sum()
}

const fn default_true() -> bool {
    true
}

// ---------------------------------------------------------------------------
// Label / path helpers.
// ---------------------------------------------------------------------------

/// Window label for an account (e.g. `wa-default`).
pub fn window_label(id: &str) -> String {
    format!("wa-{id}")
}

/// Label of the single reusable content popup (family links other than calls).
pub const CONTENT_POPUP_LABEL: &str = "wa-content";

/// True only for real account windows. Call stages (`wa-call-N`) and the content
/// popup share the `wa-` prefix but are not accounts: they must not count as a
/// focused chat, appear in the unread map, or receive account-level settings.
pub fn is_account_label(label: &str) -> bool {
    label.starts_with("wa-") && !label.starts_with("wa-call-") && label != CONTENT_POPUP_LABEL
}

/// Extract the account id from a window label, or `None` if not an account label.
pub fn id_from_label(label: &str) -> Option<&str> {
    if is_account_label(label) {
        label.strip_prefix("wa-")
    } else {
        None
    }
}

/// Suffix of the marker file that says "this profile must be deleted".
const DELETE_MARKER: &str = ".delete";

/// Record that a stored session must be deleted at the next start.
pub fn mark_profile_deleted(profiles: &Path, id: &str) {
    let marked = std::fs::create_dir_all(profiles)
        .and_then(|()| std::fs::write(profiles.join(format!("{id}{DELETE_MARKER}")), b""));
    if let Err(error) = marked {
        crate::dlog::log(&format!("account removal could not be recorded: {error}"));
    }
}

/// Delete the stored session of a removed account. The engine keeps its files
/// open for a while after the window closes, so a marker is written first:
/// whatever cannot be deleted now is deleted at the next start, before any page
/// exists (see `finish_deletions_in`).
pub fn delete_profile_in(profiles: PathBuf, id: &str) {
    mark_profile_deleted(&profiles, id);
    if id == "default" {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if purge_marked_profiles(&profiles, None) == 0 {
                return;
            }
        }
        crate::dlog::log("account removal: files still in use, finishing at the next start");
    });
}

/// Finish account removals from the previous run. Call before building windows.
pub fn finish_deletions_in(profiles: &Path, default_store: &[PathBuf]) {
    purge_marked_profiles(profiles, Some(default_store));
}

/// Where the default account's session lives: WebView2 keeps it in one folder,
/// WebKitGTK spreads it over the data folder, beside the other accounts.
pub fn default_store(data: &Path, webview2: bool) -> Vec<PathBuf> {
    if webview2 {
        return vec![data.join("EBWebView")];
    }
    std::fs::read_dir(data)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.file_name().is_some_and(|name| name != "profiles"))
        .collect()
}

/// Delete every profile that carries a marker, and only those: an unmarked
/// folder is a signed-in account, even when accounts.json is missing. Returns how
/// many are still waiting. `default_store` is where the default account lives.
fn purge_marked_profiles(profiles: &Path, default_store: Option<&[PathBuf]>) -> usize {
    let mut waiting = 0;
    for entry in std::fs::read_dir(profiles).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_suffix(DELETE_MARKER)) else {
            continue;
        };
        let targets = match (id, default_store) {
            ("default", Some(store)) => store.to_vec(),
            ("default", None) => {
                waiting += 1;
                continue;
            }
            _ => vec![profiles.join(id)],
        };
        for target in &targets {
            let _ = std::fs::remove_dir_all(target).or_else(|_| std::fs::remove_file(target));
        }
        if targets.iter().any(|target| target.exists()) {
            waiting += 1;
        } else {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    waiting
}

// ---------------------------------------------------------------------------
// Persistence (mirrors settings.rs).
// ---------------------------------------------------------------------------

const FILE: &str = "accounts.json";

pub fn load_from(config: &Path) -> AccountsFile {
    let mut file: AccountsFile = std::fs::read_to_string(config.join(FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    migrate_legacy_labels(&mut file);
    file
}

pub fn save_to(config: &Path, f: &AccountsFile) -> std::io::Result<()> {
    crate::settings::save_json(config, FILE, f)
}

// ---------------------------------------------------------------------------
// Store UUID generation (macOS data_store_identifier).
// ---------------------------------------------------------------------------

/// Generate a non-nil RFC-4122 v4-shaped 16-byte identifier.
///
/// macOS's `WKWebsiteDataStore.dataStoreForIdentifier:` raises
/// `NSInvalidArgumentException` on the all-zeros UUID and wry does not guard it,
/// so this must never return `[0; 16]`. We use the current `SystemTime` nanos
/// XORed with a process-local monotonic counter — NOT `DefaultHasher`, which is
/// both nil-prone and hash-unstable across Rust versions.
pub fn gen_store_uuid() -> [u8; 16] {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);

    let hi = nanos.rotate_left(17) ^ counter.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let lo = counter
        .rotate_left(31)
        .wrapping_add(nanos.wrapping_mul(0xD6E8_FEB8_6659_FD93));

    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&hi.to_le_bytes());
    b[8..].copy_from_slice(&lo.to_le_bytes());

    // RFC-4122 v4 bits.
    b[6] = (b[6] & 0x0F) | 0x40;
    b[8] = (b[8] & 0x3F) | 0x80;

    // The version/variant bits above already guarantee non-nil (b[6] >= 0x40),
    // but guard explicitly in case this is ever refactored.
    if b == [0u8; 16] {
        b[0] = 1;
    }
    debug_assert!(b != [0u8; 16]);
    b
}

pub fn validate_account_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("account name cannot be empty".into());
    }
    if trimmed.chars().count() > 60 {
        return Err("account name must be 60 characters or fewer".into());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("account name cannot contain control characters".into());
    }
    Ok(trimmed)
}

/// Rename accepts an empty value: it clears the typed label so the account shows
/// WhatsApp's own profile name again. Every other rule matches a new account name.
pub fn validate_account_label(name: &str) -> Result<&str, String> {
    if name.trim().is_empty() {
        return Ok("");
    }
    validate_account_name(name)
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountView {
    pub id: String,
    /// The label the user typed; empty when none is set.
    pub name: String,
    /// What to show: the label, else WhatsApp's profile name (`accounts::display_name`).
    pub display_name: String,
    pub order: u32,
    pub unread: u32,
    pub open: bool,
    pub notifications_enabled: bool,
}

impl AccountView {
    pub fn new(account: &Account, unread: u32, open: bool) -> Self {
        Self {
            id: account.id.clone(),
            name: account.name.clone(),
            display_name: display_name(account).to_string(),
            order: account.order,
            unread,
            open,
            notifications_enabled: account.notifications_enabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_marked_profiles_are_deleted() {
        let root = std::env::temp_dir().join(format!("whatsnow-purge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let profiles = root.join("profiles");
        let store = root.join("EBWebView");
        for dir in ["acct-1", "acct-2"] {
            std::fs::create_dir_all(profiles.join(dir).join("EBWebView")).unwrap();
        }
        std::fs::create_dir_all(&store).unwrap();
        let stores = default_store(&root, true);

        assert_eq!(purge_marked_profiles(&profiles, Some(&stores)), 0);
        assert!(profiles.join("acct-1").exists(), "nothing was marked");

        std::fs::write(profiles.join("acct-1.delete"), b"").unwrap();
        assert_eq!(purge_marked_profiles(&profiles, Some(&stores)), 0);
        assert!(!profiles.join("acct-1").exists());
        assert!(!profiles.join("acct-1.delete").exists());
        assert!(profiles.join("acct-2").exists(), "other accounts stay");
        assert!(store.exists(), "the default account stays");

        std::fs::write(profiles.join("default.delete"), b"").unwrap();
        assert_eq!(
            purge_marked_profiles(&profiles, None),
            1,
            "waits for a start"
        );
        assert_eq!(purge_marked_profiles(&profiles, Some(&stores)), 0);
        assert!(!store.exists());

        // WebKitGTK: folders and files beside "profiles" are the default session.
        std::fs::create_dir_all(root.join("storage")).unwrap();
        std::fs::write(root.join("cookies"), b"x").unwrap();
        std::fs::write(profiles.join("default.delete"), b"").unwrap();
        let stores = default_store(&root, false);
        assert_eq!(purge_marked_profiles(&profiles, Some(&stores)), 0);
        assert!(!root.join("storage").exists() && !root.join("cookies").exists());
        assert!(profiles.join("acct-2").exists(), "other accounts stay");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn default_file_has_single_default_account() {
        let f = AccountsFile::default();
        assert_eq!(f.accounts.len(), 1);
        let a = &f.accounts[0];
        assert_eq!(a.id, "default");
        assert_eq!(a.name, "", "no typed label by default");
        assert_eq!(a.profile_name, None);
        assert_eq!(a.order, 0);
        assert_eq!(a.store_uuid, None);
        assert!(a.notifications_enabled);
        assert_eq!(f.next_seq, 1);
    }

    #[test]
    fn add_increments_seq_and_order() {
        let mut f = AccountsFile::default();
        let a = add(&mut f, "Work");
        assert_eq!(a.id, "acct-1");
        assert_eq!(a.name, "Work");
        assert_eq!(a.profile_name, None);
        assert_eq!(a.order, 1);
        assert_eq!(f.next_seq, 2);

        let b = add(&mut f, "Personal");
        assert_eq!(b.id, "acct-2");
        assert_eq!(b.order, 2);
        assert_eq!(f.next_seq, 3);
        assert_eq!(f.accounts.len(), 3);
    }

    #[test]
    fn added_account_has_non_nil_store_uuid() {
        let mut f = AccountsFile::default();
        let a = add(&mut f, "Work");
        let uuid = a.store_uuid.expect("non-default account has a store_uuid");
        assert_ne!(uuid, [0u8; 16]);
    }

    #[test]
    fn gen_store_uuid_is_non_nil_and_v4_shaped() {
        let b = gen_store_uuid();
        assert_ne!(b, [0u8; 16]);
        assert_eq!(b[6] & 0xF0, 0x40, "version nibble must be 4");
        assert_eq!(b[8] & 0xC0, 0x80, "variant bits must be 10xxxxxx");
    }

    #[test]
    fn gen_store_uuid_differs_across_calls() {
        let a = gen_store_uuid();
        let b = gen_store_uuid();
        assert_ne!(a, b);
    }

    #[test]
    fn remove_works_and_preserves_others() {
        let mut f = AccountsFile::default();
        let a = add(&mut f, "Work");
        let _b = add(&mut f, "Personal");
        let removed = remove(&mut f, &a.id).unwrap();
        assert_eq!(removed.id, a.id);
        assert_eq!(f.accounts.len(), 2);
        assert!(f.accounts.iter().any(|x| x.id == "default"));
        assert!(f.accounts.iter().any(|x| x.id == "acct-2"));
        assert!(!f.accounts.iter().any(|x| x.id == "acct-1"));
    }

    #[test]
    fn cannot_remove_last_account() {
        let mut f = AccountsFile::default();
        let err = remove(&mut f, "default").unwrap_err();
        assert!(err.contains("last account"));
        assert_eq!(f.accounts.len(), 1);
    }

    #[test]
    fn remove_unknown_id_is_err() {
        let mut f = AccountsFile::default();
        add(&mut f, "Work");
        let err = remove(&mut f, "nope").unwrap_err();
        assert!(err.contains("unknown account"));
        assert_eq!(f.accounts.len(), 2);
    }

    #[test]
    fn rename_updates_name() {
        let mut f = AccountsFile::default();
        rename(&mut f, "default", "Primary").unwrap();
        assert_eq!(f.accounts[0].name, "Primary");
    }

    #[test]
    fn rename_unknown_id_is_err() {
        let mut f = AccountsFile::default();
        let err = rename(&mut f, "nope", "x").unwrap_err();
        assert!(err.contains("unknown account"));
    }

    #[test]
    fn display_name_prefers_typed_label_then_profile_then_fallback() {
        let mut f = AccountsFile::default();
        assert_eq!(
            display_name(&f.accounts[0]),
            "WhatsApp",
            "fallback until known"
        );
        assert!(set_profile_name(&mut f, "default", "Ben").unwrap());
        assert_eq!(
            f.accounts[0].name, "",
            "the profile name is never stored as a label"
        );
        assert_eq!(display_name(&f.accounts[0]), "Ben");
        assert!(!set_profile_name(&mut f, "default", "Ben").unwrap());

        rename(&mut f, "default", "Work").unwrap();
        assert_eq!(display_name(&f.accounts[0]), "Work", "typed label wins");
        set_profile_name(&mut f, "default", "Benedictus").unwrap();
        assert_eq!(
            display_name(&f.accounts[0]),
            "Work",
            "profile updates keep the label"
        );

        rename(&mut f, "default", "").unwrap();
        assert_eq!(
            display_name(&f.accounts[0]),
            "Benedictus",
            "clearing the label restores the profile name"
        );
        rename(&mut f, "default", "   ").unwrap();
        assert_eq!(
            display_name(&f.accounts[0]),
            "Benedictus",
            "blank is not a label"
        );
    }

    #[test]
    fn legacy_whatsapp_placeholder_on_the_default_account_is_migrated() {
        let mut f: AccountsFile = serde_json::from_str(
            r#"{"accounts":[{"id":"default","name":"WhatsApp","profile_name":"Ben","order":0},
                            {"id":"acct-1","name":"WhatsApp","order":1}],"next_seq":2}"#,
        )
        .unwrap();
        assert!(migrate_legacy_labels(&mut f));
        assert_eq!(f.accounts[0].name, "");
        assert_eq!(display_name(&f.accounts[0]), "Ben");
        assert_eq!(
            f.accounts[1].name, "WhatsApp",
            "a label typed on an added account is never touched"
        );
        assert!(!migrate_legacy_labels(&mut f), "idempotent");

        let mut typed: AccountsFile = serde_json::from_str(
            r#"{"accounts":[{"id":"default","name":"Primary","order":0}],"next_seq":1}"#,
        )
        .unwrap();
        assert!(!migrate_legacy_labels(&mut typed));
        assert_eq!(typed.accounts[0].name, "Primary");
    }

    #[test]
    fn a_missing_name_field_means_no_label() {
        let f: AccountsFile =
            serde_json::from_str(r#"{"accounts":[{"id":"default","order":0}],"next_seq":1}"#)
                .unwrap();
        assert_eq!(f.accounts[0].name, "");
    }

    #[test]
    fn account_notifications_can_be_muted_and_unmuted() {
        let mut f = AccountsFile::default();
        set_notifications_enabled(&mut f, "default", false).unwrap();
        assert!(!f.accounts[0].notifications_enabled);
        set_notifications_enabled(&mut f, "default", true).unwrap();
        assert!(f.accounts[0].notifications_enabled);
    }

    #[test]
    fn json_roundtrip() {
        let mut f = AccountsFile::default();
        add(&mut f, "Work");
        add(&mut f, "Personal");
        let json = serde_json::to_string(&f).unwrap();
        let back: AccountsFile = serde_json::from_str(&json).unwrap();
        assert_eq!(f, back);
    }

    #[test]
    fn partial_json_fills_defaults() {
        // Account without store_uuid (serde default = None) inside a custom file.
        let f: AccountsFile = serde_json::from_str(
            r#"{"accounts":[{"id":"default","name":"WhatsApp","order":0}],"next_seq":5}"#,
        )
        .unwrap();
        assert_eq!(f.accounts.len(), 1);
        assert_eq!(f.accounts[0].store_uuid, None);
        assert_eq!(f.accounts[0].profile_name, None);
        assert!(f.accounts[0].notifications_enabled);
        assert_eq!(f.next_seq, 5);
    }

    #[test]
    fn empty_json_gives_default() {
        let f: AccountsFile = serde_json::from_str("{}").unwrap();
        assert_eq!(f, AccountsFile::default());
    }

    #[test]
    fn default_account_store_uuid_is_none_after_roundtrip() {
        let f = AccountsFile::default();
        let json = serde_json::to_string(&f).unwrap();
        let back: AccountsFile = serde_json::from_str(&json).unwrap();
        assert_eq!(back.accounts[0].store_uuid, None);
    }

    #[test]
    fn window_label_format() {
        assert_eq!(window_label("default"), "wa-default");
        assert_eq!(window_label("acct-2"), "wa-acct-2");
    }

    #[test]
    fn id_from_label_round_trips() {
        assert_eq!(id_from_label("wa-default"), Some("default"));
        assert_eq!(id_from_label("wa-acct-2"), Some("acct-2"));
        assert_eq!(id_from_label("settings"), None);
        for id in ["default", "acct-7"] {
            assert_eq!(id_from_label(&window_label(id)), Some(id));
        }
    }

    #[test]
    fn only_real_account_windows_are_account_labels() {
        assert!(is_account_label("wa-default"));
        assert!(is_account_label("wa-acct-3"));
        assert!(!is_account_label("wa-call-1"));
        assert!(!is_account_label("wa-call-12"));
        assert!(!is_account_label(CONTENT_POPUP_LABEL));
        assert!(!is_account_label("settings"));
        assert!(!is_account_label("lock"));
        assert_eq!(id_from_label("wa-call-1"), None);
        assert_eq!(id_from_label("wa-content"), None);
    }

    #[test]
    fn aggregate_unread_sums_all() {
        let mut m = HashMap::new();
        m.insert("default".to_string(), 3);
        m.insert("acct-1".to_string(), 4);
        m.insert("acct-2".to_string(), 0);
        assert_eq!(aggregate_unread(&m), 7);
    }

    #[test]
    fn aggregate_unread_zero_when_all_clear() {
        let mut m = HashMap::new();
        m.insert("default".to_string(), 0);
        m.insert("acct-1".to_string(), 0);
        assert_eq!(aggregate_unread(&m), 0);
        assert_eq!(aggregate_unread(&HashMap::new()), 0);
    }

    #[test]
    fn account_name_validation_rejects_unsafe_menu_labels() {
        assert!(validate_account_name("   ").is_err());
        assert!(validate_account_name("Work\nInjected").is_err());
        assert!(validate_account_name(&"x".repeat(61)).is_err());
        assert_eq!(validate_account_name("  Work  ").unwrap(), "Work");
        assert_eq!(
            validate_account_label("   ").unwrap(),
            "",
            "rename may clear the label"
        );
        assert_eq!(validate_account_label("").unwrap(), "");
        assert_eq!(validate_account_label(" Work ").unwrap(), "Work");
        assert!(validate_account_label("Work\nInjected").is_err());
    }
}
