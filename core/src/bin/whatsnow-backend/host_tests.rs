use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

struct Bench {
    host: Host,
    root: PathBuf,
    facts: Value,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn bench() -> Bench {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "whatsnow-host-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let root = std::env::temp_dir().join(name);
    let host = Host::new(Paths {
        config: root.join("config"),
        data: root.join("data"),
        autostart: root.join("autostart"),
        command: vec!["/opt/WhatsNow.AppImage".into()],
    });
    Bench {
        host,
        root,
        facts: json!({ "open": ["wa-default"], "visible": ["wa-default"], "focused": "" }),
    }
}

impl Bench {
    fn send(&mut self, method: &str, mut params: Value) -> (Result<Value, String>, Vec<Value>) {
        params["facts"] = self.facts.clone();
        match self.host.handle(method, &params, None) {
            Outcome::Done(result, actions) => (result, actions),
            Outcome::Authenticate => panic!("unexpected system prompt"),
        }
    }

    fn call(&mut self, label: &str, command: &str, args: Value) -> (Result<Value, String>, String) {
        let params = json!({ "label": label, "command": command, "args": args });
        let (result, actions) = self.send("invoke", params);
        (result, ops(&actions))
    }

    fn event(&mut self, params: Value) -> String {
        let (result, actions) = self.send("event", params);
        result.unwrap();
        ops(&actions)
    }

    fn start(&mut self, args: &[&str]) -> String {
        ops(&self.send("start", json!({ "args": args })).1)
    }

    fn with_lock(mut self) -> Self {
        let args = json!({ "new": "1234", "confirm": "1234" });
        self.call("settings", "set_app_lock_password", args)
            .0
            .unwrap();
        self
    }
}

/// The operations, as words, for short assertions.
fn ops(actions: &[Value]) -> String {
    let names: Vec<&str> = actions.iter().filter_map(|a| a["op"].as_str()).collect();
    names.join(" ")
}

const MESSAGE: fn() -> Value = || json!({ "title": "Alice", "body": "Secret" });

#[test]
fn every_page_reaches_only_its_own_commands() {
    for command in [
        "get_settings",
        "remove_account",
        "unlock_password",
        "reset_app_lock",
    ] {
        assert!(!command_allowed("wa-default", command), "{command}");
    }
    assert!(command_allowed("wa-default", "notify"));
    assert!(command_allowed("settings", "remove_account"));
    assert!(!command_allowed("settings", "unlock_password"));
    assert!(command_allowed("lock", "unlock_password"));
    assert!(!command_allowed("lock", "get_settings"));
    for label in ["wa-call-1", "wa-content", "", "other"] {
        assert!(!command_allowed(label, "dlog"), "{label}");
    }
    let mut b = bench();
    assert_eq!(
        b.call("wa-default", "list_accounts", json!({})).0,
        Err("forbidden".into())
    );
}

#[test]
fn every_command_the_pages_may_call_is_implemented() {
    let mut b = bench();
    for (label, file) in [
        (
            "settings",
            include_str!("../../../../src-tauri/capabilities/settings.json"),
        ),
        (
            "lock",
            include_str!("../../../../src-tauri/capabilities/lock.json"),
        ),
        (
            "wa-default",
            include_str!("../../../../src-tauri/capabilities/main-remote.json"),
        ),
    ] {
        let file: Value = serde_json::from_str(file).unwrap();
        for permission in file["permissions"].as_array().unwrap() {
            let Some(name) = permission.as_str().unwrap().strip_prefix("allow-") else {
                continue;
            };
            let command = name.replace('-', "_");
            let (result, _) = b.call(label, &command, json!({}));
            assert_ne!(result, Err("unknown command".into()), "{command}");
            assert_ne!(result, Err("forbidden".into()), "{command}");
        }
    }
}

#[test]
fn a_first_start_opens_the_chat_and_a_tray_start_stays_hidden() {
    let mut b = bench();
    let (_, actions) = b.send("start", json!({ "args": [] }));
    assert_eq!(ops(&actions), "look shortcut openAccount tray");
    assert_eq!(actions[1]["keys"], settings::default_hotkey());
    assert_eq!(actions[2]["hidden"], false);
    assert!(b.root.join("autostart/WhatsNow.desktop").exists());

    let (_, actions) = b.send("start", json!({ "args": ["--minimized"] }));
    assert_eq!(actions[2]["hidden"], true);
    assert_eq!(
        b.start(&["--settings"]),
        "look shortcut openAccount tray openSettings"
    );
}

#[test]
fn nothing_but_the_lock_screen_appears_while_locked() {
    let mut b = bench().with_lock();
    let (_, actions) = b.send("start", json!({ "args": [] }));
    assert_eq!(ops(&actions), "look shortcut openAccount tray showLock");
    assert_eq!(actions[2]["hidden"], true);
    assert_eq!(
        b.start(&["--settings"]),
        "look shortcut openAccount tray showLock"
    );

    let route = json!({ "chatTitle": "Alice", "chatId": "", "messageId": "", "messageText": "" });
    b.facts = json!({ "open": ["wa-default"], "visible": [], "focused": "" });
    for event in [
        json!({ "type": "secondStart", "args": [] }),
        json!({ "type": "secondStart", "args": ["--settings"] }),
        json!({ "type": "secondStart", "args": ["--toggle"] }),
        json!({ "type": "secondStart", "args": ["whatsapp://send?phone=1555"] }),
        json!({ "type": "shortcut" }),
        json!({ "type": "tray", "id": "show" }),
        json!({ "type": "tray", "id": "acct:default" }),
        json!({ "type": "tray", "id": "settings" }),
        json!({ "type": "notificationClick", "accountId": "default", "route": route }),
    ] {
        assert_eq!(b.event(event.clone()), "showLock", "{event}");
    }
    let id = json!({ "accountId": "default" });
    assert_eq!(
        b.call("wa-default", "activate_notification_window", id).1,
        "showLock"
    );
    assert_eq!(
        b.call("wa-default", "notify", MESSAGE()).1,
        "",
        "no preview leaks"
    );
    for (label, command) in [
        ("wa-default", "open_whatsnow_settings"),
        ("wa-default", "window_control"),
        ("settings", "get_settings"),
        ("settings", "set_settings"),
        ("settings", "list_accounts"),
        ("settings", "add_account"),
        ("settings", "remove_account"),
        ("settings", "disable_app_lock"),
        ("settings", "set_app_lock_options"),
    ] {
        let (result, actions) = b.call(label, command, json!({ "action": "close" }));
        assert_eq!(
            (result, actions.as_str()),
            (Err("locked".into()), ""),
            "{command}"
        );
    }
    assert_eq!(b.event(json!({ "type": "tray", "id": "quit" })), "quit");
}

#[test]
fn only_the_right_password_unlocks_and_guessing_is_slowed_down() {
    let mut b = bench().with_lock();
    b.start(&[]);
    for _ in 0..5 {
        let (result, actions) = b.call("lock", "unlock_password", json!({ "password": "0000" }));
        assert_eq!((result, actions.as_str()), (Ok(false.into()), ""));
    }
    let (result, _) = b.call("lock", "unlock_password", json!({ "password": "1234" }));
    assert!(result.unwrap_err().starts_with("Too many attempts"));
    std::thread::sleep(std::time::Duration::from_millis(1_050));
    let (result, actions) = b.call("lock", "unlock_password", json!({ "password": "1234" }));
    assert_eq!((result, actions.as_str()), (Ok(true.into()), "unlock show"));
    assert!(b.call("settings", "get_settings", json!({})).0.is_ok());
}

#[test]
fn closing_hides_locks_or_quits_as_chosen() {
    let mut b = bench();
    assert_eq!(
        b.event(json!({ "type": "close", "label": "wa-default" })),
        "hide"
    );
    let mut settings = Settings {
        close_to_tray: false,
        ..Default::default()
    };
    b.call("settings", "set_settings", json!({ "settings": settings }))
        .0
        .unwrap();
    let close = json!({ "type": "close", "label": "wa-default" });
    assert_eq!(b.event(close.clone()), "destroy quit");
    b.facts["open"] = json!(["wa-default", "wa-call-1", "wa-content"]);
    assert_eq!(
        b.event(close.clone()),
        "destroy",
        "a call keeps WhatsNow running"
    );

    settings.close_to_tray = true;
    b.call("settings", "set_settings", json!({ "settings": settings }))
        .0
        .unwrap();
    let mut b = b.with_lock();
    let options = json!({ "lockOnLaunch": true, "lockOnHide": true, "idleSecs": 60 });
    b.call("settings", "set_app_lock_options", options)
        .0
        .unwrap();
    assert_eq!(b.event(close), "lock", "quietly, without a prompt");
}

#[test]
fn idle_time_locks_but_never_during_a_call() {
    let mut b = bench().with_lock();
    let options = json!({ "lockOnLaunch": true, "lockOnHide": false, "idleSecs": 60 });
    b.call("settings", "set_app_lock_options", options)
        .0
        .unwrap();
    assert_eq!(b.event(json!({ "type": "idle", "seconds": 59 })), "");
    b.facts["open"] = json!(["wa-default", "wa-call-1"]);
    assert_eq!(b.event(json!({ "type": "idle", "seconds": 90 })), "");
    b.facts["open"] = json!(["wa-default"]);
    assert_eq!(
        b.event(json!({ "type": "idle", "seconds": 90 })),
        "lock showLock"
    );
    assert_eq!(
        b.event(json!({ "type": "idle", "seconds": 95 })),
        "",
        "already locked"
    );
}

#[test]
fn a_notification_opens_its_chat_and_hides_content_without_previews() {
    let mut b = bench();
    let (_, actions) = b.send(
        "invoke",
        json!({ "label": "wa-default", "command": "notify", "args": MESSAGE() }),
    );
    assert_eq!(actions[0]["title"], "Alice");
    let click = json!({
        "type": "notificationClick",
        "accountId": actions[0]["accountId"],
        "route": actions[0]["route"],
    });
    assert_eq!(b.event(click.clone()), "show run");
    b.facts["open"] = json!([]);
    assert_eq!(
        b.event(click),
        "openAccount run",
        "a closed account opens again"
    );

    let settings = Settings {
        notification_previews: false,
        ..Default::default()
    };
    b.call("settings", "set_settings", json!({ "settings": settings }))
        .0
        .unwrap();
    let params = json!({ "label": "wa-default", "command": "notify", "args": MESSAGE() });
    let (_, actions) = b.send("invoke", params);
    assert!(!actions[0].to_string().contains("Secret"));
    assert!(!actions[0].to_string().contains("Alice"));

    b.facts["focused"] = "wa-default".into();
    assert_eq!(
        b.call("wa-default", "notify", MESSAGE()).1,
        "",
        "the chat is in use"
    );
}

#[test]
fn a_removed_account_and_a_reset_are_finished_at_the_next_start() {
    let mut b = bench();
    let profiles = b.root.join("data/profiles");
    let (added, actions) = b.call("settings", "add_account", json!({ "name": "Work" }));
    assert_eq!(actions, "openAccount tray");
    let id = added.unwrap()["id"].clone();
    let folder = profiles.join(id.as_str().unwrap());
    for dir in [&folder, &profiles.join("default")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let (_, actions) = b.call("settings", "remove_account", json!({ "id": id }));
    assert_eq!(actions, "removeAccount tray");
    b.start(&[]);
    assert!(!folder.exists());
    assert!(profiles.join("default").exists(), "the other account stays");

    let mut b = b.with_lock();
    b.start(&[]);
    assert_eq!(b.call("lock", "reset_app_lock", json!({})).1, "relaunch");
    assert_eq!(
        b.start(&[]),
        "look shortcut openAccount tray",
        "no lock any more"
    );
    assert!(!profiles.exists(), "signed out");
}

#[test]
fn a_bad_shortcut_is_refused_before_anything_is_saved() {
    let mut b = bench();
    let bad = Settings {
        hotkey: "Ctrl+Banana".into(),
        close_to_tray: false,
        ..Default::default()
    };
    let (result, actions) = b.call("settings", "set_settings", json!({ "settings": bad }));
    assert!(result.is_err());
    assert_eq!(actions, "");
    assert_eq!(b.host.settings(), Settings::default());
}

#[test]
fn settings_apply_only_what_changed() {
    let mut b = bench();
    b.start(&[]);
    let mut s = Settings {
        notifications: false,
        ..Default::default()
    };
    assert_eq!(
        b.call("settings", "set_settings", json!({ "settings": s }))
            .1,
        ""
    );
    s.theme = settings::AppTheme::Midnight;
    assert_eq!(
        b.call("settings", "set_settings", json!({ "settings": s }))
            .1,
        "look"
    );
    s.hotkey_enabled = false;
    let (_, actions) = b.send(
        "invoke",
        json!({ "label": "settings", "command": "set_settings", "args": { "settings": s } }),
    );
    assert_eq!(actions, [json!({ "op": "shortcut", "keys": null })]);
}

#[test]
fn a_whatsapp_link_reaches_the_chat() {
    let mut b = bench();
    let args = json!({ "type": "secondStart", "args": ["whatsapp://send?phone=1555"] });
    assert_eq!(b.event(args), "show run");
    assert_eq!(
        b.start(&["whatsapp://send?phone=1555"]),
        "look shortcut openAccount tray run"
    );
    assert_eq!(
        b.event(json!({ "type": "secondStart", "args": ["--minimized"] })),
        ""
    );
}

#[test]
fn only_web_links_are_handed_to_the_browser() {
    let mut b = bench();
    let open = json!({ "url": "https://example.com/a" });
    assert_eq!(b.call("wa-default", "open_external_url", open).1, "openUrl");
    for url in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "whatsapp://send",
        "x",
    ] {
        let (result, actions) = b.call("wa-default", "open_external_url", json!({ "url": url }));
        assert!(result.is_err() && actions.is_empty(), "{url}");
    }
}
