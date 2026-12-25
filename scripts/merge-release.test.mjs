// Maintained by @benedictusrey.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

const version = readFileSync(new URL("../VERSION", import.meta.url), "utf8").trim();
const folder = mkdtempSync(path.join(tmpdir(), "whatsnow-release-"));
const put = (name, content) => writeFileSync(path.join(folder, name), content);
const merge = () => spawnSync(process.execPath,
  [path.join(import.meta.dirname, "merge-release.mjs"), folder],
  { encoding: "utf8" });
const manifest = path.join(folder, "checksums.sha256");
const windows = `WhatsNow_${version}_windows_x64-setup.exe`;
const macos = `WhatsNow_${version}_macos_universal.dmg`;
const linux = `WhatsNow_${version}_linux_x86_64.AppImage`;
try {
  put(windows, "MZ...");
  put(linux, "\x7fELF\x02\x01\x01\x00AI\x02");
  let result = merge();
  assert.equal(result.status, 1);
  assert.match(result.stderr, /missing: .*\.dmg/);
  assert.ok(!existsSync(manifest), "no manifest for an incomplete release");

  put(macos, "");
  assert.match(merge().stderr, /not a real installer: .*\.dmg/);

  put(macos, "koly".padEnd(512).padStart(600));
  put("WhatsNow_1.0.0_windows_x64-setup.exe", "MZ");
  assert.match(merge().stderr, /unexpected file: WhatsNow_1\.0\.0/);
  rmSync(path.join(folder, "WhatsNow_1.0.0_windows_x64-setup.exe"));

  result = merge();
  assert.equal(result.status, 0, result.stderr);
  const lines = readFileSync(manifest, "utf8").trim().split("\n");
  assert.deepEqual(lines.map((line) => line.split("  ")[1]), [windows, macos, linux]);
  assert.ok(lines.every((line) => /^[0-9a-f]{64}  /.test(line)));
  assert.equal(merge().status, 0, "running it again is fine");
} finally {
  rmSync(folder, { recursive: true, force: true });
}
console.log("release merge tests passed");
