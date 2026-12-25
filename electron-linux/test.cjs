// Authored and maintained solely by @benedictusrey.
"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const { classifyLink, fitCall, freePath, mayInvoke } = require("./lib");
const { Backend } = require("./backend");

const HOSTS = ["web.whatsapp.com", "call.whatsapp.com", "www.whatsapp.com"];

test("links go to a call window, WhatsApp, the browser or nowhere", () => {
  const cases = {
    "https://call.whatsapp.com/voice/x": "call",
    "https://web.whatsapp.com/call/1": "call",
    "https://web.whatsapp.com/caller": "whatsapp",
    "https://www.whatsapp.com/legal": "whatsapp",
    "http://web.whatsapp.com/": "browser",
    "https://web.whatsapp.com.evil.test/": "browser",
    "https://example.com/": "browser",
    "mailto:a@example.com": "browser",
    "file:///etc/passwd": "refuse",
    "file://web.whatsapp.com/etc/passwd": "refuse",
    "javascript:alert(1)": "refuse",
    "whatsapp://send": "refuse",
    "": "refuse",
  };
  for (const [url, kind] of Object.entries(cases)) assert.equal(classifyLink(url, HOSTS), kind, url);
});

test("only the right page in the top frame may talk to Rust", () => {
  const pages = path.resolve("/opt/a b/settings-ui");
  const file = (name) => require("node:url").pathToFileURL(path.join(pages, name)).href;
  assert.ok(mayInvoke("wa-default", "https://web.whatsapp.com/x", true, pages));
  assert.ok(!mayInvoke("wa-default", "https://web.whatsapp.com/x", false, pages));
  assert.ok(!mayInvoke("wa-default", "https://www.whatsapp.com/", true, pages));
  assert.ok(!mayInvoke("", "https://web.whatsapp.com/", true, pages));
  assert.ok(!mayInvoke("settings", "https://web.whatsapp.com/", true, pages));
  if (process.platform !== "win32") {
    assert.ok(mayInvoke("settings", file("index.html"), true, pages));
    assert.ok(mayInvoke("lock", file("lock.html"), true, pages));
    assert.ok(!mayInvoke("lock", file("index.html"), true, pages));
  }
});

test("a download never overwrites a file or leaves its folder", () => {
  const taken = new Set(["a.pdf", "a (1).pdf"].map((name) => path.join("/d", name)));
  const pick = (name) => freePath("/d", name, (file) => taken.has(file));
  assert.equal(pick("a.pdf"), path.join("/d", "a (2).pdf"));
  assert.equal(pick("../../etc/b.txt"), path.join("/d", "b.txt"));
  assert.equal(pick(".."), path.join("/d", "download"));
  assert.equal(pick(""), path.join("/d", "download"));
});

test("a call window stays on its monitor", () => {
  const area = { x: 1920, y: 0, width: 1280, height: 720 };
  assert.deepEqual(fitCall("", area), { width: 940, height: 640, x: 2090, y: 40 });
  assert.deepEqual(fitCall("width=9999,height=9999,left=-50,top=9999", area),
    { width: 1264, height: 672, x: 1920, y: 48 });
});

test("answers reach their request, warnings are joined and a stop fails the rest", async () => {
  const echo = `
    const rl = require("readline").createInterface({ input: process.stdin });
    rl.on("line", (l) => { const { id, method } = JSON.parse(l);
      if (method === "die") process.exit(1);
      console.log(JSON.stringify(method === "bad"
        ? { id, error: "no", actions: [] } : { id, value: null, actions: [{ op: method }] })); });`;
  let exited;
  const stopped = new Promise((resolve) => (exited = resolve));
  const backend = new Backend(process.execPath, ["-e", echo], {
    apply: (actions) => actions.map(({ op }) => `warned: ${op}`),
    onExit: exited,
  });
  assert.equal(await backend.request("x", {}), "warned: x");
  await assert.rejects(backend.request("bad", {}), (error) => error === "no");
  await assert.rejects(backend.request("die", {}), (error) => error === "WhatsNow is closing.");
  await stopped;
});
