#!/usr/bin/env node
// Merges the updater manifest parts of the release jobs (updater/windows.json, darwin.json,
// linux.json: `{ version, platforms }`) into the one `latest.json` tauri-plugin-updater reads.
//
//   node .github/scripts/merge-latest.mjs <parts folder> <out file>
//
// Refuses parts of different versions, the same platform twice, or an entry without its
// signature or URL: a broken manifest would offer a broken update to every installed copy.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [dir, out] = process.argv.slice(2);
if (!dir || !out) {
  console.error("usage: merge-latest.mjs <parts folder> <out file>");
  process.exit(2);
}
const fail = (msg) => {
  console.error(msg);
  process.exit(1);
};

const files = readdirSync(dir).filter((f) => f.endsWith(".json")).sort();
if (!files.length) fail(`no manifest part in ${dir}`);
let version = null;
const platforms = {};
for (const f of files) {
  const part = JSON.parse(readFileSync(join(dir, f), "utf8"));
  if (!part.version) fail(`${f}: no version`);
  if (version && part.version !== version) fail(`${f}: version ${part.version}, others ${version}`);
  version = part.version;
  for (const [key, entry] of Object.entries(part.platforms ?? {})) {
    if (platforms[key]) fail(`${f}: ${key} is already in another part`);
    if (!entry?.signature || !entry?.url) fail(`${f}: ${key} needs a signature and a url`);
    platforms[key] = { signature: entry.signature, url: entry.url };
  }
}
const latest = { version, notes: `GameUnite ${version}`, pub_date: new Date().toISOString(), platforms };
writeFileSync(out, JSON.stringify(latest, null, 2) + "\n");
console.log(`latest.json: ${version}, ${Object.keys(platforms).sort().join(", ")}`);
