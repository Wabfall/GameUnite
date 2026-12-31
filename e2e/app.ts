// End-to-end harness: the real gameunite.exe (core in Rust, interface in WebView2) on a generated
// test library, driven through WebView2's DevTools port. Gamepad commands go through the same
// `nav` event the gamepad thread emits.
//
// macOS and Linux: their webviews have no DevTools port. The core is built with its end-to-end
// bridge (`npm run e2e:build:bridge`, src-tauri/src/e2e_bridge.rs) and Playwright's Chromium loads
// the built interface from it, `bridge-shim.js` standing in for Tauri: same core, same interface,
// another browser engine.

import { test as base, expect, chromium, type Browser, type Locator, type Page } from "@playwright/test";
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { makeFixture, type Fixture } from "./fixture";

/** Off Windows, through the end-to-end bridge (see above). */
export const BRIDGE = process.platform !== "win32";
export const EXE = resolve(
  process.env.GU_EXE ?? join(__dirname, "..", "target", "debug", BRIDGE ? "gameunite" : "gameunite.exe"),
);
const UI_DIST = resolve(join(__dirname, "..", "ui", "dist"));

export type Nav =
  | "up"
  | "down"
  | "left"
  | "right"
  | "accept"
  | "back"
  | "favorite"
  | "sound"
  | "tab_prev"
  | "tab_next"
  | "page_prev"
  | "page_next"
  | "menu"
  | "select";

export class Gu {
  constructor(
    readonly page: Page,
    readonly fx: Fixture,
    readonly child: ChildProcess,
  ) {}

  /** Set by a test that quits GameUnite: its exit is then no crash. */
  quitting = false;

  /** A gamepad command, as the core sends it. */
  async nav(...cmds: Nav[]): Promise<void> {
    for (const n of cmds) {
      await this.emit("nav", n);
      await this.page.waitForTimeout(120);
    }
  }

  /** From the focused game on a list: A opens its page, A again on Play once Play has the
   * focus (the page focuses it when its data has loaded; on a slower machine a second A sent
   * at once would land before). */
  async play(): Promise<void> {
    if ((await this.page.locator("[data-gpage]").count()) === 0) await this.nav("accept");
    await expect(this.focused).toHaveAttribute("data-act", "play");
    await this.nav("accept");
  }

  /** Any core event (`pad_changed`, `game_ended`…), delivered to the interface. */
  async emit(event: string, payload: unknown): Promise<void> {
    await this.page.evaluate(
      ([event, payload]) =>
        (
          window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }
        ).__TAURI_INTERNALS__.invoke("plugin:event|emit", { event, payload }),
      [event, payload] as const,
    );
  }

  /** Once an event comes back here, the interface hears them too: it asked to before this did. Its
   * rows can be on screen a little earlier, and a test's first press was then lost. */
  async listening(): Promise<void> {
    await this.page.evaluate(async () => {
      const tauri = (
        window as unknown as {
          __TAURI_INTERNALS__: {
            invoke: (c: string, a: unknown) => Promise<unknown>;
            transformCallback: (f: () => void) => number;
          };
        }
      ).__TAURI_INTERNALS__;
      const event = "e2e_ready";
      let heard = false;
      const handler = tauri.transformCallback(() => (heard = true));
      await tauri.invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler });
      for (let i = 0; i < 100 && !heard; i++) {
        await tauri.invoke("plugin:event|emit", { event, payload: null });
        await new Promise((r) => setTimeout(r, 50));
      }
      if (!heard) throw new Error("no event reaches the page");
    });
  }

  /** A core command, straight; rejects with the core's error value. */
  async invoke<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    const r = (await this.page.evaluate(
      async ([cmd, args]) => {
        try {
          const value = await (
            window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }
          ).__TAURI_INTERNALS__.invoke(cmd, args);
          return { ok: true, value };
        } catch (error) {
          return { ok: false, error };
        }
      },
      [cmd, args] as const,
    )) as { ok: boolean; value?: T; error?: unknown };
    if (!r.ok) throw r.error;
    return r.value as T;
  }

  async key(...keys: string[]): Promise<void> {
    for (const k of keys) {
      await this.page.keyboard.press(k);
      await this.page.waitForTimeout(100);
    }
  }

  /** The element that has the focus. */
  get focused(): Locator {
    return this.page.locator(".fx.f");
  }

  /** The view shown (tab or page on top). */
  get view(): Locator {
    return this.page.locator("#views > .view:not([hidden])");
  }

  get modal(): Locator {
    return this.page.locator("#modal .panel");
  }

  get toast(): Locator {
    return this.page.locator(".toast.on");
  }

  async expectFocusName(name: string | RegExp): Promise<void> {
    await expect(this.focused).toHaveAttribute("data-name", name);
  }

  /** Puts the focus on `el` with the mouse, as a hand moving it would. The interface ignores the
   * first pointer event (a still cursor under a window that opens), and a plain `hover()` may send
   * only one: two moves, then the focus is awaited. The list may still render (or replace that
   * tile) when the test starts: the gesture is tried again until the focus is there. */
  async point(el: Locator): Promise<void> {
    await expect(el).toBeVisible();
    await expect(async () => {
      const b = await el.boundingBox();
      if (!b) throw new Error("point: the element is not visible");
      await this.page.mouse.move(b.x + 4, b.y + 4);
      await this.page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 2 });
      await expect(el).toHaveClass(/\bf\b/, { timeout: 1_000 });
    }).toPass({ timeout: 8_000 });
  }

  /** Moves until the focus is on the game called `name` (same row or below), at most `max` steps. */
  async focusGame(name: string, dir: Nav = "right", max = 40): Promise<void> {
    for (let i = 0; i < max; i++) {
      if ((await this.focused.getAttribute("data-name")) === name) return;
      await this.nav(dir);
    }
    await this.expectFocusName(name);
  }

  /** An option of the open choice dialog, by its label. */
  async pick(label: string | RegExp): Promise<void> {
    const opt = this.modal.locator("button.opt", { hasText: label }).first();
    await expect(opt).toBeVisible();
    await opt.click();
  }

  /** One character as a key of a French keyboard sends it (`é` has its own key). */
  async char(ch: string): Promise<void> {
    if (/^[ -~]$/.test(ch)) {
      await this.page.keyboard.press(ch === " " ? "Space" : ch);
      return;
    }
    const cdp = await this.page.context().newCDPSession(this.page);
    await cdp.send("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch, unmodifiedText: ch });
    await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: ch });
    await cdp.detach();
  }

  /**
   * A character typed with AltGr, `@` on a French keyboard. Windows sends it with Ctrl + Alt; on
   * Linux AltGr is a key of its own, and the browser types nothing when Ctrl is down.
   */
  async altGr(ch: string): Promise<void> {
    const modifiers = process.platform === "linux" ? 0 : 3;
    const cdp = await this.page.context().newCDPSession(this.page);
    await cdp.send("Input.dispatchKeyEvent", { type: "keyDown", key: ch, text: ch, modifiers });
    await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: ch, modifiers });
    await cdp.detach();
  }

  /** A pad plugged in: the on-screen keyboard and the pad's hints replace the system keyboard. */
  async plugPad(): Promise<void> {
    await this.emit("pad_changed", { kind: "xbox", name: "Xbox Controller", connected: true });
  }

  /** Types in the open text dialog (physical keyboard), then OK: in its text field without a
   * pad, through the on-screen keyboard's keys with one. */
  async typeText(text: string): Promise<void> {
    await expect(this.page.locator(".text-modal")).toBeVisible();
    const field = this.page.locator(".text-modal input.query");
    // Exactly this text: what the dialog proposed goes first.
    if (await field.count()) await field.fill("");
    else await this.page.locator(".text-modal .key[data-key='clear']").click();
    // One key event per character, as a physical keyboard sends them (é included).
    for (const ch of text) await this.char(ch);
    if (await field.count()) {
      await expect(field).toHaveValue(text);
      await field.press("Enter");
    } else {
      await expect(this.page.locator(".text-modal .query")).toContainText(text);
      await this.page.locator(".text-modal .key.ok").click();
    }
  }

  /** Closes the dialogs still open (B). */
  async closeModals(): Promise<void> {
    for (let i = 0; i < 4 && (await this.modal.count()) > 0; i++) await this.nav("back");
    await expect(this.modal).toHaveCount(0);
  }

  /** The tab, by its id (`home`, `systems`, `collections`, `favorites`, `search`). */
  async tab(id: string): Promise<void> {
    await this.closeModals();
    // On a page (console, game…), the tabs are hidden: back to the root first.
    for (let i = 0; i < 6 && (await this.page.locator(".top.gone").count()) > 0; i++) await this.nav("back");
    await this.page.locator(`.top [data-tab="${id}"]`).click();
    await expect(this.page.locator(`.top [data-tab="${id}"]`)).toHaveClass(/\bon\b/);
  }

  gamelist(system: string): string {
    return readFileSync(join(this.fx.esdeData, "gamelists", system, "gamelist.xml"), "utf8");
  }

  settings(): Record<string, unknown> {
    return JSON.parse(readFileSync(join(this.fx.data, "settings.json"), "utf8"));
  }

  /** Today's log of the core. */
  log(): string {
    const dir = join(this.fx.data, "logs");
    if (!existsSync(dir)) return "";
    return readdirSync(dir)
      .filter((f) => f.startsWith("gameunite"))
      .map((f) => readFileSync(join(dir, f), "utf8"))
      .join("\n");
  }
}

let nextPort = 9400 + Number(process.env.TEST_PARALLEL_INDEX ?? 0) * 20;

export interface Running {
  child: ChildProcess;
  browser: Browser;
  page: Page;
}

/** The core's last log lines, for a start or a test that failed. */
function logTail(fx: Fixture, lines = 40): string {
  const logs = join(fx.data, "logs");
  return existsSync(logs)
    ? readdirSync(logs)
        .map((f) => readFileSync(join(logs, f), "utf8"))
        .join("\n")
        .split("\n")
        .slice(-lines)
        .join("\n")
    : "(no log folder)";
}

/** The surroundings of a core with its bridge, cut off from the machine's own GameUnite. */
export function bridgeEnv(fx: Fixture, port: number): NodeJS.ProcessEnv {
  return {
    ...process.env,
    GAMEUNITE_DATA_DIR: fx.data,
    GU_TEST_NO_PADS: "1",
    // Neither a store nor a page may open on the machine that runs the tests.
    GU_TEST_NO_OPEN: "1",
    GAMEUNITE_STEAM_DIR: join(fx.data, "steam"),
    GAMEUNITE_E2E_BRIDGE: String(port),
    GAMEUNITE_E2E_UI: UI_DIST,
    // A home of its own: on a Mac the emulators' settings live under ~/Library, and a test
    // must never write into the real ones.
    HOME: join(fx.root, "home"),
  };
}

/** macOS / Linux: the core with its bridge, the interface in Playwright's Chromium. */
async function startBridge(
  fx: Fixture,
  port: number,
  extraEnv: Record<string, string>,
  browserArgs: string[],
): Promise<Running> {
  if (!existsSync(EXE) || !existsSync(join(UI_DIST, "index.html")))
    throw new Error(`${EXE} or ui/dist is missing: run "npm run e2e:build:bridge" first`);
  const home = join(fx.root, "home");
  mkdirSync(home, { recursive: true });
  const child = spawn(EXE, [], {
    env: { ...bridgeEnv(fx, port), ...extraEnv },
    stdio: ["ignore", "ignore", "pipe"],
  });
  let stderr = "";
  child.stderr?.on("data", (b: Buffer) => (stderr += b.toString()));
  const base = `http://127.0.0.1:${port}`;
  let up = false;
  let other = "";
  for (let i = 0; i < 120 && !up && child.exitCode === null; i++) {
    // Our own core only: a leftover one (a run killed midway) may still hold the port.
    const pid = await fetch(`${base}/__e2e/ping`, { signal: AbortSignal.timeout(1000) }).then(
      (r) => (r.ok ? r.text() : ""),
      () => "",
    );
    up = pid === String(child.pid);
    if (pid && !up) other = pid;
    if (!up) await new Promise((r) => setTimeout(r, 250));
  }
  if (!up) {
    const exited = child.exitCode;
    child.kill("SIGKILL");
    throw new Error(
      (other
        ? `port ${port} is held by another GameUnite (pid ${other}, left by an earlier run?): end it and run again\n`
        : `GameUnite's e2e bridge did not answer on ${base} (exe ${exited === null ? "still running" : `exited with code ${exited}`}; ` +
          `built with --features e2e-bridge?)\n`) +
        `stderr:\n${stderr.trim() || "(empty)"}\nend of the core's log:\n${logTail(fx)}`,
    );
  }
  const lang = browserArgs.find((a) => a.startsWith("--lang="))?.slice("--lang=".length);
  const browser = await chromium.launch({
    headless: !process.env.GU_HEADED,
    args: ["--autoplay-policy=no-user-gesture-required", ...browserArgs],
  });
  // `--lang` is Windows' language for WebView2; Chromium takes it from the context's locale.
  const ctx = await browser.newContext({ viewport: { width: 1600, height: 900 }, locale: lang });
  await ctx.addInitScript({ path: join(__dirname, "bridge-shim.js") });
  const page = await ctx.newPage();
  await page.goto(`${base}/`);
  return { child, browser, page };
}

export async function start(
  fx: Fixture,
  port: number,
  extraEnv: Record<string, string>,
  browserArgs: string[] = [],
): Promise<Running> {
  if (BRIDGE) return startBridge(fx, port, extraEnv, browserArgs);
  if (!existsSync(EXE)) throw new Error(`${EXE} is missing: run "npm run e2e:build" first`);
  const child = spawn(EXE, [], {
    env: {
      ...process.env,
      GAMEUNITE_DATA_DIR: fx.data,
      GU_TEST_NO_PADS: "1",
      GU_TEST_NO_OPEN: "1",
      // The test library's Steam folder: never the real one in the registry.
      GAMEUNITE_STEAM_DIR: join(fx.data, "steam"),
      WEBVIEW2_USER_DATA_FOLDER: join(fx.root, "webview"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: [
        `--remote-debugging-port=${port}`,
        "--autoplay-policy=no-user-gesture-required",
        ...browserArgs,
      ].join(" "),
      ...extraEnv,
    },
    stdio: ["ignore", "ignore", "pipe"],
  });
  let stderr = "";
  child.stderr?.on("data", (b: Buffer) => (stderr += b.toString()));
  let browser: Browser | undefined;
  // Stops waiting as soon as the exe is gone: no need to wait 30 s for a port that will never open.
  for (let i = 0; i < 120 && !browser && child.exitCode === null; i++) {
    try {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    } catch {
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  if (!browser) {
    const exited = child.exitCode;
    child.kill();
    throw new Error(
      `GameUnite's WebView2 did not open its DevTools port (exe ${exited === null ? "still running" : `exited with code ${exited}`})\n` +
        `stderr:\n${stderr.trim() || "(empty)"}\nend of the core's log:\n${logTail(fx)}`,
    );
  }
  const ctx = browser.contexts()[0];
  const page = ctx.pages().find((p) => p.url() !== "about:blank") ?? ctx.pages()[0] ?? (await ctx.waitForEvent("page"));
  await page.setViewportSize({ width: 1600, height: 900 });
  return { child, browser, page };
}

export async function stop(r: Running): Promise<void> {
  // `npm run coverage`: the core writes the lines it ran before it is ended.
  if (BRIDGE) await fetch(new URL("/__e2e/ping", r.page.url()), { signal: AbortSignal.timeout(2000) }).catch(() => {});
  await r.browser.close().catch(() => {});
  // A test that restarts GameUnite has stopped this one already.
  if (r.child.exitCode === null && r.child.signalCode === null) {
    const ended = new Promise((res) => r.child.once("exit", res));
    r.child.kill();
    await Promise.race([ended, new Promise((res) => setTimeout(res, 5000))]);
    // Still there (a stuck core ignores the polite signal): it must not outlive the test.
    if (r.child.exitCode === null && r.child.signalCode === null) r.child.kill("SIGKILL");
  }
}

export const test = base.extend<{
  settings: Record<string, unknown>;
  videos: string[];
  files: Record<string, string | Buffer>;
  /** Files written under the ROM folder before it starts (`snes/game.zip`). */
  roms: Record<string, string | Buffer>;
  env: Record<string, string>;
  /** Extra WebView2 switches (`--lang=pl`: the language Windows would give). */
  browserArgs: string[];
  /** A clean PC: an empty setup state, an empty library and its own home folder. */
  fresh: boolean;
  /** The very first start: an empty data folder, nothing written for GameUnite to find. `fresh`
   * writes the setup's file itself, so it cannot tell whether GameUnite decides to open it. */
  untouched: boolean;
  gu: Gu;
}>({
  settings: [{}, { option: true }],
  /** Games with the test preview video (`snes/ActRaiser (France)`). */
  videos: [[], { option: true }],
  /** Files written in GameUnite's data folder before it starts (`scripts/game-end/x.bat`). */
  files: [{}, { option: true }],
  /** Extra environment variables for gameunite.exe (`GU_TEST_CATALOG`). */
  env: [{}, { option: true }],
  browserArgs: [[], { option: true }],
  roms: [{}, { option: true }],
  fresh: [false, { option: true }],
  untouched: [false, { option: true }],
  gu: async ({ settings, files, roms, videos, env, browserArgs, fresh, untouched }, use, info) => {
    const root = mkdtempSync(join(tmpdir(), "gu-e2e-"));
    const fx = makeFixture(root, settings, videos);
    let home = "";
    if (untouched) {
      rmSync(fx.data, { recursive: true, force: true });
      home = join(root, "home");
      mkdirSync(home, { recursive: true });
    }
    if (fresh) {
      // A clean PC: an empty setup state (never answered), no ES-DE, no store, no ROM folder.
      writeFileSync(join(fx.data, "setup.json"), JSON.stringify({ steps: {}, answers: {} }, null, 2));
      const clean = JSON.parse(readFileSync(join(fx.data, "settings.json"), "utf8"));
      delete clean.esdeDataDir;
      delete clean.esdeInstallDir;
      delete clean.romDir;
      clean.pcGames = {
        steam: false,
        epic: false,
        ubisoft: false,
        gog: false,
        ea: false,
        battlenet: false,
        xbox: false,
        riot: false,
        ankama: false,
        minecraft: false,
        amazon: false,
        itch: false,
        rockstar: false,
        hoyoverse: false,
        wargaming: false,
        roblox: false,
        lutris: false,
        launchers: false,
        local: false,
        showOwned: false,
      };
      clean.library = { roots: [] };
      writeFileSync(join(fx.data, "settings.json"), JSON.stringify(clean, null, 2));
      home = join(root, "home");
      for (const rel of ["Games/roms/snes/a.sfc", "Games/roms/gba/b.gba"]) {
        const p = join(home, rel);
        mkdirSync(dirname(p), { recursive: true });
        writeFileSync(p, "test rom");
      }
    }
    for (const [rel, text] of Object.entries(files)) {
      const p = join(fx.data, rel);
      mkdirSync(dirname(p), { recursive: true });
      writeFileSync(p, text);
    }
    for (const [rel, data] of Object.entries(roms)) {
      const p = join(fx.roms, rel);
      mkdirSync(dirname(p), { recursive: true });
      writeFileSync(p, data);
    }
    const port = nextPort++;
    const runEnv = home ? { ...env, GAMEUNITE_HOME: home } : env;
    const running = await start(fx, port, runEnv, browserArgs);
    const gu = new Gu(running.page, fx, running.child);
    if (fresh || untouched) {
      // A clean install opens on the setup, with the focus on its content.
      await expect(running.page.locator(".setup")).toBeVisible({ timeout: 20_000 });
    } else {
      // The home is on screen with its rows, the import done.
      await expect(running.page.locator(".track > .row").first()).toBeVisible({ timeout: 20_000 });
    }
    await expect(gu.focused).toHaveCount(1, { timeout: 10_000 });
    // The interface ignores the first mouse event (where the cursor was when the window
    // opened): one in an empty corner, so that the tests' hovers are real moves.
    await running.page.mouse.move(1, 1);
    // Chromium joins the moves of one frame: on a slow machine, the test's first hover would be
    // the ignored one.
    await running.page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    await gu.listening();
    await use(gu);
    const failed = info.status !== info.expectedStatus;
    if (failed) await running.page.screenshot({ path: info.outputPath("failure.png") }).catch(() => {});
    const crashed = running.child.exitCode !== null && !gu.quitting;
    await stop(running);
    if (failed || crashed) {
      // Kept for the log (`gameunite/logs`) and the library as the test left it.
      await info.attach("data folder", { body: root });
      // The folder stays on the machine of a CI: what GameUnite said comes with the report.
      await info.attach("log", { body: logTail(fx, 400) });
      if (crashed)
        throw new Error(`gameunite.exe exited during the test (code ${running.child.exitCode}); data in ${root}`);
      return;
    }
    // WebView2 lets go of its profile a moment after the process ends.
    for (let i = 0; i < 10; i++) {
      try {
        rmSync(root, { recursive: true, force: true });
        break;
      } catch {
        await new Promise((r) => setTimeout(r, 300));
      }
    }
  },
});

export { expect };
