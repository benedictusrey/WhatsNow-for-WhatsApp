//! What a notification says and which chat it belongs to.

use crate::accounts::{self, AccountsFile};
use crate::settings::{self, Settings};

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRoute {
    pub chat_title: String,
    pub chat_id: String,
    pub message_id: String,
    pub message_text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct NotificationContent {
    pub title: String,
    pub body: String,
}

pub fn notification_content(
    app_name: &str,
    account_name: &str,
    multiple_accounts: bool,
    show_preview: bool,
    page_title: &str,
    page_body: &str,
) -> NotificationContent {
    if !show_preview {
        return NotificationContent {
            title: if multiple_accounts {
                format!("{app_name} — {account_name}")
            } else {
                app_name.to_string()
            },
            body: "You have a new WhatsApp message.".to_string(),
        };
    }

    NotificationContent {
        title: if multiple_accounts {
            format!("{account_name}: {page_title}")
        } else {
            page_title.to_string()
        },
        body: page_body.to_string(),
    }
}

/// What to show for a message, or `None` when notifications are off, paused by
/// Focus mode, muted for this account, or pointless because a chat window is in
/// use. With previews off, the route loses its message content too.
pub fn message_for(
    settings: &Settings,
    accounts: &AccountsFile,
    account_id: &str,
    chat_in_use: bool,
    title: String,
    body: String,
    route: Option<NotificationRoute>,
) -> Option<(NotificationContent, NotificationRoute)> {
    if chat_in_use || !settings::notifications_allowed_at(settings, settings::now_epoch_secs()) {
        return None;
    }
    let account = accounts.accounts.iter().find(|a| a.id == account_id)?;
    if !account.notifications_enabled {
        return None;
    }
    let content = notification_content(
        "WhatsNow",
        accounts::display_name(account),
        accounts.accounts.len() > 1,
        settings.notification_previews,
        &title,
        &body,
    );
    // With previews off no message content may leave this function: on Windows
    // the route even ends up on a command line.
    let route = if settings.notification_previews {
        route.unwrap_or_else(|| NotificationRoute {
            chat_title: title,
            message_text: body,
            ..Default::default()
        })
    } else {
        NotificationRoute::default()
    };
    Some((content, route))
}

/// The key that identifies a chat for grouping/clearing: the chat id (jid) when
/// the page supplied one, else its title. Empty when previews are hidden.
pub fn chat_key_for(route: &NotificationRoute) -> String {
    if route.chat_id.is_empty() {
        route.chat_title.clone()
    } else {
        route.chat_id.clone()
    }
}

/// The page script that opens the chat of a clicked notification and then asks
/// for its window.
pub fn open_target_script(account_id: &str, route: &NotificationRoute) -> String {
    let route_json = serde_json::to_string(route).expect("serialize route");
    let account_id_json = serde_json::to_string(account_id).expect("serialize account id");
    format!(
        "Promise.resolve(window.__whatsnowOpenNotificationTarget ? \
         window.__whatsnowOpenNotificationTarget({route_json}) : false)\
         .catch(function(){{return false;}})\
         .then(function(){{var inv=(window.__TAURI__&&window.__TAURI__.core&&\
         window.__TAURI__.core.invoke)||(window.__TAURI_INTERNALS__&&\
         window.__TAURI_INTERNALS__.invoke);return inv?inv(\
         \"activate_notification_window\",{{accountId:{account_id_json}}}):false;}});"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_preview_never_contains_message_content() {
        let content = notification_content(
            "WhatsNow",
            "Work",
            true,
            false,
            "Confidential sender",
            "Confidential message",
        );
        assert_eq!(content.title, "WhatsNow — Work");
        assert_eq!(content.body, "You have a new WhatsApp message.");
        assert!(!content.title.contains("Confidential"));
        assert!(!content.body.contains("Confidential"));
    }

    #[test]
    fn rich_notification_is_attributed_for_multiple_accounts() {
        let content = notification_content("WhatsNow", "Work", true, true, "Alice", "Hello");
        assert_eq!(content.title, "Work: Alice");
        assert_eq!(content.body, "Hello");
    }

    #[test]
    fn messages_follow_the_notification_settings() {
        let mut settings = Settings::default();
        let mut accounts = AccountsFile::default();
        let send = |settings: &Settings, accounts: &AccountsFile, in_use| {
            message_for(
                settings,
                accounts,
                "default",
                in_use,
                "Alice".into(),
                "Secret".into(),
                Some(NotificationRoute {
                    chat_title: "Alice".into(),
                    message_text: "Secret".into(),
                    ..Default::default()
                }),
            )
        };
        assert_eq!(send(&settings, &accounts, false).unwrap().0.title, "Alice");
        assert!(send(&settings, &accounts, true).is_none(), "chat in use");

        settings.notification_previews = false;
        let (content, route) = send(&settings, &accounts, false).unwrap();
        assert_eq!(content.title, "WhatsNow");
        assert_eq!(
            route,
            NotificationRoute::default(),
            "no content in the route"
        );

        settings.focus_until_epoch_secs = u64::MAX;
        assert!(send(&settings, &accounts, false).is_none(), "Focus mode");
        settings.focus_until_epoch_secs = 0;
        accounts.accounts[0].notifications_enabled = false;
        assert!(send(&settings, &accounts, false).is_none(), "muted");
    }
}
