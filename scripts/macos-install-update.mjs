#!/usr/bin/env node
// What a Mac user lives through, with the published files, on a Mac that has never had GameUnite:
//
//   node scripts/macos-install-update.mjs [--from 0.5.0-rc.10] [--to 0.5.0-rc.11]
//
// 1. the DMG of `--from` (the release before) holds the app, which goes to /Applications and starts;
// 2. Settings › About finds the update to `--to` (the newest release) and installs it;
// 3. GameUnite starts again in that version, with the settings it had.
//
// The window is WebKit's, without a debugging port: the buttons are pressed through macOS's
// accessibility (scripts/macos-press.swift). Up to 0.5.0-rc.10, GameUnite closed after an update
// without starting again: those are opened by hand, as their users have to. It installs GameUnite for good, so it only runs where
// there is none (a CI runner). The updater's own signature check is part of the test.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs, patiently, pick, RELEASES } from "./windows-install-update.mjs";

const APP = "/Applications/GameUnite.app";
const DATA = join(homedir(), "Library/Application Support/GameUnite");
/** The versions that did not start again after an update, on macOS and Linux. */
export const CLOSES_AFTER_UPDATE = /^0\.([0-4]\.|5\.0-rc\.([1-9]|10)$)/;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (what) => console.log(`ok - ${what}`);

function run(cmd, args, timeout = 120_000) {
  const r = spawnSync(cmd, args, { encoding: "utf8", timeout });
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")}: ${r.stderr || r.error || r.status}`);
  return r.stdout.trim();
}

const version = () => run("/usr/libexec/PlistBuddy", ["-c", "Print CFBundleShortVersionString", join(APP, "Contents/Info.plist")]);
const running = () => spawnSync("pgrep", ["-f", `${APP}/Contents/MacOS/`], { encoding: "utf8" }).stdout.split(/\s+/).filter(Boolean);

async function main() {
  const versions = parseArgs(process.argv.slice(2));
  if (process.platform !== "darwin") throw new Error("macOS only");
  for (const there of [APP, DATA]) if (existsSync(there)) throw new Error(`${there} is there: GameUnite is already on this Mac`);
  const headers = process.env.GITHUB_TOKEN ? { authorization: `Bearer ${process.env.GITHUB_TOKEN}` } : {};
  const list = await fetch(RELEASES, { headers });
  if (!list.ok) throw new Error(`GitHub's list of releases: ${list.status}`);
  const { from, to, setup } = pick(await list.json(), versions, "_universal.dmg");
  console.log(`# from ${from} to ${to}`);

  const dir = mkdtempSync(join(tmpdir(), "gu-install-"));
  const press = join(dir, "press");
  run("swiftc", ["-O", "-o", press, join(dirname(fileURLToPath(import.meta.url)), "macos-press.swift")], 300_000);
  const download = await fetch(setup);
  if (!download.ok) throw new Error(`${setup}: ${download.status}`);
  writeFileSync(join(dir, "GameUnite.dmg"), Buffer.from(await download.arrayBuffer()));
  const volume = join(dir, "volume");
  run("hdiutil", ["attach", join(dir, "GameUnite.dmg"), "-nobrowse", "-mountpoint", volume]);
  run("cp", ["-R", join(volume, "GameUnite.app"), "/Applications/"]);
  run("hdiutil", ["detach", volume]);
  if (version() !== from) throw new Error(`the DMG of ${from} holds ${version()}`);
  say(`the DMG of ${from} holds the app`);

  // Settings of its own to find again after the update; with them, the setup is behind.
  mkdirSync(DATA, { recursive: true });
  const settings = join(DATA, "settings.json");
  writeFileSync(settings, JSON.stringify({ language: "en", interface: { startFullscreen: false, uiSounds: false } }));

  const seen = (pid) => spawnSync(press, [pid, "list"], { encoding: "utf8", timeout: 60_000 }).stdout ?? "";
  /** Presses a button once it is there. */
  const hit = async (label) => {
    const end = Date.now() + 60_000;
    while (Date.now() < end) {
      if (spawnSync(press, [running()[0], "press", label], { timeout: 60_000 }).status === 0) return sleep(1500);
      await sleep(1000);
    }
    throw new Error(`no button "${label}" in the window:\n${seen(running()[0])}`);
  };

  run("open", ["-a", APP]);
  await sleep(8000);
  const before = running();
  if (!before.length) throw new Error(`${from} does not start`);
  await hit("Settings");
  await hit("About");
  say(`${from} starts, and its settings open`);
  const offer = `GameUnite ${to} is available`;
  const answer = await patiently(async () => {
    await hit("Check for an update");
    const window = seen(before[0]);
    const refused = window.match(/Could not check for updates.*/);
    if (refused) throw new Error(refused[0]);
    return window;
  });
  if (!answer.includes(offer)) throw new Error(`${from} should be offered ${to}:\n${answer}`);
  say(`${from} is offered ${to}`);

  await hit("Install");
  const end = Date.now() + 240_000;
  const again = () => running().find((id) => !before.includes(id));
  const byHand = CLOSES_AFTER_UPDATE.test(from);
  const done = () => version() === to && (byHand ? !running().length : again());
  while (Date.now() < end && !done()) await sleep(3000);
  if (version() !== to) throw new Error(`the update should have installed ${to}, ${version()} is there:\n${seen(before[0])}`);
  if (byHand) {
    if (running().length) throw new Error(`${from} should have closed`);
    run("open", ["-a", APP]);
    await sleep(8000);
  }
  if (!again()) throw new Error("GameUnite did not start again after the update");
  say(`it installs ${to}${byHand ? ", which opens" : " and starts again"}`);

  await hit("Settings");
  await hit("About");
  if (!seen(again()).includes(to)) throw new Error(`Settings › About should say ${to}:\n${seen(again())}`);
  if (JSON.parse(readFileSync(settings, "utf8")).language !== "en") throw new Error("the settings were lost");
  say("the new version has the settings of the one before");
  spawnSync("pkill", ["-f", `${APP}/Contents/MacOS/`]);
}

if (process.argv[1] === fileURLToPath(import.meta.url))
  main().catch((e) => {
    console.error(`not ok - ${e.message}`);
    process.exit(1);
  });
