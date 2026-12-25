// WhatsNow for Linux: the window host. It opens windows, passes requests on and
// carries out what the Rust backend decides. No rule about accounts, the lock,
// notifications or settings lives here.
// Authored and maintained solely by @benedictusrey.
"use strict";

const {
  app, BrowserWindow, desktopCapturer, dialog, globalShortcut, ipcMain, Menu, nativeImage,
  nativeTheme, Notification, powerMonitor, screen, session, shell, Tray,
} = require("electron");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { Backend } = require("./backend");
const { CHAT_ORIGIN, classifyLink, fitCall, freePath, mayInvoke } = require("./lib");

// ---- Folders ---------------------------------------------------------------

const IDENTIFIER = "app.whatsnow.desktop";
const xdg = (name, fallback) =>
  path.isAbsolute(process.env[name] ?? "") ? process.env[name] : path.join(os.homedir(), fallback);
const CONFIG = path.join(xdg("XDG_CONFIG_HOME", ".config"), IDENTIFIER);
const DATA = path.join(xdg("XDG_DATA_HOME", ".local/share"), IDENTIFIER);
const AUTOSTART = path.join(xdg("XDG_CONFIG_HOME", ".config"), "autostart");
// Packaged, the shared files lie in resources/; from a checkout, beside this folder.
const shared = (packaged, checkout) => app.isPackaged
  ? path.join(process.resourcesPath, packaged)
  : path.join(__dirname, "..", checkout);
const PAGES = shared("settings-ui", "settings-ui");
const ICONS = shared("icons", "src-tauri/icons");
const script = (name) =>
  fs.readFileSync(path.join(shared("scripts", "src-tauri/resources"), name), "utf8");
const CHAT_SCRIPTS = ["bridge.js", "chat-theme.js", "settings-shortcut.js"].map(script);
const CALL_SCRIPTS = ["call-media.js", "call-lifecycle.js"].map(script);
const BACKEND = app.isPackaged
  ? path.join(process.resourcesPath, "whatsnow-backend")
  : path.join(__dirname, "bin", "whatsnow-backend");
const COMMAND = process.env.APPIMAGE || process.execPath;
// Started without FUSE: every later start needs the same flag.
const COMMAND_ARGS = path.basename(process.env.APPDIR ?? "").startsWith("appimage_extracted_")
  ? ["--appimage-extract-and-run"]
  : [];

app.setName("WhatsNow");
// Chromium's own files. Chat sessions live in DATA/profiles, one folder per account.
app.setPath("userData", path.join(CONFIG, "electron"));
app.commandLine.appendSwitch("enable-features", "GlobalShortcutsPortal");
const CHROME = process.versions.chrome.split(".")[0];
app.userAgentFallback = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) " +
  `Chrome/${CHROME}.0.0.0 Safari/537.36`;

// ---- State -----------------------------------------------------------------

/** label -> BrowserWindow */
const windows = new Map();
/** window -> scripts waiting for its page; absent once the page has loaded */
const waiting = new WeakMap();
const notifications = new Set();
const downloads = new Set();
let look = { hosts: [] };
let backend;
let tray;
let quitting = false;
let locked = false;
let restore = new Set(); // labels to show again after the unlock
let shortcut = null;
let calls = 0;
let popupAccount = "";
let settingsMayClose = false;

const labelOf = (contents) => {
  for (const [label, win] of windows) if (win.webContents === contents) return label;
  return "";
};
const isAccount = (label) =>
  label.startsWith("wa-") && !label.startsWith("wa-call-") && label !== "wa-content";

function facts() {
  const open = [...windows.keys()];
  const onScreen = (label) =>
    windows.get(label).isVisible() && !windows.get(label).isMinimized();
  return {
    open,
    visible: open.filter(onScreen),
    focused: open.find((label) => windows.get(label).isFocused()) ?? "",
  };
}

const send = (type, details) =>
  backend.request("event", { facts: facts(), type, ...details }).catch(() => {});

// ---- Window size -----------------------------------------------------------

const SIZES = path.join(CONFIG, "electron", "windows.json");
let sizes = {};
try {
  sizes = JSON.parse(fs.readFileSync(SIZES, "utf8")) ?? {};
} catch {}

function rememberSize(label, win) {
  // A window that was never shown still has its saved state to restore.
  if (win.isDestroyed() || win.restoreMaximized) return;
  const { width, height } = win.getNormalBounds();
  sizes[label] = { width, height, maximized: win.isMaximized() };
}

function saveSizes() {
  for (const [label, win] of windows) {
    if (isAccount(label) || label === "settings") rememberSize(label, win);
  }
  try {
    fs.writeFileSync(SIZES, JSON.stringify(sizes));
  } catch {}
}

// ---- Windows ---------------------------------------------------------------

function present(label, focus = true) {
  const win = windows.get(label);
  if (!win) return;
  if (locked && label !== "lock") {
    restore.add(label);
    return;
  }
  if (win.restoreMaximized) {
    win.restoreMaximized = false;
    win.maximize();
  }
  if (win.isMinimized()) win.restore();
  if (focus) {
    win.show();
    win.focus();
  } else {
    win.showInactive();
  }
}

function create(label, options, chatSession) {
  const saved = sizes[label];
  const win = new BrowserWindow({
    show: false,
    icon: path.join(ICONS, "128x128.png"),
    backgroundColor: look.background,
    ...options,
    ...(saved && { width: saved.width, height: saved.height }),
    webPreferences: {
      preload: path.join(__dirname, "preload.js"),
      ...(chatSession && { session: chatSession }),
    },
  });
  win.restoreMaximized = Boolean(saved?.maximized);
  register(label, win);
  return win;
}

function register(label, win) {
  windows.set(label, win);
  waiting.set(win, []);
  win.setMenuBarVisibility(false);
  win.on("closed", () => windows.get(label) === win && windows.delete(label));
  win.on("page-title-updated", (event) => event.preventDefault());
  const { webContents: page } = win;
  page.on("did-navigate", () => !waiting.has(win) && waiting.set(win, []));
  // Otherwise a page could veto closing its window, and with it Quit.
  page.on("will-prevent-unload", (event) => event.preventDefault());
  page.on("did-finish-load", () => {
    const scripts = waiting.get(win) ?? [];
    waiting.delete(win);
    for (const text of scripts) run(win, text);
  });
  page.on("context-menu", (_event, details) => contextMenu(win, details));
}

function run(win, text) {
  if (!win || win.isDestroyed()) return;
  const queue = waiting.get(win);
  if (queue) queue.push(text);
  else win.webContents.executeJavaScript(text).catch(() => {});
}

const chatSession = (profile) => {
  const ses = session.fromPath(profile);
  if (!ses.whatsnowReady) {
    ses.whatsnowReady = true;
    prepareSession(ses);
  }
  return ses;
};

function openAccount({ id, label, title, profile, hidden, focus }) {
  if (windows.has(label)) return present(label, focus);
  const ses = chatSession(profile);
  const win = create(label, {
    title, width: 1100, height: 800, minWidth: 560, minHeight: 480, alwaysOnTop: look.alwaysOnTop,
    paintWhenInitiallyHidden: !hidden, // else WhatsApp believes a chat in the tray is on screen
  }, ses);
  let revealed = hidden;
  const reveal = () => {
    if (revealed || win.isDestroyed()) return;
    revealed = true;
    present(label, focus);
  };
  win.webContents.once("did-finish-load", reveal);
  setTimeout(reveal, 12_000); // offline: never leave an invisible app
  // Offline or crashed: try again, or no message would arrive until a manual reload.
  let retry;
  const load = () => win.isDestroyed() || win.loadURL(`${CHAT_ORIGIN}/`).catch(() => {});
  const loadLater = () => {
    clearTimeout(retry);
    retry = setTimeout(load, 5_000);
  };
  win.webContents.on("did-fail-load", (_event, code, _text, _url, isMainFrame) => {
    if (isMainFrame && code !== -3) loadLater(); // -3: replaced by another navigation
  });
  win.webContents.on("render-process-gone", loadLater);
  win.on("focus", () => send("focus", { label }));
  win.on("close", (event) => {
    if (quitting) return;
    event.preventDefault();
    send("close", { label });
  });
  guardNavigation(win.webContents, id, ses);
  load();
}

/** Calls and WhatsApp links get a window of their own, everything else the browser. */
function guardNavigation(page, accountId, ses) {
  const popup = labelOf(page) === "wa-content";
  page.on("will-navigate", (event) => {
    const kind = classifyLink(event.url, look.hosts);
    if (kind === "whatsapp" || kind === "call") return;
    event.preventDefault();
    if (kind === "browser") openUrl(event.url);
  });
  page.setWindowOpenHandler(({ url, features }) => {
    const kind = classifyLink(url, look.hosts);
    if (kind === "browser") openUrl(url);
    if (kind === "whatsapp") {
      if (popup) page.loadURL(url).catch(() => {});
      else openPopup(url, accountId, ses);
    }
    if (kind !== "call") return { action: "deny" };
    const opener = BrowserWindow.fromWebContents(page);
    return {
      action: "allow",
      overrideBrowserWindowOptions: {
        ...fitCall(features, screen.getDisplayMatching(opener.getBounds()).workArea),
        minWidth: 320,
        minHeight: 240,
        title: "WhatsNow — Call",
        icon: path.join(ICONS, "128x128.png"),
        backgroundColor: "#0b1210",
        alwaysOnTop: true, // a call stays in front while the user chats
        webPreferences: {
          preload: path.join(__dirname, "preload.js"),
          backgroundThrottling: false, // a minimized call keeps running
        },
      },
    };
  });
  page.on("did-create-window", (win) => {
    const label = `wa-call-${(calls += 1)}`;
    register(label, win);
    if (locked) {
      win.hide();
      restore.add(label);
    }
    win.webContents.setWindowOpenHandler(({ url }) => {
      if (classifyLink(url, look.hosts) !== "refuse") openUrl(url);
      return { action: "deny" };
    });
  });
}

/** One reusable window for WhatsApp links, in the session of the chat that asked. */
function openPopup(url, accountId, ses) {
  let win = windows.get("wa-content");
  if (win && popupAccount !== accountId) {
    windows.delete("wa-content");
    win.destroy();
    win = null;
  }
  if (!win) {
    popupAccount = accountId;
    win = create("wa-content", { width: 940, height: 640, minWidth: 320, minHeight: 240 }, ses);
    const reveal = () => !win.isDestroyed() && present("wa-content");
    win.webContents.once("did-finish-load", reveal);
    setTimeout(() => !win.isDestroyed() && !win.isVisible() && reveal(), 4_000);
    guardNavigation(win.webContents, accountId, ses);
  } else {
    present("wa-content");
  }
  win.setTitle(`WhatsNow — ${new URL(url).hostname}`);
  win.loadURL(url).catch(() => {});
}

/** Settings and the lock screen: our own pages, never anything else. */
function openLocal(label, file, options) {
  const win = create(label, { frame: false, backgroundColor: look.panel, ...options });
  win.webContents.on("will-navigate", (event) => event.preventDefault());
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("dom-ready", () => win.webContents.insertCSS(
    "[data-tauri-drag-region]{-webkit-app-region:drag}" +
    "button,a,input,select{-webkit-app-region:no-drag}",
  ));
  win.loadFile(path.join(PAGES, file));
  return win;
}

function openSettings() {
  if (windows.has("settings")) return present("settings");
  settingsMayClose = false;
  const win = openLocal("settings", "index.html", {
    title: "WhatsNow — Settings",
    width: 760, height: 820, minWidth: 560, minHeight: 640,
    skipTaskbar: true, alwaysOnTop: look.alwaysOnTop,
  });
  // The page asks to be shown once it has its data (revealSettings).
  setTimeout(() => !win.isDestroyed() && !win.isVisible() && present("settings"), 4_000);
  win.on("minimize", () => win.setSkipTaskbar(false));
  win.on("focus", () => win.setSkipTaskbar(true));
  // Let the page save what is being typed first; a second request always closes.
  win.on("close", (event) => {
    rememberSize("settings", win);
    if (settingsMayClose || quitting) return;
    event.preventDefault();
    settingsMayClose = true;
    setTimeout(() => (settingsMayClose = false), 3_000);
    run(win, "closeWindow()");
  });
}

function showLock() {
  if (windows.has("lock")) return present("lock");
  const win = openLocal("lock", "lock.html", {
    title: "WhatsNow — Locked", width: 420, height: 540, resizable: false, alwaysOnTop: true,
  });
  win.once("ready-to-show", () => present("lock"));
  win.on("close", (event) => !quitting && event.preventDefault());
}

// ---- Sessions --------------------------------------------------------------

/** Electron answers with the home folder on systems without XDG user folders. */
function downloadsFolder() {
  const folder = app.getPath("downloads");
  if (path.resolve(folder) !== os.homedir()) return folder;
  const fallback = path.join(folder, "Downloads");
  fs.mkdirSync(fallback, { recursive: true });
  return fallback;
}

const ALLOWED = new Set([
  "media", "display-capture", "speaker-selection", "window-management", "fullscreen",
  "notifications", "clipboard-sanitized-write",
]);

function prepareSession(ses) {
  const trusted = (url) =>
    ["whatsapp", "call"].includes(classifyLink(url ?? "", look.hosts));
  ses.setPermissionRequestHandler((_page, permission, reply, details) =>
    reply(ALLOWED.has(permission) && trusted(details.requestingUrl)));
  ses.setPermissionCheckHandler((_page, permission, origin) =>
    ALLOWED.has(permission) && trusted(origin));
  ses.setDisplayMediaRequestHandler(shareScreen);
  ses.on("will-download", (_event, item) => {
    const taken = (file) => downloads.has(file) || fs.existsSync(file);
    const target = freePath(downloadsFolder(), item.getFilename(), taken);
    downloads.add(target);
    item.setSavePath(target);
    item.once("done", (_done, state) => {
      downloads.delete(target);
      if (state === "cancelled") return;
      if (state === "completed") {
        const name = locked ? "Your file" : path.basename(target);
        toast("Download complete", `${name} — saved to your Downloads folder.`);
      } else {
        toast("Download failed", "The file could not be downloaded. Please try again.");
      }
    });
  });
}

/** Wayland shows its own picker and returns one source; on X11 a menu asks. */
async function shareScreen(_request, reply) {
  let source;
  try {
    const sources = await desktopCapturer.getSources({ types: ["screen", "window"] });
    source = sources.length < 2 ? sources[0] : await new Promise((resolve) => {
      Menu.buildFromTemplate(sources.map((entry) => ({
        label: entry.name.slice(0, 80) || "Untitled window", click: () => resolve(entry),
      }))).popup({ callback: () => setImmediate(resolve) });
    });
  } catch {}
  try {
    reply(source ? { video: source } : {});
  } catch {} // Electron throws when nothing was chosen; the page is told no.
}

// ---- Desktop ---------------------------------------------------------------

function toast(title, body, details) {
  if (!Notification.isSupported()) return;
  const note = new Notification({ title, body, icon: path.join(ICONS, "128x128.png") });
  // Kept, or the click handler would be collected; the oldest go first.
  const entry = { note, ...details };
  notifications.add(entry);
  if (notifications.size > 100) notifications.delete(notifications.values().next().value);
  note.on("close", () => notifications.delete(entry));
  note.on("click", () => {
    if (details) send("notificationClick", details);
  });
  note.show();
}

function openUrl(url) {
  shell.openExternal(url).catch(() =>
    toast("Choose a browser", "The link could not be opened. Set a default browser and try again."));
}

function contextMenu(win, details) {
  const { editFlags, linkURL, misspelledWord, dictionarySuggestions, mediaType, isEditable } = details;
  const page = win.webContents;
  const items = [];
  if (misspelledWord) {
    for (const word of dictionarySuggestions) {
      items.push({ label: word, click: () => page.replaceMisspelling(word) });
    }
    items.push({
      label: "Add to dictionary",
      click: () => page.session.addWordToSpellCheckerDictionary(misspelledWord),
    }, { type: "separator" });
  }
  if (isEditable) items.push({ role: "cut", enabled: editFlags.canCut });
  if (isEditable || details.selectionText) items.push({ role: "copy", enabled: editFlags.canCopy });
  if (isEditable) items.push({ role: "paste", enabled: editFlags.canPaste }, { role: "selectAll" });
  if (/^https?:/.test(linkURL)) {
    items.push({
      label: "Copy link",
      click: () => require("electron").clipboard.writeText(linkURL),
    });
  }
  if (mediaType === "image") {
    items.push({ label: "Copy image", click: () => page.copyImageAt(details.x, details.y) });
  }
  if (items.length) Menu.buildFromTemplate(items).popup({ window: win });
}

function setShortcut(keys) {
  const register = (value) => {
    try {
      return globalShortcut.register(value, () => send("shortcut"));
    } catch {
      return false;
    }
  };
  const previous = shortcut;
  if (previous) globalShortcut.unregister(previous);
  shortcut = keys;
  if (!keys || register(keys)) return null;
  shortcut = previous && register(previous) ? previous : null;
  return `shortcut could not be registered: ${keys} is in use or blocked by the desktop`;
}

function setTray({ menu, tooltip, unread }) {
  if (!tray) {
    tray = new Tray(nativeImage.createFromPath(path.join(ICONS, "tray.png")));
    tray.on("click", () => send("tray", { id: "show" }));
  }
  tray.setToolTip(tooltip);
  tray.setContextMenu(Menu.buildFromTemplate(menu.map((entry) => entry
    ? { label: entry.label, click: () => send("tray", { id: entry.id }) }
    : { type: "separator" })));
  app.setBadgeCount(unread);
}

// ---- What Rust asks for ----------------------------------------------------

const operations = {
  openAccount,
  openSettings,
  showLock,
  tray: setTray,
  shortcut: ({ keys }) => setShortcut(keys),
  show: ({ label }) => present(label),
  hide: ({ label }) => windows.get(label)?.hide(),
  destroy({ label }) {
    const win = windows.get(label);
    if (!win) return;
    rememberSize(label, win);
    win.destroy();
  },
  removeAccount({ label, profile }) {
    windows.get(label)?.destroy();
    if (popupAccount && windows.has("wa-content")) windows.get("wa-content").destroy();
    operations.clearNotifications({ accountId: label.slice(3) });
    delete sizes[label];
    chatSession(profile).clearStorageData().catch(() => {});
  },
  reload: ({ label }) => windows.get(label)?.webContents.reload(),
  title: ({ label, title }) => windows.get(label)?.setTitle(title),
  run: ({ label, script: text }) => run(windows.get(label), text),
  revealSettings({ later }) {
    if (later) restore.add("settings");
    else present("settings");
  },
  window({ label, action }) {
    const win = windows.get(label);
    if (!win) return;
    if (action === "minimize") win.minimize();
    else if (action === "toggle_maximize") win.isMaximized() ? win.unmaximize() : win.maximize();
    else {
      settingsMayClose = true;
      win.close();
    }
  },
  look(next) {
    look = next;
    nativeTheme.themeSource = next.light ? "light" : "dark";
    for (const [label, win] of windows) {
      if (isAccount(label)) {
        win.setBackgroundColor(next.background);
        run(win, next.chatScript);
      }
      if (isAccount(label) || label === "settings") win.setAlwaysOnTop(next.alwaysOnTop);
    }
  },
  lock() {
    locked = true;
    restore = new Set();
    for (const [label, win] of windows) {
      if (label === "lock") continue;
      if (win.isVisible() || win.isMinimized()) restore.add(label);
      win.hide();
    }
  },
  unlock() {
    locked = false;
    windows.get("lock")?.destroy();
    for (const label of restore) present(label, false);
    // The chat is raised next; Settings goes back on top of it.
    if (restore.has("settings")) setImmediate(() => present("settings"));
    restore = new Set();
  },
  notify: ({ title, body, accountId, chatKey, route }) =>
    toast(title, body, { accountId, chatKey, route }),
  clearNotifications({ accountId, chatKey }) {
    for (const entry of notifications) {
      if (entry.accountId === accountId && (!chatKey || entry.chatKey === chatKey)) {
        entry.note.close();
        notifications.delete(entry);
      }
    }
  },
  // WhatsApp ignores clicks made by scripts, so the click comes from the window.
  click({ label, x, y }) {
    const page = windows.get(label)?.webContents;
    const zoom = page?.getZoomFactor() ?? 1;
    const at = { x: Math.round(x * zoom), y: Math.round(y * zoom), button: "left", clickCount: 1 };
    page?.sendInputEvent({ type: "mouseDown", ...at });
    page?.sendInputEvent({ type: "mouseUp", ...at });
  },
  openUrl: ({ url }) => openUrl(url),
  quit: () => app.quit(),
  async relaunch() {
    const chats = [...windows].filter(([label]) => isAccount(label)).map(([, win]) => win);
    await Promise.allSettled(chats.map((win) => win.webContents.session.clearStorageData()));
    app.relaunch({ execPath: COMMAND, args: app.isPackaged ? COMMAND_ARGS : [app.getAppPath()] });
    app.quit();
  },
};

function apply(actions) {
  const warnings = [];
  for (const { op, ...details } of actions) {
    try {
      const warning = operations[op](details);
      if (typeof warning === "string") warnings.push(warning);
    } catch (error) {
      console.error(`whatsnow: ${op} failed:`, error);
    }
  }
  return warnings;
}

// ---- Pages -----------------------------------------------------------------

const allowed = (event) => {
  const frame = event.senderFrame;
  const top = Boolean(frame) && frame === event.sender.mainFrame;
  return mayInvoke(labelOf(event.sender), frame?.url, top, PAGES);
};

ipcMain.on("whatsnow:boot", (event) => {
  const label = labelOf(event.sender);
  const ours = allowed(event);
  let scripts = [];
  if (ours && isAccount(label)) scripts = [...CHAT_SCRIPTS, look.chatScript];
  else if (ours && label !== "wa-content") scripts = [look.panelScript];
  // A call window asks before Electron has introduced it, so it has no label yet.
  else if (!label || label.startsWith("wa-call-")) scripts = CALL_SCRIPTS;
  event.returnValue = { scripts, invoke: ours && !/^wa-(call-|content)/.test(label) };
});

ipcMain.handle("whatsnow:invoke", async (event, command, args) => {
  if (!allowed(event)) return { error: "forbidden" };
  try {
    const label = labelOf(event.sender);
    return { value: await backend.request("invoke", { facts: facts(), label, command, args }) };
  } catch (error) {
    return { error: String(error) };
  }
});

ipcMain.handle("whatsnow:maximized", (event) =>
  BrowserWindow.fromWebContents(event.sender)?.isMaximized() ?? false);

// ---- Start and stop --------------------------------------------------------

function fatal(message) {
  if (quitting) return;
  quitting = true;
  dialog.showErrorBox("WhatsNow has to close", message);
  app.exit(1);
}

if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on("second-instance", (_event, argv) => {
    if (backend) send("secondStart", { args: argv.slice(1) });
  });
  app.on("before-quit", () => {
    if (quitting) return;
    quitting = true;
    saveSizes();
    backend?.stop();
  });
  app.on("window-all-closed", () => {}); // WhatsNow lives in the tray

  app.whenReady().then(async () => {
    // Never visible; it only provides the zoom, reload and full-screen keys.
    Menu.setApplicationMenu(Menu.buildFromTemplate([{
      label: "View",
      submenu: [
        { role: "zoomIn" }, { role: "zoomIn", accelerator: "CommandOrControl+=" },
        { role: "zoomOut" }, { role: "resetZoom" }, { role: "reload" }, { role: "togglefullscreen" },
      ],
    }]));
    backend = new Backend(BACKEND, [CONFIG, DATA, AUTOSTART, COMMAND, ...COMMAND_ARGS], {
      apply,
      onExit: () => fatal("Its background service stopped. Please start WhatsNow again."),
    });
    await backend.request("start", { args: process.argv.slice(1) });
    setInterval(() => send("idle", { seconds: powerMonitor.getSystemIdleTime() }), 5_000);
  }).catch((error) => fatal(String(error)));
}
