// WhatsNow window strip regression, maintained by @benedictusrey.
// The strip must stay on top, keep WhatsApp below it, send only its three
// actions, and survive a page that replaces its own root.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { chromium } from "playwright";

const strip = await readFile(new URL("../src-tauri/resources/titlebar.js", import.meta.url), "utf8");
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 900, height: 600 } });
  await page.route("**/*", (route) =>
    route.fulfill({
      contentType: "text/html",
      body: `<!doctype html><style>body{margin:0}#app{position:absolute;top:0;width:100%;height:100%}</style>
        <div id="app"></div><div id="viewer" class="xixxii4 x13vifvy" style="height:100%;width:100%"></div>`,
    }));
  await page.addInitScript({
    content: `window.sent=[];window.__TAURI__={core:{invoke:async(c,a)=>{sent.push([c,a.action])}}};${strip}`,
  });
  await page.goto("https://web.whatsapp.com/");
  const box = (selector) => page.locator(selector).evaluate((el) => {
    const { x, y, width, height } = el.getBoundingClientRect();
    return [x, y, width, height];
  });
  assert.deepEqual(await box("#whatsnow-titlebar"), [0, 0, 900, 32]);
  assert.deepEqual(await box("#app"), [0, 32, 900, 568]);
  assert.deepEqual(await page.evaluate(() => {
    const viewer = document.getElementById("viewer");
    viewer.style.position = "fixed";
    const { y, height } = viewer.getBoundingClientRect();
    return [y, height];
  }), [32, 568], "WhatsApp's full-window layers start below the strip");

  for (const name of ["Minimize", "Maximize window", "Close"]) {
    await page.getByRole("button", { name, exact: true }).click();
  }
  assert.deepEqual(await page.evaluate(() => sent), [
    ["window_control", "minimize"],
    ["window_control", "toggle_maximize"],
    ["window_control", "close"],
  ]);
  await page.evaluate(() => window.__whatsnowTitlebar.update({ title: "Work <b>1</b>", maximized: true }));
  assert.equal(await page.locator("#whatsnow-titlebar span").textContent(), "Work <b>1</b>");
  assert.equal(await page.getByRole("button", { name: "Restore window" }).count(), 1);

  await page.evaluate(() => {
    const root = document.createElement("html");
    root.innerHTML = "<body><div id='app'></div></body>";
    document.replaceChild(root, document.documentElement);
  });
  await page.waitForSelector("#whatsnow-titlebar");

  await page.goto("https://example.com/");
  assert.equal(await page.locator("#whatsnow-titlebar").count(), 0, "only on WhatsApp");
  console.log("Window strip: placement, actions, state and remount PASS");
} finally {
  await browser.close();
}
