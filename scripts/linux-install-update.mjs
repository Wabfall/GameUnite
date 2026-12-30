#!/usr/bin/env node
// What a Linux user lives through, with the published files, on a computer that has never had
// GameUnite:
//
//   dbus-run-session -- xvfb-run -a node scripts/linux-install-update.mjs [--from 0.5.0-rc.10] [--to 0.5.0-rc.11]
//
// 1. the AppImage of `--from` (the release before) starts from a folder of the user's own;
// 2. Settings › About finds the update to `--to` (the newest release) and installs it;
// 3. the AppImage is the published one, and GameUnite starts again with the settings it had.
//
// The window is WebKitGTK's, without a debugging port: the buttons are pressed through Linux's
// accessibility (scripts/linux-press.py). Up to 0.5.0-rc.10, GameUnite closed after an update
// without starting again: those are opened by hand, as their users have to. It only runs where there
// is no GameUnite (a CI runner). The updater's own signature check is part of the test.
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { CLOSES_AFTER_UPDATE } from "./macos-install-update.mjs";
import { parseArgs, patiently, pick, RELEASES } from "./windows-install-update.mjs";

const DATA = join(process.env.XDG_CONFIG_HOME || join(homedir(), ".config"), "gameunite");
const PRESS = join(dirname(fileURLToPath(import.meta.url)), "linux-press.py");
const FILE = "_amd64.AppImage";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (what) => console.log(`ok - ${what}`);

const running = () => spawnSync("pgrep", ["-x", "gameunite"], { encoding: "utf8" }).stdout.split(/\s+/).filter(Boolean);
const sha256 = (data) => createHash("sha256").update(data).digest("hex");

async function download(url) {
  const got = await fetch(url);
  if (!got.ok) throw new Error(`${url}: ${got.status}`);
  return Buffer.from(await got.arrayBuffer());
}

async function main() {
  const versions = parseArgs(process.argv.slice(2));
  if (process.platform !== "linux") throw new Error("Linux only");
  if (existsSync(DATA)) throw new Error(`${DATA} is there: GameUnite is already on this computer`);
  const headers = process.env.GITHUB_TOKEN ? { authorization: `Bearer ${process.env.GITHUB_TOKEN}` } : {};
  const list = await fetch(RELEASES, { headers });
  if (!list.ok) throw new Error(`GitHub's list of releases: ${list.status}`);
  const releases = await list.json();
  const { from, to, setup } = pick(releases, versions, FILE);
  console.log(`# from ${from} to ${to}`);
  const newest = releases.find((r) => r.tag_name === `v${to}`).assets.find((a) => a.name.endsWith(FILE));
  const wanted = sha256(await download(newest.browser_download_url));

  const dir = mkdtempSync(join(tmpdir(), "gu-install-"));
  const app = join(dir, "GameUnite.AppImage");
  writeFileSync(app, await download(setup));
  chmodSync(app, 0o755);
  // Settings of its own to find again after the update; with them, the setup is behind.
  mkdirSync(DATA, { recursive: true });
  const settings = join(DATA, "settings.json");
  writeFileSync(settings, JSON.stringify({ language: "en", interface: { startFullscreen: false, uiSounds: false } }));

  const start = async () => {
    const out = openSync(join(dir, "out.log"), "a");
    spawn(app, [], { detached: true, stdio: ["ignore", out, out] }).unref();
    await sleep(8000);
  };
  const seen = (pid) => {
    const r = spawnSync("python3", [PRESS, pid, "list"], { encoding: "utf8", timeout: 60_000 });
    return `${r.stdout}${r.stderr}`;
  };
  /** Presses a button once it is there. */
  const hit = async (label) => {
    const end = Date.now() + 60_000;
    while (Date.now() < end) {
      const [pid] = running();
      if (pid && spawnSync("python3", [PRESS, pid, "press", label], { timeout: 60_000 }).status === 0)
        return sleep(1500);
      await sleep(1000);
    }
    const [pid] = running();
    throw new Error(
      `no button "${label}" in the window:\n${pid ? seen(pid) : "GameUnite is closed"}\n${readFileSync(join(dir, "out.log"), "utf8")}`,
    );
  };

  await start();
  const before = running();
  if (!before.length) throw new Error(`${from} does not start:\n${readFileSync(join(dir, "out.log"), "utf8")}`);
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
  const installed = () => existsSync(app) && sha256(readFileSync(app)) === wanted;
  const done = () => installed() && (byHand ? !running().length : again());
  while (Date.now() < end && !done()) await sleep(3000);
  if (!installed()) throw new Error(`the AppImage is not the one of ${to}:\n${running().map(seen).join("\n")}`);
  if (byHand) {
    if (running().length) throw new Error(`${from} should have closed`);
    await start();
  }
  if (!again()) throw new Error("GameUnite did not start again after the update");
  say(`it installs ${to}${byHand ? ", which opens" : " and starts again"}`);

  await hit("Settings");
  await hit("About");
  if (!seen(again()).includes(to)) throw new Error(`Settings › About should say ${to}:\n${seen(again())}`);
  if (JSON.parse(readFileSync(settings, "utf8")).language !== "en") throw new Error("the settings were lost");
  say("the new version has the settings of the one before");
  spawnSync("pkill", ["-x", "gameunite"]);
}

if (process.argv[1] === fileURLToPath(import.meta.url))
  main().catch((e) => {
    console.error(`not ok - ${e.message}`);
    process.exit(1);
  });
