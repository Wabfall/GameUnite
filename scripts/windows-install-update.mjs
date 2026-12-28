#!/usr/bin/env node
// What a Windows user lives through, with the published files, on a PC that has never had GameUnite:
//
//   node scripts/windows-install-update.mjs [--from 0.5.0-rc.10] [--to 0.5.0-rc.11]
//
// 1. the installer of `--from` (the release before) installs without an administrator;
// 2. its first start opens the setup, and the home once the setup is gone through;
// 3. GameUnite finds the update to `--to` (the newest release), installs it and starts again;
// 4. the new version opens on the home: what was set up is still there.
//
// It installs GameUnite for good, so it only runs where there is none (a CI runner). The updater's
// own signature check is part of the test: a file signed with another key does not install.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { press, SCREEN } from "./android-first-start.mjs";

export const RELEASES = "https://api.github.com/repos/Wabfall/GameUnite/releases?per_page=30";
const PORT = 9333;

export function parseArgs(argv) {
  const opts = { from: null, to: null };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--from" || argv[i] === "--to") opts[argv[i].slice(2)] = argv[++i]?.replace(/^v/, "") ?? null;
    else throw new Error(`unexpected argument ${argv[i]}`);
  }
  return opts;
}

/** The two versions of the test and the first one's installer, from GitHub's list (newest first). */
export function pick(releases, { from, to }, installer = "_x64-setup.exe") {
  const setup = (r) => r.assets.find((a) => a.name.endsWith(installer))?.browser_download_url;
  const usable = releases.filter((r) => !r.draft && setup(r));
  const at = (v) => usable.findIndex((r) => r.tag_name === `v${v}`);
  const target = to ? at(to) : 0;
  const first = from ? at(from) : target + 1;
  if (target < 0 || !usable[target]) throw new Error(`no published installer for ${to ?? "any version"}`);
  if (first <= target || !usable[first]) throw new Error(`no published version before ${usable[target].tag_name}`);
  const version = (r) => r.tag_name.replace(/^v/, "");
  return { from: version(usable[first]), to: version(usable[target]), setup: setup(usable[first]) };
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * Asks again while `ask` throws. GameUnite reads GitHub's list without an account, which GitHub
 * allows 60 times an hour per address, and the machines of a CI share theirs.
 */
export async function patiently(ask, { tries = 10, wait = 60_000, list = RELEASES } = {}) {
  for (let left = tries - 1; ; left--) {
    try {
      return await ask();
    } catch (e) {
      const { status } = await fetch(list).catch((e) => ({ status: e.message }));
      const why = `${e.message} (GitHub's list, without an account, from this machine: ${status})`;
      if (left <= 0) throw new Error(why);
      console.log(`# asked again in ${wait / 1000} s: ${why}`);
      await sleep(wait);
    }
  }
}

const say = (what) => console.log(`ok - ${what}`);

function powershell(script) {
  const r = spawnSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8", timeout: 60_000 });
  return `${r.stdout}`.trim();
}

async function evaluate(expression) {
  const signal = AbortSignal.timeout(60_000);
  const pages = await (await fetch(`http://127.0.0.1:${PORT}/json`, { signal })).json();
  const page = pages.find((p) => p.type === "page" && p.url !== "about:blank");
  if (!page) throw new Error("no page in the webview yet");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  try {
    return await new Promise((resolve, reject) => {
      signal.onabort = () => reject(new Error("the webview did not answer"));
      ws.onerror = () => reject(new Error("the webview closed the connection"));
      ws.onclose = () => reject(new Error("the webview closed the connection"));
      ws.onopen = () =>
        ws.send(
          JSON.stringify({
            id: 1,
            method: "Runtime.evaluate",
            params: { expression, awaitPromise: true, returnByValue: true },
          }),
        );
      ws.onmessage = (m) => {
        const { result } = JSON.parse(m.data);
        if (result?.exceptionDetails)
          reject(new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text));
        else resolve(result?.result?.value);
      };
    });
  } finally {
    ws.close();
  }
}

/** Waits for the setup or the home, whichever comes first, and for it to stay. */
async function opened() {
  let last = "nothing";
  const end = Date.now() + 120_000;
  while (Date.now() < end) {
    try {
      const now = await evaluate(SCREEN);
      if (now !== "other" && now === last) return now;
      last = now;
    } catch (e) {
      last = e.message;
    }
    await sleep(3000);
  }
  throw new Error(`neither the setup nor the home after 2 minutes (${last})`);
}

const invoke = (command) => `window.__TAURI_INTERNALS__.invoke("${command}")`;

async function main() {
  const versions = parseArgs(process.argv.slice(2));
  if (process.platform !== "win32") throw new Error("Windows only");
  const dir = join(process.env.LOCALAPPDATA, "GameUnite");
  const exe = join(dir, "gameunite.exe");
  // It installs for good and goes through the setup: never on someone's PC.
  if (existsSync(dir)) throw new Error(`${dir} is there: GameUnite is already installed on this PC`);
  const headers = process.env.GITHUB_TOKEN ? { authorization: `Bearer ${process.env.GITHUB_TOKEN}` } : {};
  const list = await fetch(RELEASES, { headers });
  if (!list.ok) throw new Error(`GitHub's list of releases: ${list.status}`);
  const { from, to, setup } = pick(await list.json(), versions);
  console.log(`# from ${from} to ${to}`);

  const file = join(mkdtempSync(join(tmpdir(), "gu-install-")), "setup.exe");
  const download = await fetch(setup);
  if (!download.ok) throw new Error(`${setup}: ${download.status}`);
  writeFileSync(file, Buffer.from(await download.arrayBuffer()));
  // Silent, and `asInvoker`: an installer that needed an administrator would stop here.
  const installed = spawnSync(file, ["/S"], { timeout: 300_000, env: { ...process.env, __COMPAT_LAYER: "RunAsInvoker" } });
  const version = () => powershell(`(Get-Item '${exe}').VersionInfo.ProductVersion`);
  if (installed.status !== 0 || !existsSync(exe)) throw new Error(`the installer ended with ${installed.status}`);
  if (version() !== from) throw new Error(`the installer of ${from} installed ${version()}`);
  say(`${from} installs, without an administrator`);

  const start = () =>
    spawn(exe, [], {
      detached: true,
      stdio: "ignore",
      env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
    }).unref();
  const running = () => powershell("(Get-Process gameunite -ErrorAction SilentlyContinue).Id").split(/\s+/).filter(Boolean);
  const stop = async () => {
    powershell("Stop-Process -Name gameunite -Force -ErrorAction SilentlyContinue");
    await sleep(3000);
  };

  start();
  if ((await opened()) !== "setup") throw new Error("a new install should open the setup");
  say("its first start opens the setup");
  for (let i = 0; i < 40 && (await evaluate(SCREEN)) !== "summary"; i++) {
    await evaluate(press("favorite"));
    await sleep(1000);
  }
  await evaluate(press("accept"));
  await sleep(3000);
  if ((await opened()) !== "home") throw new Error("the end of the setup should open the home");
  say("the end of the setup opens the home");

  const found = await patiently(() => evaluate(invoke("check_update")));
  if (found?.version !== to) throw new Error(`${from} should be offered ${to}, not ${found?.version ?? "nothing"}`);
  say(`${from} is offered ${to}`);

  const before = running();
  // The app ends while it installs: no answer is the good case, a refusal is an answer.
  const refused = await evaluate(invoke("install_update")).then(
    () => null,
    (e) => (/closed the connection|did not answer/.test(e.message) ? null : e),
  );
  if (refused) throw new Error(`the update: ${refused.message}`);
  const end = Date.now() + 240_000;
  while (Date.now() < end && !(version() === to && running().some((id) => !before.includes(id)))) await sleep(3000);
  if (version() !== to) throw new Error(`the update should have installed ${to}, ${version()} is there`);
  if (!running().some((id) => !before.includes(id))) throw new Error("GameUnite did not start again after the update");
  say(`it installs ${to} and starts again`);

  await stop();
  start();
  const after = await opened();
  if (after !== "home") throw new Error(`after the update the home should open, not the ${after}`);
  say("the new version opens on the home, already set up");
  await stop();
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`not ok - ${e.message}`);
    process.exit(1);
  });
}
