// WhatsNow for Linux: small rules without Electron, so they can be tested.
// Authored and maintained solely by @benedictusrey.
"use strict";

const fs = require("node:fs");
const path = require("node:path");

const CHAT_ORIGIN = "https://web.whatsapp.com";

function parse(url) {
  try {
    return new URL(url);
  } catch {
    return null;
  }
}

/** Where a link belongs: "call", "whatsapp", "browser" or "refuse". */
function classifyLink(url, whatsappHosts) {
  const link = parse(url);
  if (!link) return "refuse";
  if (whatsappHosts.includes(link.hostname)) {
    if (link.protocol !== "https:") return link.protocol === "http:" ? "browser" : "refuse";
    const call = link.hostname === "call.whatsapp.com" ||
      (link.origin === CHAT_ORIGIN && /^\/call(\/|$)/.test(link.pathname));
    return call ? "call" : "whatsapp";
  }
  return ["http:", "https:", "mailto:"].includes(link.protocol) ? "browser" : "refuse";
}

/** Whether a frame may talk to Rust under this window label. */
function mayInvoke(label, url, isTopFrame, pagesDir) {
  const page = parse(url);
  if (!label || !isTopFrame || !page) return false;
  if (label !== "settings" && label !== "lock") return page.origin === CHAT_ORIGIN;
  const file = label === "settings" ? "index.html" : "lock.html";
  return page.protocol === "file:" &&
    path.normalize(decodeURIComponent(page.pathname)) === path.join(pagesDir, file);
}

/** A free path in `folder`: "a.pdf", then "a (1).pdf", ... */
function freePath(folder, name, taken = fs.existsSync) {
  const safe = path.basename(name.replace(/\0/g, "")).replace(/^\.+$/, "") || "download";
  const { name: stem, ext } = path.parse(safe);
  for (let n = 0; ; n += 1) {
    const candidate = path.join(folder, n ? `${stem} (${n})${ext}` : safe);
    if (!taken(candidate)) return candidate;
  }
}

/** Fit a call window into the work area of the monitor its chat is on. */
function fitCall(features, area) {
  const wanted = Object.fromEntries(
    String(features).split(",").map((part) => part.trim().split("=")),
  );
  const clamp = (value, fallback, low, high) => {
    const number = Number.parseFloat(value);
    return Math.round(Math.min(high, Math.max(low, Number.isFinite(number) ? number : fallback)));
  };
  const width = clamp(wanted.width || wanted.innerWidth, 940, 320, Math.max(320, area.width - 16));
  const height =
    clamp(wanted.height || wanted.innerHeight, 640, 240, Math.max(240, area.height - 48));
  const right = Math.max(0, area.width - width);
  const bottom = Math.max(0, area.height - height);
  return {
    width,
    height,
    x: area.x + clamp(wanted.left, right / 2, 0, right),
    y: area.y + clamp(wanted.top, bottom / 2, 0, bottom),
  };
}

module.exports = { CHAT_ORIGIN, classifyLink, fitCall, freePath, mayInvoke };
