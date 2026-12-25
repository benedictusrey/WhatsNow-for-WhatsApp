//! The tray menu, the same on every system.

use crate::accounts::{self, Account};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item { id: String, label: String },
    Separator,
}

fn item(id: impl Into<String>, label: impl Into<String>) -> Entry {
    Entry::Item {
        id: id.into(),
        label: label.into(),
    }
}

/// Text for one account: its display name, the unread count when there is one,
/// and a muted marker.
fn account_label(account: &Account, unread: u32) -> String {
    let name = accounts::display_name(account);
    let mut label = if unread > 0 {
        format!("{name} ({unread})")
    } else {
        name.to_string()
    };
    if !account.notifications_enabled {
        label.push_str(" · muted");
    }
    label
}

/// One `acct:<id>` item per account, then the app actions.
pub fn tray_menu(
    accounts: &[Account],
    unread: &HashMap<String, u32>,
    focus_active: bool,
    lock_active: bool,
) -> Vec<Entry> {
    let mut sorted: Vec<&Account> = accounts.iter().collect();
    sorted.sort_by_key(|a| a.order);
    let mut menu: Vec<Entry> = sorted
        .into_iter()
        .map(|a| {
            let count = unread.get(&a.id).copied().unwrap_or(0);
            item(format!("acct:{}", a.id), account_label(a, count))
        })
        .collect();
    menu.extend([
        Entry::Separator,
        item("accounts", "Accounts\u{2026}"),
        item("settings", "Settings"),
        item("reload", "Reload"),
        Entry::Separator,
    ]);
    if focus_active {
        menu.push(item("focus:off", "Resume notifications"));
    } else {
        menu.push(item("focus:30", "Focus for 30 minutes"));
        menu.push(item("focus:60", "Focus for 1 hour"));
    }
    if lock_active {
        menu.push(item("lock", "Lock now"));
    }
    menu.push(item("quit", "Quit"));
    menu
}

pub fn tray_tooltip(unread: u32) -> String {
    if unread == 0 {
        "WhatsNow".into()
    } else {
        format!("{unread} unread — WhatsNow")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_label_shows_the_profile_name_not_the_product_name() {
        let mut file = accounts::AccountsFile::default();
        assert_eq!(account_label(&file.accounts[0], 0), "WhatsApp");
        accounts::set_profile_name(&mut file, "default", "Ben").unwrap();
        assert_eq!(account_label(&file.accounts[0], 0), "Ben");
        assert_eq!(account_label(&file.accounts[0], 14), "Ben (14)");
        accounts::rename(&mut file, "default", "Work").unwrap();
        assert_eq!(account_label(&file.accounts[0], 3), "Work (3)");
        file.accounts[0].notifications_enabled = false;
        assert_eq!(account_label(&file.accounts[0], 0), "Work · muted");
    }

    #[test]
    fn the_menu_follows_focus_and_lock() {
        let accounts = accounts::AccountsFile::default().accounts;
        let ids = |focus, lock| {
            tray_menu(&accounts, &HashMap::new(), focus, lock)
                .into_iter()
                .filter_map(|entry| match entry {
                    Entry::Item { id, .. } => Some(id),
                    Entry::Separator => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            ids(false, false),
            "acct:default accounts settings reload focus:30 focus:60 quit"
        );
        assert_eq!(
            ids(true, true),
            "acct:default accounts settings reload focus:off lock quit"
        );
    }

    #[test]
    fn the_tooltip_counts_unread_chats() {
        assert_eq!(tray_tooltip(0), "WhatsNow");
        assert_eq!(tray_tooltip(3), "3 unread — WhatsNow");
    }
}
