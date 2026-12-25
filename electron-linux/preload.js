// WhatsNow for Linux: gives each page the same `invoke` the Tauri builds offer.
// Rust decides which window may call what; the main process checks the origin.
// Authored and maintained solely by @benedictusrey.
"use strict";

const { contextBridge, ipcRenderer, webFrame } = require("electron");

const { scripts, invoke } = ipcRenderer.sendSync("whatsnow:boot");

if (invoke) {
  contextBridge.exposeInMainWorld("__TAURI__", {
    core: {
      invoke: async (command, args) => {
        const reply = await ipcRenderer.invoke("whatsnow:invoke", String(command), args ?? {});
        if ("error" in reply) throw reply.error;
        return reply.value;
      },
    },
    window: {
      getCurrentWindow: () => ({ isMaximized: () => ipcRenderer.invoke("whatsnow:maximized") }),
    },
  });
}
for (const script of scripts) webFrame.executeJavaScript(script);
