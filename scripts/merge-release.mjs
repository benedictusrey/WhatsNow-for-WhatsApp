// Checks that a folder holds exactly the three WhatsNow installers of one
// version and writes checksums.sha256. Maintained solely by @benedictusrey.
// Usage: node scripts/merge-release.mjs dist/release
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";

const folder = process.argv[2];
if (!folder) throw new Error("usage: node scripts/merge-release.mjs FOLDER");
const version = readFileSync(new URL("../VERSION", import.meta.url), "utf8").trim();
const manifest = "checksums.sha256";
const installers = {
  [`WhatsNow_${version}_windows_x64-setup.exe`]: (file) => file.toString("latin1", 0, 2) === "MZ",
  [`WhatsNow_${version}_macos_universal.dmg`]:
    (file) => file.length > 512 && file.toString("latin1", file.length - 512, file.length - 508) === "koly",
  [`WhatsNow_${version}_linux_x86_64.AppImage`]:
    (file) => file.toString("latin1", 1, 4) === "ELF" && file.toString("latin1", 8, 10) === "AI",
};

const problems = readdirSync(folder)
  .filter((name) => name !== manifest && !(name in installers))
  .map((name) => `unexpected file: ${name}`);
const lines = [];
for (const [name, isInstaller] of Object.entries(installers)) {
  const file = path.join(folder, name);
  if (!statSync(file, { throwIfNoEntry: false })?.isFile()) {
    problems.push(`missing: ${name}`);
    continue;
  }
  const content = readFileSync(file);
  if (!isInstaller(content)) problems.push(`not a real installer: ${name}`);
  lines.push(`${createHash("sha256").update(content).digest("hex")}  ${name}\n`);
}
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
writeFileSync(path.join(folder, manifest), lines.join(""));
console.log(lines.join(""));
