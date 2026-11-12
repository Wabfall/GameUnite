// End-to-end harness: the real gameunite.exe (core in Rust, interface in WebView2) on a generated
// test library, driven through WebView2's DevTools port. Gamepad commands go through the same
// `nav` event the gamepad thread emits.

import { test as base, expect, chromium, type Browser, type Locator, type Page } from "@playwright/test";
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { makeFixture, type Fixture } from "./fixture";

export const EXE = resolve(process.env.GU_EXE ?? join(__dirname, "..", "target", "debug", "gameunite.exe"));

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
  ) {}

  /** A gamepad command, as the core sends it. */
  async nav(...cmds: Nav[]): Promise<void> {
    for (const n of cmds) {
      await this.emit("nav", n);
      await this.page.waitForTimeout(120);
    }
  }

  /** Any core event (`pad_changed`, `game_ended`…), delivered to the interface. */
  async emit(event: string, payload: unknown): Promise<void> {
    await this.page.evaluate(
      ([event, payload]) =>
        (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke(
          "plugin:event|emit",
          { event, payload },
        ),
      [event, payload] as const,
    );
  }

  /** A core command, straight. */
  invoke<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    return this.page.evaluate(
      ([cmd, args]) =>
        (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke(
          cmd,
          args,
        ),
      [cmd, args] as const,
    ) as Promise<T>;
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

  /** The tab, by its id (`home`, `systems`, `collections`, `favorites`, `search`). */
  async tab(id: string): Promise<void> {
    await this.page.locator(`.top [data-tab="${id}"]`).click();
    await expect(this.page.locator(`.top [data-tab="${id}"]`)).toHaveClass(/\bon\b/);
  }

  gamelist(system: string): string {
    return readFileSync(join(this.fx.esdeData, "gamelists", system, "gamelist.xml"), "utf8");
  }

  settings(): Record<string, unknown> {
    return JSON.parse(readFileSync(join(this.fx.data, "settings.json"), "utf8"));
  }
}

let nextPort = 9400 + Number(process.env.TEST_PARALLEL_INDEX ?? 0) * 20;

interface Running {
  child: ChildProcess;
  browser: Browser;
  page: Page;
}

async function start(fx: Fixture, port: number): Promise<Running> {
  if (!existsSync(EXE)) throw new Error(`${EXE} is missing: run "npm run e2e:build" first`);
  const child = spawn(EXE, [], {
    env: {
      ...process.env,
      GAMEUNITE_DATA_DIR: fx.data,
      WEBVIEW2_USER_DATA_FOLDER: join(fx.root, "webview"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --autoplay-policy=no-user-gesture-required`,
    },
    stdio: "ignore",
  });
  let browser: Browser | undefined;
  for (let i = 0; i < 120 && !browser; i++) {
    try {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    } catch {
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  if (!browser) {
    child.kill();
    throw new Error("GameUnite's WebView2 did not open its DevTools port");
  }
  const ctx = browser.contexts()[0];
  const page = ctx.pages().find((p) => p.url() !== "about:blank") ?? ctx.pages()[0] ?? (await ctx.waitForEvent("page"));
  await page.setViewportSize({ width: 1600, height: 900 });
  return { child, browser, page };
}

async function stop(r: Running): Promise<void> {
  await r.browser.close().catch(() => {});
  if (r.child.exitCode === null) {
    const ended = new Promise((res) => r.child.once("exit", res));
    r.child.kill();
    await Promise.race([ended, new Promise((res) => setTimeout(res, 5000))]);
  }
}

export const test = base.extend<{ settings: Record<string, unknown>; gu: Gu }>({
  settings: [{}, { option: true }],
  gu: async ({ settings }, use, info) => {
    const root = mkdtempSync(join(tmpdir(), "gu-e2e-"));
    const fx = makeFixture(root, settings);
    const port = nextPort++;
    const running = await start(fx, port);
    const gu = new Gu(running.page, fx);
    // The home is on screen with its rows, the import done.
    await expect(running.page.locator(".track > .row").first()).toBeVisible({ timeout: 20_000 });
    await expect(gu.focused).toHaveCount(1, { timeout: 10_000 });
    await use(gu);
    if (info.status !== info.expectedStatus) {
      await running.page.screenshot({ path: info.outputPath("failure.png") }).catch(() => {});
    }
    await stop(running);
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
