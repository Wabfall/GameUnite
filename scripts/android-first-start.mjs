#!/usr/bin/env node
// The first start of GameUnite on Android, on a device or emulator that has never had it:
//
//   node scripts/android-first-start.mjs <debug apk> [--serial emulator-5554]
//
// 1. a new install opens the setup;
// 2. a setup left halfway opens again at the next start;
// 3. a setup gone through does not come back.
//
// It installs the APK and ERASES GameUnite's data, so it only runs on an emulator. The APK must be
// a debug build: the interface is read through its webview's DevTools port.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export const PACKAGE = "app.gameunite";

export function parseArgs(argv) {
  const opts = { apk: null, serial: "emulator-5554" };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--serial") opts.serial = argv[++i];
    else if (argv[i].startsWith("-") || opts.apk) throw new Error(`unexpected argument ${argv[i]}`);
    else opts.apk = argv[i];
  }
  if (!opts.apk) throw new Error("usage: android-first-start.mjs <debug apk> [--serial emulator-5554]");
  // It erases the app's data: never a real phone.
  if (!/^emulator-\d+$/.test(opts.serial ?? "")) throw new Error(`${opts.serial} is not an emulator`);
  return opts;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function device(serial) {
  const adb = (...args) => {
    const r = spawnSync("adb", ["-s", serial, ...args], { encoding: "utf8", maxBuffer: 64e6, timeout: 180_000 });
    if (r.error) throw r.error;
    return { ok: r.status === 0, out: `${r.stdout}${r.stderr}`.trim() };
  };
  const must = (...args) => {
    const r = adb(...args);
    if (!r.ok) throw new Error(`adb ${args.join(" ")}: ${r.out}`);
    return r.out;
  };
  return { adb, must };
}

/** Evaluates `expression` in the app's page; throws while the page is not there yet. */
async function evaluate({ adb, must }, expression) {
  const pid = adb("shell", "pidof", PACKAGE).out.split(/\s+/)[0];
  if (!pid) throw new Error("GameUnite is not running");
  const port = must("forward", "tcp:0", `localabstract:webview_devtools_remote_${pid}`);
  try {
    const signal = AbortSignal.timeout(10_000);
    const pages = await (await fetch(`http://127.0.0.1:${port}/json`, { signal })).json();
    const page = pages.find((p) => p.type === "page");
    if (!page) throw new Error("no page in the webview yet");
    const ws = new WebSocket(page.webSocketDebuggerUrl);
    try {
      return await new Promise((resolve, reject) => {
        signal.onabort = () => reject(new Error("the webview did not answer"));
        ws.onerror = () => reject(new Error("the webview closed the connection"));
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
          if (result?.exceptionDetails) reject(new Error(result.exceptionDetails.text));
          else resolve(result?.result?.value);
        };
      });
    } finally {
      ws.close();
    }
  } finally {
    adb("forward", "--remove", `tcp:${port}`);
  }
}

/** What is on screen: `setup`, `summary` (its last screen), `home` or `other`. */
export const SCREEN = `(() => {
  const view = document.querySelector("#views:not(.undecided) > .view:not([hidden])");
  if (!view) return "other";
  if (view.querySelector('[data-screen="summary"]')) return "summary";
  if (view.querySelector(".setup-intro h1")?.textContent.trim()) return "setup";
  return view.classList.contains("home") ? "home" : "other";
})()`;

export const press = (nav) =>
  `window.__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "nav", payload: "${nav}" }).then(() => true)`;

/** Waits for the setup or the home, whichever comes first, and for it to stay. */
async function opened(dev) {
  let last = "nothing";
  const end = Date.now() + 120_000;
  while (Date.now() < end) {
    try {
      const now = await evaluate(dev, SCREEN);
      if (now !== "other" && now === last) return now;
      last = now;
    } catch (e) {
      last = e.message;
    }
    // Long enough for a setup that would open over the home a moment later.
    await sleep(3000);
  }
  throw new Error(`neither the setup nor the home after 2 minutes (${last})`);
}

function restart({ must }) {
  must("shell", "am", "force-stop", PACKAGE);
  must("shell", "monkey", "-p", PACKAGE, "-c", "android.intent.category.LAUNCHER", "1");
}

async function expectScreen(dev, what, wanted) {
  restart(dev);
  const got = await opened(dev);
  if (got !== wanted) throw new Error(`${what}: the ${wanted} should open, not the ${got}`);
  console.log(`ok - ${what}: the ${wanted} opens`);
}

async function main() {
  const { apk, serial } = parseArgs(process.argv.slice(2));
  const dev = device(serial);
  dev.adb("uninstall", PACKAGE);
  dev.must("install", apk);
  dev.must("logcat", "-c");
  try {
    await expectScreen(dev, "a new install", "setup");
    await expectScreen(dev, "a setup left halfway", "setup");

    // Y skips each screen; the last one starts GameUnite with A.
    for (let i = 0; i < 40 && (await evaluate(dev, SCREEN)) !== "summary"; i++) {
      await evaluate(dev, press("favorite"));
      await sleep(1000);
    }
    await evaluate(dev, press("accept"));
    await sleep(3000);
    const after = await opened(dev);
    if (after !== "home") throw new Error(`the end of the setup: the home should open, not the ${after}`);
    console.log("ok - the end of the setup: the home opens");
    await expectScreen(dev, "a setup gone through", "home");
  } catch (e) {
    console.error(dev.adb("logcat", "-d", "-t", "200", "AndroidRuntime:E", "RustStdoutStderr:V", "chromium:W", "*:S").out);
    throw e;
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`not ok - ${e.message}`);
    process.exit(1);
  });
}
