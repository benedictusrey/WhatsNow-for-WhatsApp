//! Every decision the Linux app makes. Electron reports what happened, this
//! answers with the window operations to carry out ("actions").

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use whatsnow_core::accounts::{self, AccountView, AccountsFile};
use whatsnow_core::lock::{self, Attempts, IdleLock};
use whatsnow_core::notify::{self, NotificationRoute};
use whatsnow_core::settings::{self, Settings};
use whatsnow_core::{applock, dlog, links, menu, theme};

/// What Electron knows and Rust does not, sent along with every request.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// Labels of the windows that exist.
    pub open: Vec<String>,
    /// Labels of the windows on screen (not hidden, not minimized).
    pub visible: Vec<String>,
    /// Label of the window that has the keyboard.
    pub focused: String,
}

pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    /// The XDG autostart folder.
    pub autostart: PathBuf,
    /// The command that starts WhatsNow: the AppImage file and any flag it needs.
    pub command: Vec<String>,
}

pub enum Outcome {
    Done(Result<Value, String>, Vec<Value>),
    /// The system must confirm the user first; ask again with the answer.
    Authenticate,
}

pub struct Host {
    paths: Paths,
    unlocked: bool,
    attempts: Attempts,
    unread: HashMap<String, u32>,
    active: String,
    actions: Vec<Value>,
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The commands a window may call. The same capability files guard the Tauri
/// builds, so the two can never disagree.
fn command_allowed(label: &str, command: &str) -> bool {
    let capability = match label {
        "settings" => include_str!("../../../../src-tauri/capabilities/settings.json"),
        "lock" => include_str!("../../../../src-tauri/capabilities/lock.json"),
        _ if accounts::is_account_label(label) => {
            include_str!("../../../../src-tauri/capabilities/main-remote.json")
        }
        _ => return false,
    };
    let wanted = format!("allow-{}", command.replace('_', "-"));
    let file: Value = serde_json::from_str(capability).expect("valid capability file");
    file["permissions"]
        .as_array()
        .is_some_and(|list| list.iter().any(|permission| *permission == wanted))
}

fn arg<T: serde::de::DeserializeOwned>(args: &Value, name: &str) -> Result<T, String> {
    serde_json::from_value(args[name].clone()).map_err(|_| format!("invalid argument: {name}"))
}

impl Host {
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            unlocked: true,
            attempts: Attempts::default(),
            unread: HashMap::new(),
            active: "wa-default".into(),
            actions: Vec::new(),
        }
    }

    /// `authenticated` answers an earlier `Outcome::Authenticate`.
    pub fn handle(
        &mut self,
        method: &str,
        params: &Value,
        authenticated: Option<Result<bool, String>>,
    ) -> Outcome {
        let facts: Facts = serde_json::from_value(params["facts"].clone()).unwrap_or_default();
        let result = match method {
            "start" => {
                let args: Vec<String> = arg(params, "args").unwrap_or_default();
                self.start(&facts, &args);
                Ok(Value::Null)
            }
            "event" => self.event(&facts, params).map(|()| Value::Null),
            "invoke" => {
                let label = params["label"].as_str().unwrap_or_default();
                let command = params["command"].as_str().unwrap_or_default();
                if !command_allowed(label, command) {
                    Err("forbidden".into())
                } else {
                    let args = &params["args"];
                    if authenticated.is_none() && self.needs_authentication(command, args) {
                        return Outcome::Authenticate;
                    }
                    self.invoke(&facts, label, command, args, authenticated)
                }
            }
            _ => Err("unknown method".into()),
        };
        Outcome::Done(result, std::mem::take(&mut self.actions))
    }

    // ---- state -----------------------------------------------------------

    fn settings(&self) -> Settings {
        settings::load_from(&self.paths.config)
    }

    fn accounts(&self) -> AccountsFile {
        accounts::load_from(&self.paths.config)
    }

    fn save_accounts(&self, file: &AccountsFile) -> Result<(), String> {
        accounts::save_to(&self.paths.config, file).map_err(|e| e.to_string())
    }

    fn lock_config(&self) -> applock::AppLockConfig {
        applock::load_from(&self.paths.config)
    }

    fn profiles(&self) -> PathBuf {
        self.paths.data.join("profiles")
    }

    fn require_unlocked(&self) -> Result<(), String> {
        if self.unlocked {
            Ok(())
        } else {
            Err("locked".into())
        }
    }

    fn act(&mut self, action: Value) {
        self.actions.push(action);
    }

    // ---- actions ---------------------------------------------------------

    fn open_account(&mut self, account: &accounts::Account, hidden: bool, focus: bool) {
        let action = json!({
            "op": "openAccount",
            "id": account.id,
            "label": accounts::window_label(&account.id),
            "title": window_title(account),
            "profile": self.profiles().join(&account.id),
            "hidden": hidden,
            "focus": focus,
        });
        self.act(action);
    }

    fn show(&mut self, label: &str) {
        self.act(json!({ "op": "show", "label": label }));
    }

    /// The last used account window, or any other one that is open.
    fn current_chat(&self, facts: &Facts) -> Option<String> {
        let open = |label: &&String| accounts::is_account_label(label);
        facts
            .open
            .iter()
            .find(|label| **label == self.active)
            .or_else(|| facts.open.iter().find(open))
            .cloned()
    }

    /// Bring the chat forward. While locked, every such request shows the lock
    /// screen instead, whoever asked.
    fn show_active(&mut self, facts: &Facts) {
        if !self.unlocked {
            self.act(json!({ "op": "showLock" }));
            return;
        }
        match self.current_chat(facts) {
            Some(label) => self.show(&label),
            None => {
                if let Some(first) = self.accounts().accounts.first() {
                    self.open_account(first, false, true);
                }
            }
        }
    }

    fn show_account(&mut self, facts: &Facts, id: &str) -> Result<(), String> {
        let file = self.accounts();
        let account = file.accounts.iter().find(|a| a.id == id);
        let account = account.ok_or_else(|| format!("unknown account: {id}"))?;
        let label = accounts::window_label(id);
        if facts.open.contains(&label) {
            self.show(&label);
        } else {
            self.open_account(account, false, true);
        }
        self.active = label;
        Ok(())
    }

    fn open_settings(&mut self) {
        self.act(json!({ "op": if self.unlocked { "openSettings" } else { "showLock" } }));
    }

    fn lock(&mut self, prompt: bool) {
        if self.unlocked {
            self.unlocked = false;
            self.act(json!({ "op": "lock" }));
        }
        if prompt {
            self.act(json!({ "op": "showLock" }));
        }
    }

    fn unlock(&mut self, facts: &Facts) {
        self.unlocked = true;
        self.attempts = Attempts::default();
        self.act(json!({ "op": "unlock" }));
        self.show_active(facts);
    }

    fn tray(&mut self) {
        let settings = self.settings();
        let entries: Vec<Value> = menu::tray_menu(
            &self.accounts().accounts,
            &self.unread,
            settings::focus_active_at(&settings, settings::now_epoch_secs()),
            self.lock_config().is_active(),
        )
        .into_iter()
        .map(|entry| match entry {
            menu::Entry::Item { id, label } => json!({ "id": id, "label": label }),
            menu::Entry::Separator => Value::Null,
        })
        .collect();
        let total = accounts::aggregate_unread(&self.unread);
        self.act(json!({
            "op": "tray",
            "menu": entries,
            "tooltip": menu::tray_tooltip(total),
            "unread": total,
        }));
    }

    /// Everything a window needs to look right before its page has loaded.
    fn look(&mut self, settings: &Settings) {
        let hex = |(r, g, b): theme::Rgb| format!("#{r:02x}{g:02x}{b:02x}");
        self.act(json!({
            "op": "look",
            "light": settings.theme.is_light(),
            "alwaysOnTop": settings.always_on_top,
            "background": hex(theme::account_window_background(settings.theme)),
            "panel": hex(theme::settings_window_background(settings.theme)),
            "hosts": links::WHATSAPP_HOSTS,
            "chatScript": settings::chat_appearance_script(settings.theme, settings.chat_doodles),
            "panelScript": format!(
                "{}\n{}",
                theme::settings_theme_bootstrap(settings.theme),
                theme::settings_version_bootstrap(VERSION)
            ),
        }));
    }

    /// Apply what differs from `previous`; everything at startup.
    fn apply(&mut self, previous: Option<&Settings>, s: &Settings) -> Option<String> {
        let shortcut = |s: &Settings| {
            let text = s.hotkey.trim();
            (s.hotkey_enabled && !text.is_empty()).then(|| text.to_string())
        };
        if previous.is_none_or(|p| p.theme != s.theme || p.always_on_top != s.always_on_top) {
            self.look(s);
        }
        if previous.is_none_or(|p| shortcut(p) != shortcut(s)) {
            self.act(json!({ "op": "shortcut", "keys": shortcut(s) }));
        }
        if previous.is_none_or(|p| p.autostart != s.autostart) {
            let entry = &self.paths.autostart;
            if let Err(error) =
                crate::desktop::set_autostart(entry, &self.paths.command, s.autostart)
            {
                return Some(format!("autostart could not be changed: {error}"));
            }
        }
        None
    }

    // ---- requests --------------------------------------------------------

    fn start(&mut self, facts: &Facts, args: &[String]) {
        dlog::init();
        let (config, data) = (self.paths.config.clone(), self.paths.data.clone());
        let reset_incomplete = applock::finish_reset_in(&config, &data, &data);
        // The old WebKitGTK builds kept the default session beside "profiles".
        let mut default_store = accounts::default_store(&data, false);
        default_store.push(self.profiles().join("default"));
        accounts::finish_deletions_in(&self.profiles(), &default_store);

        let settings = self.settings();
        let lock = self.lock_config();
        self.unlocked = !(lock.is_active() && (lock.lock_on_launch || reset_incomplete));
        let tray_start = settings.start_minimized || args.iter().any(|a| a == "--minimized");
        if let Some(warning) = self.apply(None, &settings) {
            dlog::log(&warning);
        }
        let accounts = self.accounts().accounts;
        if let Some(first) = accounts.first() {
            self.active = accounts::window_label(&first.id);
        }
        for (index, account) in accounts.iter().enumerate() {
            self.open_account(account, tray_start || !self.unlocked, index == 0);
        }
        self.tray();
        if args.iter().any(|a| a == "--settings") {
            self.open_settings();
        } else if !self.unlocked && !tray_start {
            self.act(json!({ "op": "showLock" }));
        }
        self.open_link(facts, args);
    }

    fn second_start(&mut self, facts: &Facts, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        if has("--settings") {
            self.open_settings();
        } else if has("--test-notification") {
            self.test_notification("WhatsNow notification check");
        } else if has("--toggle") {
            self.toggle(facts);
        } else if !has("--minimized") {
            self.show_active(facts);
            self.open_link(facts, args);
        }
    }

    /// Hand a `whatsapp://` link among the arguments to the active chat.
    fn open_link(&mut self, facts: &Facts, args: &[String]) {
        let link = links::deep_link_in_args(args).and_then(|raw| links::deep_link_url(&raw));
        let Some(script) = link.and_then(|url| links::open_chat_script(&url)) else {
            return;
        };
        // At startup no window is open yet; the script waits for the page.
        let label = self.current_chat(facts).unwrap_or(self.active.clone());
        if self.unlocked {
            self.act(json!({ "op": "run", "label": label, "script": script }));
        }
    }

    fn toggle(&mut self, facts: &Facts) {
        if facts.visible.contains(&self.active) {
            let label = self.active.clone();
            self.act(json!({ "op": "hide", "label": label }));
        } else {
            self.show_active(facts);
        }
    }

    fn test_notification(&mut self, title: &str) {
        let id = self.accounts().accounts.first().map(|a| a.id.clone());
        self.act(json!({
            "op": "notify",
            "title": title,
            "body": "Notifications are connected correctly.",
            "accountId": id.unwrap_or_else(|| "default".into()),
            "chatKey": "",
            "route": NotificationRoute::default(),
        }));
    }

    fn event(&mut self, facts: &Facts, params: &Value) -> Result<(), String> {
        let label = params["label"].as_str().unwrap_or_default();
        match params["type"].as_str().unwrap_or_default() {
            "focus" if accounts::is_account_label(label) => self.active = label.into(),
            "focus" => {}
            "close" => self.close(facts, label),
            "secondStart" => self.second_start(facts, &arg::<Vec<String>>(params, "args")?),
            "shortcut" => self.toggle(facts),
            "tray" => self.tray_item(facts, params["id"].as_str().unwrap_or_default()),
            "idle" => self.idle(facts, arg(params, "seconds")?),
            "notificationClick" => {
                let route: NotificationRoute = arg(params, "route")?;
                self.open_notification(facts, &arg::<String>(params, "accountId")?, &route)?;
            }
            _ => return Err("unknown event".into()),
        }
        Ok(())
    }

    fn close(&mut self, facts: &Facts, label: &str) {
        if !accounts::is_account_label(label) {
            return;
        }
        let lock = self.lock_config();
        if self.settings().close_to_tray {
            if lock.is_active() && lock.lock_on_hide {
                self.lock(false);
            } else {
                self.act(json!({ "op": "hide", "label": label }));
            }
            return;
        }
        let others = facts.open.iter().any(|other| {
            other != label && (accounts::is_account_label(other) || other.starts_with("wa-call-"))
        });
        self.act(json!({ "op": "destroy", "label": label }));
        if !others {
            self.act(json!({ "op": "quit" }));
        }
    }

    fn tray_item(&mut self, facts: &Facts, id: &str) {
        if !self.unlocked && id != "quit" {
            self.act(json!({ "op": "showLock" }));
            return;
        }
        if let Some(account) = id.strip_prefix("acct:") {
            let _ = self.show_account(facts, account);
            return;
        }
        match id {
            "accounts" | "settings" => self.open_settings(),
            "reload" => {
                let label = self.active.clone();
                self.act(json!({ "op": "reload", "label": label }));
            }
            "lock" => self.lock(true),
            "quit" => self.act(json!({ "op": "quit" })),
            "show" => self.show_active(facts),
            _ => {
                let minutes = match id {
                    "focus:30" => 30,
                    "focus:60" => 60,
                    "focus:off" => 0,
                    _ => return,
                };
                let _ = settings::set_focus_in(&self.paths.config, minutes);
                self.tray();
            }
        }
    }

    fn idle(&mut self, facts: &Facts, seconds: u64) {
        let c = self.lock_config();
        if !self.unlocked || !c.is_active() || c.idle_secs == 0 || seconds < u64::from(c.idle_secs)
        {
            return;
        }
        let call = facts.open.iter().any(|l| l.starts_with("wa-call-"));
        let on_screen = facts.visible.iter().any(|l| lock::should_hide(l));
        match lock::idle_lock_decision(call, on_screen) {
            IdleLock::Wait => {}
            IdleLock::Quiet => self.lock(false),
            IdleLock::Prompt => self.lock(true),
        }
    }

    fn open_notification(
        &mut self,
        facts: &Facts,
        account_id: &str,
        route: &NotificationRoute,
    ) -> Result<(), String> {
        if !self.unlocked {
            self.act(json!({ "op": "showLock" }));
            return Ok(());
        }
        self.show_account(facts, account_id)?;
        self.act(json!({
            "op": "run",
            "label": accounts::window_label(account_id),
            "script": notify::open_target_script(account_id, route),
        }));
        Ok(())
    }

    fn needs_authentication(&self, command: &str, args: &Value) -> bool {
        match command {
            "unlock_biometric" => self.lock_config().biometric_enabled,
            "set_biometric_enabled" => {
                self.unlocked
                    && args["enabled"] == true
                    && self.lock_config().is_active()
                    && crate::polkit::available()
            }
            _ => false,
        }
    }

    fn invoke(
        &mut self,
        facts: &Facts,
        label: &str,
        command: &str,
        args: &Value,
        authenticated: Option<Result<bool, String>>,
    ) -> Result<Value, String> {
        let config = self.paths.config.clone();
        let account_id = accounts::id_from_label(label);

        // Commands that check the lock themselves, or work while locked.
        match (command, account_id) {
            ("dlog", _) => {
                let text: String = arg::<String>(args, "msg")?.chars().take(300).collect();
                dlog::log(&format!("js: {text}"));
                return Ok(Value::Null);
            }
            ("notify", Some(id)) => return self.notify(facts, id, args),
            ("clear_chat_notifications", Some(id)) => {
                let key: String = arg(args, "chatKey")?;
                self.act(json!({ "op": "clearNotifications", "accountId": id, "chatKey": key }));
                return Ok(Value::Null);
            }
            ("set_unread_count", Some(id)) => {
                let count = arg::<u32>(args, "count")?.min(9_999);
                let previous = self.unread.insert(id.into(), count).unwrap_or(0);
                if previous > 0 && count == 0 {
                    self.act(json!({ "op": "clearNotifications", "accountId": id }));
                }
                if previous != count {
                    self.tray();
                }
                return Ok(Value::Null);
            }
            ("set_profile_name", Some(id)) => {
                let name: String = arg(args, "name")?;
                let mut file = self.accounts();
                let name = accounts::validate_account_name(&name)?;
                if accounts::set_profile_name(&mut file, id, name)? {
                    self.save_accounts(&file)?;
                    self.retitle(&file, id);
                    self.tray();
                }
                return Ok(Value::Null);
            }
            ("activate_notification_window", Some(id)) => {
                if arg::<String>(args, "accountId")? != id {
                    return Err("forbidden".into());
                }
                if self.unlocked {
                    self.show(label);
                } else {
                    self.act(json!({ "op": "showLock" }));
                }
                return Ok(Value::Null);
            }
            ("notification_click", _) => {
                let (x, y): (i32, i32) = (arg(args, "x")?, arg(args, "y")?);
                self.act(json!({ "op": "click", "label": label, "x": x, "y": y }));
                return Ok(Value::Null);
            }
            ("open_external_url", _) => {
                let url = links::openable_url(&arg::<String>(args, "url")?)?;
                self.act(json!({ "op": "openUrl", "url": url.as_str() }));
                return Ok(Value::Null);
            }
            ("settings_ready", _) => {
                self.act(json!({ "op": "revealSettings", "later": !self.unlocked }));
                return Ok(Value::Null);
            }
            ("get_lock_status", _) => {
                let c = self.lock_config();
                let available = crate::polkit::available();
                return Ok(json!({
                    "enabled": c.is_active(),
                    "biometric_available": available,
                    "biometric_enabled": c.biometric_enabled && available,
                    "biometric_label": "system authentication",
                    "lock_on_launch": c.lock_on_launch,
                    "lock_on_hide": c.lock_on_hide,
                    "idle_secs": c.idle_secs,
                }));
            }
            ("lock_app", _) => {
                if !self.lock_config().is_active() {
                    return Err("app lock is not enabled".into());
                }
                self.lock(true);
                return Ok(Value::Null);
            }
            ("unlock_password", _) => {
                return self.unlock_password(facts, &arg::<String>(args, "password")?);
            }
            ("unlock_biometric", _) => {
                let ok = authenticated.ok_or("biometric unlock is not enabled")??;
                if ok {
                    self.unlock(facts);
                }
                return Ok(ok.into());
            }
            ("reset_app_lock", _) => {
                applock::request_reset_in(&config)?;
                self.act(json!({ "op": "relaunch" }));
                return Ok(Value::Null);
            }
            _ => {}
        }

        self.require_unlocked()?;
        match command {
            "open_whatsnow_settings" => self.open_settings(),
            "window_control" => {
                let action: String = arg(args, "action")?;
                if !["minimize", "toggle_maximize", "close"].contains(&action.as_str()) {
                    return Err("unknown window action".into());
                }
                self.act(json!({ "op": "window", "label": label, "action": action }));
            }
            "get_notification_status" => return Ok("enabled".into()),
            "open_os_notification_settings" => {
                return Err("Open your system's notification settings to change this.".into());
            }
            "test_notification" => {
                self.test_notification("WhatsNow notification test");
                return Ok("Test sent. Check the banner or notification center.".into());
            }
            "get_settings" => return Ok(json!(self.settings())),
            "set_settings" => return self.set_settings(arg(args, "settings")?),
            "get_productivity_status" => return Ok(productivity(&self.settings())),
            "set_focus_mode" => {
                let minutes: u32 = arg(args, "minutes")?;
                if minutes > 24 * 60 {
                    return Err("Focus mode can be enabled for at most 24 hours.".into());
                }
                let saved = settings::set_focus_in(&config, minutes).map_err(|e| e.to_string())?;
                self.tray();
                return Ok(productivity(&saved));
            }
            "list_accounts" => {
                let mut views: Vec<AccountView> = self
                    .accounts()
                    .accounts
                    .iter()
                    .map(|a| {
                        let unread = self.unread.get(&a.id).copied().unwrap_or(0);
                        let open = facts.open.contains(&accounts::window_label(&a.id));
                        AccountView::new(a, unread, open)
                    })
                    .collect();
                views.sort_by_key(|view| view.order);
                return Ok(json!(views));
            }
            "add_account" => {
                let name: String = arg(args, "name")?;
                let name = accounts::validate_account_name(&name)?;
                let mut file = self.accounts();
                let account = accounts::add(&mut file, name);
                self.save_accounts(&file)?;
                self.open_account(&account, false, true);
                self.tray();
                return Ok(json!(AccountView::new(&account, 0, true)));
            }
            "remove_account" => {
                let mut file = self.accounts();
                let removed = accounts::remove(&mut file, &arg::<String>(args, "id")?)?;
                self.save_accounts(&file)?;
                // Chromium may still write to the folder until it exits, so the
                // host clears the session now and the files go at the next start.
                accounts::mark_profile_deleted(&self.profiles(), &removed.id);
                self.unread.remove(&removed.id);
                self.act(json!({
                    "op": "removeAccount",
                    "id": removed.id,
                    "label": accounts::window_label(&removed.id),
                    "profile": self.profiles().join(&removed.id),
                }));
                self.tray();
            }
            "rename_account" => {
                let id: String = arg(args, "id")?;
                let name: String = arg(args, "name")?;
                let mut file = self.accounts();
                accounts::rename(&mut file, &id, accounts::validate_account_label(&name)?)?;
                self.save_accounts(&file)?;
                self.retitle(&file, &id);
                self.tray();
            }
            "set_account_notifications" => {
                let mut file = self.accounts();
                let id: String = arg(args, "id")?;
                accounts::set_notifications_enabled(&mut file, &id, arg(args, "enabled")?)?;
                self.save_accounts(&file)?;
                self.tray();
            }
            "open_account" => self.show_account(facts, &arg::<String>(args, "id")?)?,
            "set_app_lock_password" => {
                let (new, confirm): (String, String) = (arg(args, "new")?, arg(args, "confirm")?);
                applock::enable(&config, &new, &confirm)?;
                self.tray();
            }
            "change_app_lock_password" => {
                let current: String = arg(args, "current")?;
                let (new, confirm): (String, String) = (arg(args, "new")?, arg(args, "confirm")?);
                applock::change_password(&config, &current, &new, &confirm)?;
            }
            "disable_app_lock" => {
                applock::disable(&config, &arg::<String>(args, "current")?)?;
                self.tray();
            }
            "set_app_lock_options" => {
                let mut c = self.lock_config();
                c.lock_on_launch = arg(args, "lockOnLaunch")?;
                c.lock_on_hide = arg(args, "lockOnHide")?;
                c.idle_secs = arg(args, "idleSecs")?;
                applock::save_to(&config, &c).map_err(|e| e.to_string())?;
            }
            "set_biometric_enabled" => {
                let enabled: bool = arg(args, "enabled")?;
                // Read after the prompt: the lock may have changed meanwhile.
                let mut c = self.lock_config();
                if enabled {
                    if !c.is_active() {
                        return Err("set an app-lock password first".into());
                    }
                    let answer = authenticated
                        .ok_or("biometric authentication is not available on this device")?;
                    if !answer? {
                        return Err("biometric test did not succeed".into());
                    }
                }
                c.biometric_enabled = enabled;
                applock::save_to(&config, &c).map_err(|e| e.to_string())?;
            }
            _ => return Err("unknown command".into()),
        }
        Ok(Value::Null)
    }

    fn retitle(&mut self, file: &AccountsFile, id: &str) {
        if let Some(account) = file.accounts.iter().find(|a| a.id == id) {
            self.act(json!({
                "op": "title",
                "label": accounts::window_label(id),
                "title": window_title(account),
            }));
        }
    }

    fn notify(&mut self, facts: &Facts, id: &str, args: &Value) -> Result<Value, String> {
        if !self.unlocked {
            dlog::log("notify suppressed: app is locked");
            return Ok(Value::Null);
        }
        let message = notify::message_for(
            &self.settings(),
            &self.accounts(),
            id,
            accounts::is_account_label(&facts.focused),
            arg(args, "title")?,
            arg(args, "body")?,
            arg(args, "route").unwrap_or_default(),
        );
        if let Some((content, route)) = message {
            self.act(json!({
                "op": "notify",
                "title": content.title,
                "body": content.body,
                "accountId": id,
                "chatKey": notify::chat_key_for(&route),
                "route": route,
            }));
        }
        Ok(Value::Null)
    }

    fn set_settings(&mut self, mut new: Settings) -> Result<Value, String> {
        new.notification_preview_duration_secs =
            settings::notification_duration_secs(new.notification_preview_duration_secs);
        if new.hotkey_enabled && !new.hotkey.trim().is_empty() {
            crate::desktop::validate_shortcut(new.hotkey.trim())?;
        }
        let previous = self.settings();
        settings::save_to(&self.paths.config, &new).map_err(|e| e.to_string())?;
        Ok(json!(self.apply(Some(&previous), &new)))
    }

    fn unlock_password(&mut self, facts: &Facts, password: &str) -> Result<Value, String> {
        let Some(phc) = self.lock_config().password_phc else {
            self.unlock(facts);
            return Ok(true.into());
        };
        if let Some(wait) = self.attempts.remaining_secs() {
            return Err(format!("Too many attempts. Try again in {wait}s."));
        }
        let ok = applock::verify_password(password, &phc);
        if ok {
            self.unlock(facts);
        } else {
            self.attempts.record_failure();
        }
        Ok(ok.into())
    }
}

fn window_title(account: &accounts::Account) -> String {
    format!("WhatsNow — {}", accounts::display_name(account))
}

fn productivity(settings: &Settings) -> Value {
    json!(settings::productivity_status(
        settings,
        settings::now_epoch_secs()
    ))
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
