// WhatsNow Settings closing regression, maintained by @benedictusrey.
// Whatever was just typed is saved before the window closes, and refreshing the
// account list never takes the keyboard focus away.
import assert from "node:assert/strict";
import { chromium } from "playwright";

const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  await page.addInitScript(() => {
    window.calls = [];
    window.accounts = [{ id: "default", name: "", display_name: "Ben", unread: 0, open: true, notifications_enabled: true }];
    const answers = {
      get_settings: () => ({ theme: "system", notifications: true, notification_preview_duration_secs: 2, hotkey: "Alt+W" }),
      list_accounts: () => structuredClone(window.accounts),
      get_productivity_status: () => ({ focus_active: false, focus_remaining_secs: 0 }),
      get_lock_status: () => ({ enabled: true, biometric_available: false, lock_on_launch: false, lock_on_hide: false, idle_secs: 300 }),
      set_settings: ({ settings }) => { if (settings.hotkey === "nope") throw "invalid shortcut"; },
      set_app_lock_options: () => new Promise((resolve) => setTimeout(resolve, 60)),
      set_account_notifications: ({ enabled }) => { window.accounts[0].notifications_enabled = enabled; },
    };
    window.__TAURI__ = { core: { invoke: async (command, args) => {
      window.calls.push([command, args]);
      return answers[command]?.(args) ?? null;
    } } };
  });
  await page.goto(new URL("../settings-ui/index.html", import.meta.url).href);
  await page.click("#tab-accounts");
  await page.focus('#accounts-list [data-act="Mute"]');
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.activeElement.textContent === "Unmute");

  await page.click("#tab-security");
  await page.fill("#idle_min", "");
  await page.click("#tab-notifications");
  assert.equal(await page.inputValue("#idle_min"), "5", "an emptied field goes back to the saved value");
  await page.fill("#notification_preview_duration_secs", "9");
  await page.click("#tab-security");
  await page.click("#idle_min");
  await page.keyboard.press("Control+A");
  await page.keyboard.type("7");
  await page.click('[data-window-action="close"]');
  await page.waitForFunction(() => window.calls.some(([command]) => command === "window_control"));
  const calls = await page.evaluate(() => window.calls);
  const at = (command) => calls.findIndex(([name]) => name === command);
  assert.equal(calls[at("set_app_lock_options")][1].idleSecs, 420);
  assert.equal(calls[at("set_settings")][1].settings.notification_preview_duration_secs, 9);
  assert.ok(at("set_app_lock_options") < at("window_control") && at("set_settings") < at("window_control"));
  assert.equal(calls.filter(([command]) => command === "set_app_lock_options").length, 1);

  // Off and on again before the first save returned: the last choice is saved.
  await page.evaluate(() => { window.calls.length = 0; });
  await page.evaluate(() => { lock_on_hide.click(); lock_on_hide.click(); lock_on_hide.click(); lock_on_hide.click(); });
  await page.waitForFunction(() => window.calls.filter(([command]) => command === "set_app_lock_options").length === 4);
  assert.equal(await page.evaluate(() => window.calls.at(-1)[1].lockOnHide), false);

  // A rejected edit is shown once before the window may close.
  await page.click("#tab-preferences");
  await page.evaluate(() => { hotkey_enabled.checked = true; updateShortcutState(); });
  await page.fill("#hotkey", "nope");
  await page.evaluate(() => { window.calls.length = 0; });
  const closes = () => page.evaluate(() => window.calls.filter(([command]) => command === "window_control").length);
  await page.evaluate(() => closeWindow());
  assert.equal(await closes(), 0, "stays open with the error");
  assert.equal(await page.isVisible("#save_status"), true);
  await page.evaluate(() => closeWindow());
  assert.equal(await closes(), 1, "a second close goes through");
  console.log("Settings closing: typed values saved first, focus kept PASS");
} finally {
  await browser.close();
}
