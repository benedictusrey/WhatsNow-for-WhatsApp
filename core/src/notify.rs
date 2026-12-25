//! What a notification says and which chat it belongs to.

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
}
