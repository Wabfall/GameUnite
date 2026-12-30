// Takes the picture of every screen (screens.ts) on every device (devices.ts), from the real
// interface and core on the README's made-up library: `target/gallery/shots/<device>/<screen>.webp`
// and `target/gallery/shots.json`. `scripts/reference/` turns them into the reference page and
// compares two runs.
//
// It is a test too: a screen that throws, does not show what it should, or breaks one of axe's
// WCAG 2.2 A and AA rules fails the run. Contrast is not among them, with pictures behind the text
// axe cannot tell: the colours of each theme are checked in `ui/src/lib/theme.test.ts`.
//
// GALLERY_LANG=de shows the interface in another language (long words, other scripts);
// GALLERY_ONLY=phone,home keeps the devices and screens named.
import { chromium, expect, test, type Browser, type BrowserContext, type Page } from "@playwright/test";
import axe from "axe-core";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { BRIDGE, start, stop, type Running } from "../app";
import { pdf } from "../fixture";
import { makeReadmeLibrary } from "../readme/library";
import * as A from "./answers.ts";
import { DEVICES, type Device } from "./devices.ts";
import { SCREENS, type Screen, type Stage } from "./screens.ts";

const LANG = process.env.GALLERY_LANG ?? "fr";
const OUT = join(__dirname, "..", "..", "target", "gallery");
const PORT = 27_960;
/** Pictures taken side by side. */
const PAGES = Math.max(2, Math.min(8, Math.floor(availableParallelism() / 2)));
const ONLY = (process.env.GALLERY_ONLY ?? "").split(",").filter(Boolean);
const devices = DEVICES.filter((d) => !ONLY.some((o) => DEVICES.some((x) => x.id === o)) || ONLY.includes(d.id));
const named = ONLY.filter((o) => !DEVICES.some((d) => d.id === o));
const screens = SCREENS.filter((s) => !named.length || named.some((n) => s.id === n || s.id.startsWith(`${n}.`)));

/** What the machine would answer, the same everywhere (answers.ts). */
const common = (d: Device): Record<string, unknown> => ({
  capabilities: d.capabilities,
  pad_state: d.touch && !d.pad ? null : { kind: "xbox", name: "Xbox Wireless Controller", connected: true },
  emulators: d.capabilities.platform === "android" ? A.emulatorsAndroid : A.emulatorsPc,
  system_files: A.systemFiles,
  pads: A.players,
  quality_info: A.quality,
  stores_status: A.stores,
  downloads: A.noDownloads,
  remote_downloads: [],
  remote_discovered: A.foundHosts,
  remote_hosts: A.pairedHosts,
  remote_devices: A.remoteDevices,
  remote_status: A.remoteStatus,
  remote_apollo_status: A.apolloReady,
  remote_pairing_pending: null,
  scraper_status: A.scraperIdle,
  about: A.about,
  check_update: null,
  roots_list: A.roots,
  unrecognised_list: A.unrecognised,
  organise_plan: A.organise,
  frontends_detect: A.frontends,
  frontend_import: A.frontendReport,
  list_dirs: A.folders,
  list_files: [],
  import_warnings: [],
  cheevos_account: "lumi",
  game_cheevos: null,
  local_network: true,
  // The first-run questions about this machine's emulators are for the setup screens only.
  setup_state: {
    steps: Object.fromEntries(
      [
        "welcome",
        "profile",
        "existing",
        "stores",
        "roms",
        "emulators",
        "bios",
        "remote",
        "host",
        "startup",
        "summary",
      ].map((step) => [step, { status: "done", at: 0 }]),
    ),
    answers: {},
  },
});

/** The folders of the made-up library are temporary ones: the settings show those of a real PC. */
const folders = {
  esdeDataDir: "D:\\Emulation\\ES-DE",
  esdeInstallDir: "D:\\Emulation\\EmulationStation-DE",
  romDir: "D:\\Emulation\\roms",
};

/** Runs before the page's own scripts: the answers above in front of the real core. */
function interpose([first, folders]: [Record<string, unknown>, Record<string, string>]): void {
  type Rule = { value?: unknown; arg?: string; values?: Record<string, unknown>; error?: unknown; patch?: object };
  const w = window as unknown as {
    __TAURI_INTERNALS__: { invoke: (c: string, a?: Record<string, unknown>) => Promise<unknown> };
    __GU_RULES__: Record<string, Rule>;
    __GU_GALLERY__: (ui: unknown) => void;
    __gu: unknown;
  };
  w.__GU_RULES__ = Object.fromEntries(Object.entries(first).map(([c, value]) => [c, { value }]));
  w.__GU_RULES__.settings_get = { patch: folders };
  // The assistant that proposes the missing emulators is closed.
  localStorage.setItem("gu.emu.assistant", "1");
  // Two runs take the same pictures: chance is always the same one, and scrolling arrives at once.
  let seed = 7;
  Math.random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (const name of ["scrollTo", "scrollBy", "scrollIntoView"] as const) {
    const scroll = Element.prototype[name] as (...a: unknown[]) => void;
    (Element.prototype as unknown as Record<string, unknown>)[name] = function (this: Element, ...a: unknown[]) {
      if (a[0] && typeof a[0] === "object") a[0] = { ...a[0], behavior: "instant" };
      scroll.apply(this, a);
    };
  }
  const real = w.__TAURI_INTERNALS__.invoke;
  const copy = (v: unknown) => (v === undefined ? v : JSON.parse(JSON.stringify(v)));
  w.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    const r = w.__GU_RULES__[cmd];
    // The core picks its games at random: always this one here.
    if (cmd === "screensaver")
      return { video: false, games: await real("search", { text: "Mirage Market", offset: 0, limit: 1 }) };
    if (!r) return real(cmd, args);
    if ("error" in r) throw r.error;
    if (r.values && r.arg) return copy(r.values[String(args?.[r.arg])] ?? null);
    if (r.patch) {
      const v = (await real(cmd, args)) as Record<string, unknown> | null;
      if (!v) return v;
      for (const [path, to] of Object.entries(r.patch)) {
        const keys = path.split(".");
        const last = keys.pop()!;
        let o = v;
        for (const k of keys) o = o[k] as Record<string, unknown>;
        o[last] = copy(to);
      }
      return v;
    }
    return copy(r.value);
  };
  w.__GU_GALLERY__ = (ui) => (w.__gu = ui);
}

class Gallery implements Stage {
  readonly android: boolean;
  readonly touch: boolean;
  readonly pad: boolean;
  constructor(
    private readonly page: Page,
    device: Device,
  ) {
    this.android = device.capabilities.platform === "android";
    this.touch = device.touch;
    this.pad = device.pad ?? false;
  }

  private rule(command: string, rule: Record<string, unknown>): Promise<void> {
    return this.page.evaluate(
      ([c, r]) => {
        (window as unknown as { __GU_RULES__: Record<string, unknown> }).__GU_RULES__[c as string] = r;
      },
      [command, rule] as const,
    );
  }
  answer = (command: string, value: unknown) => this.rule(command, { value });
  answerBy = (command: string, arg: string, values: Record<string, unknown>) => this.rule(command, { arg, values });
  fail = (command: string, error: unknown) => this.rule(command, { error });
  patch = (command: string, fields: Record<string, unknown>) => this.rule(command, { patch: fields });

  /** Not awaited to its end: a question stays open until the player answers. */
  async call(method: string, ...args: unknown[]): Promise<void> {
    await this.page.evaluate(
      ([method, args]) => {
        const ui = (window as unknown as { __gu: Record<string, (...a: unknown[]) => unknown> }).__gu;
        void ui[method as string](...(args as unknown[]));
      },
      [method, args] as const,
    );
  }
  async set(fields: Record<string, unknown>): Promise<void> {
    await this.page.evaluate((f) => {
      Object.assign((window as unknown as { __gu: object }).__gu, f);
    }, fields);
  }
  async tab(id: string): Promise<void> {
    // The home gives itself the focus once it is there: not after the tab has changed.
    await settle(this.page);
    await this.call("switchTab", id, true);
  }
  open = (page: Record<string, unknown>) => this.call("open", page);
  modal = (modal: Record<string, unknown>) => this.call("openModal", modal);
  async section(id: string): Promise<void> {
    // The home's picture is behind the settings, and what each section is set to makes the list as
    // long as it will be: both there first, or two runs do not take the same picture.
    await settle(this.page);
    await this.open({ kind: "settings" });
    await this.page.locator(`#views .view:not([hidden]) [data-sec="${id}"]`).waitFor({ state: "attached" });
    await settle(this.page);
    await this.page.evaluate((sec) => {
      const ui = (
        window as unknown as {
          __gu: { settingsSection: string; settingsIn: boolean; focusEl: (e: HTMLElement) => void };
        }
      ).__gu;
      ui.settingsSection = sec;
      ui.settingsIn = true;
      ui.focusEl(document.querySelector<HTMLElement>(`#views .view:not([hidden]) [data-sec="${sec}"]`)!);
    }, id);
  }
  /** Straight to this page: the core would send it to the other devices' pages too. */
  async emit(event: string, payload: unknown): Promise<void> {
    await this.page.evaluate(
      ([event, payload]) =>
        (window as unknown as { __GU_EMIT__: (e: string, p: unknown) => void }).__GU_EMIT__(event as string, payload),
      [event, payload] as const,
    );
  }
  async nav(...commands: string[]): Promise<void> {
    for (const n of commands) {
      await this.emit("nav", n);
      await this.page.waitForTimeout(150);
    }
  }
  async shown(selector: string): Promise<void> {
    await this.page.locator(selector).first().waitFor({ timeout: 10_000 });
    await settle(this.page);
  }
  async click(selector: string): Promise<void> {
    const el = this.page.locator(selector).first();
    // The way the device is used decides what is drawn (a sheet's handle, a selection…).
    if (this.touch && !this.pad) await el.tap();
    else await el.click();
  }
  private invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
    return this.page.evaluate(
      ([cmd, args]) =>
        (
          window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }
        ).__TAURI_INTERNALS__.invoke(cmd as string, args),
      [cmd, args] as const,
    ) as Promise<T>;
  }
  async game(name: string): Promise<number> {
    const found = await this.invoke<{ id: number; name: string }[]>("search", { text: name, offset: 0, limit: 5 });
    const g = found.find((x) => x.name === name);
    if (!g) throw new Error(`the made-up library has no "${name}"`);
    return g.id;
  }
  async collection(index: number): Promise<number> {
    return (await this.invoke<{ id: number }[]>("collections", { includeHidden: false }))[index].id;
  }
}

/** Every image on screen is loaded and nothing has moved for half a second. */
async function settle(page: Page): Promise<void> {
  await page
    .waitForFunction(
      () => {
        const w = window as unknown as { __guStill?: { shape: string; polls: number } };
        const shape: unknown[] = [document.fonts.status];
        for (const e of document.querySelectorAll<HTMLElement>("body *")) {
          const b = e.getBoundingClientRect();
          if (!b.width || b.bottom <= 0 || b.top >= innerHeight || b.right <= 0 || b.left >= innerWidth) continue;
          if (e instanceof HTMLImageElement && !e.complete) return false;
          shape.push(e.className, Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height));
          if (!e.childElementCount) shape.push(e.textContent);
        }
        const now = shape.join();
        const polls = w.__guStill?.shape === now ? w.__guStill.polls + 1 : 0;
        w.__guStill = { shape: now, polls };
        return polls >= 5;
      },
      undefined,
      { timeout: 15_000, polling: 100 },
    )
    .catch(() => {});
}

/** PNG to WebP in Chromium: a fifth of the size, and no image library to install. */
async function webp(painter: Page, png: Buffer): Promise<Buffer> {
  const url = await painter.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement("canvas");
    c.width = img.naturalWidth;
    c.height = img.naturalHeight;
    c.getContext("2d")!.drawImage(img, 0, 0);
    return c.toDataURL("image/webp", 0.82);
  }, png.toString("base64"));
  return Buffer.from(url.slice(url.indexOf(",") + 1), "base64");
}

/** What axe finds on the page: the rule and the element. */
async function faults(page: Page): Promise<string[]> {
  await page.evaluate(axe.source);
  return page.evaluate(async () => {
    const run = (window as unknown as { axe: typeof axe }).axe;
    const r = await run.run(document, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
      rules: { "color-contrast": { enabled: false } },
      resultTypes: ["violations"],
    });
    return r.violations.flatMap((v) => v.nodes.map((n) => `${v.id}: ${n.html.slice(0, 140)}`));
  });
}

const applies = (s: Screen, d: Device) =>
  (!s.only || (s.only === "android") === (d.capabilities.platform === "android")) &&
  (!d.screens || d.screens.includes(s.id)) &&
  (!s.phone || Math.min(d.width, d.height) < 480);

test.describe("gallery", () => {
  test.skip(!BRIDGE, "needs the end-to-end bridge (macOS, Linux)");
  let root = "";
  let core: Running;
  let browser: Browser;
  let painter: Page;
  const taken: { device: string; screen: string; width: number; height: number }[] = [];

  test.beforeAll(async () => {
    test.setTimeout(5 * 60_000);
    root = mkdtempSync(join(tmpdir(), "gu-gallery-"));
    // Text drawn the same way on every run.
    browser = await chromium.launch({ args: ["--disable-lcd-text", "--disable-partial-raster"] });
    const lib = await makeReadmeLibrary(root, browser, LANG, A.NOW);
    const settings = join(lib.data, "settings.json");
    writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, "utf8")), language: LANG }));
    const manuals = join(lib.esdeData, "downloaded_media", "snes", "manuals");
    mkdirSync(manuals, { recursive: true });
    writeFileSync(join(manuals, "Lantern Valley (Europe).pdf"), pdf("Lantern Valley"));
    core = await start(lib, PORT, {}, [`--lang=${LANG}`]);
    // The library is read: every page opened from now on finds its games.
    await core.page.locator(".track > .row").first().waitFor({ state: "visible", timeout: 120_000 });
    painter = await browser.newPage();
    if (!ONLY.length) rmSync(OUT, { recursive: true, force: true });
  });
  test.afterAll(async () => {
    if (core) await stop(core);
    await browser?.close();
    if (root) rmSync(root, { recursive: true, force: true });
    mkdirSync(OUT, { recursive: true });
    if (!ONLY.length) writeFileSync(join(OUT, "shots.json"), JSON.stringify({ lang: LANG, shots: taken }, null, 1));
  });

  const context = async (device: Device): Promise<BrowserContext> => {
    const ctx = await browser.newContext({
      viewport: { width: device.width, height: device.height },
      hasTouch: device.touch,
      isMobile: device.touch,
      locale: LANG,
      timezoneId: "Europe/Paris",
      reducedMotion: "reduce",
    });
    // The clock is the context's: set once, before its pages open side by side.
    await ctx.clock.setFixedTime(A.NOW);
    await ctx.addInitScript({ path: join(__dirname, "..", "bridge-shim.js") });
    await ctx.addInitScript(interpose, [common(device), folders] as [Record<string, unknown>, Record<string, string>]);
    mkdirSync(join(OUT, "shots", device.id), { recursive: true });
    return ctx;
  };

  /** Takes one picture; what went wrong, or null. */
  async function take(ctx: BrowserContext, device: Device, screen: Screen): Promise<string | null> {
    const page = await ctx.newPage();
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    try {
      await page.goto(`http://127.0.0.1:${PORT}/`);
      await page.waitForFunction(() => "__gu" in window, undefined, { timeout: 20_000 });
      await page.locator(".view.home .fx[data-g]").first().waitFor({ timeout: 20_000 });
      await screen.go(new Gallery(page, device));
      await page.locator(screen.ready).first().waitFor({ timeout: 10_000 });
      await settle(page);
      const png = await page.screenshot({ animations: "disabled" });
      writeFileSync(join(OUT, "shots", device.id, `${screen.id}.webp`), await webp(painter, png));
      errors.push(...(await faults(page)));
      return errors.length ? errors.join(" | ") : null;
    } catch (e) {
      await page.screenshot({ path: join(OUT, "failed", `${device.id}-${screen.id}.png`) }).catch(() => {});
      return `${String(e).split("\n")[0]}${errors.length ? ` (${errors.join(" | ")})` : ""}`;
    } finally {
      await page.close();
    }
  }

  test("every screen on every device", async () => {
    const contexts = new Map<string, BrowserContext>();
    for (const d of devices) contexts.set(d.id, await context(d));
    const todo = devices.flatMap((device) =>
      screens.filter((s) => applies(s, device)).map((screen) => ({ device, screen })),
    );
    for (const { device, screen } of todo) {
      const { width, height } = device;
      taken.push({ device: device.id, screen: screen.id, width, height });
    }
    const problems: string[] = [];
    let next = 0;
    // Side by side: each page is a player of its own, they only share the core, which nothing here
    // changes.
    await Promise.all(
      Array.from({ length: PAGES }, async () => {
        while (next < todo.length) {
          const { device, screen } = todo[next++];
          // A second try: on a busy machine a page can be late once.
          const once = () => take(contexts.get(device.id)!, device, screen);
          const problem = (await once()) && (await once());
          if (problem) problems.push(`${device.id} · ${screen.id}: ${problem}`);
        }
      }),
    );
    console.log(`${todo.length - problems.length} of ${todo.length} pictures in ${OUT}`);
    expect(problems, "screens that do not open, or not for everyone").toEqual([]);
  });
});
