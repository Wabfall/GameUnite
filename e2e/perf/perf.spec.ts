// Performance bench (spec §2 and §7.5): startup, frames while browsing, memory, on a large
// generated library. Not part of `npm run e2e`: `npm run perf` (docs/building.md, "Performance bench").
//
// It measures through the same harness as the end-to-end suite: on Windows the real WebView2
// (DevTools port), on macOS and Linux the end-to-end bridge with Playwright's Chromium, which
// renders in the background with a software compositor: there, frame times are an upper bound
// and the main-thread numbers (long tasks, script, layout, DOM size) are the reliable part.
//
// Results: target/perf/<date>-<platform>.json and a table on stdout.

import { expect, test } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { BRIDGE, EXE, start, stop, type Running } from "../app";
import { makeBigLibrary, type BigLibrary } from "./library";

const GAMES = Number(process.env.GU_PERF_GAMES ?? 3000);
/** Held direction: the pad thread repeats every 105 ms (gu-input/src/repeat.rs). */
const REPEAT_MS = 105;

type Row = Record<string, string | number | null>;
const results: { step: string; [k: string]: unknown }[] = [];

/** Resident memory of a process, in MB. */
function rssMb(pid: number): number | null {
  try {
    if (process.platform === "win32") {
      const out = execFileSync("powershell.exe", [
        "-NoProfile",
        "-Command",
        `(Get-Process -Id ${pid}).WorkingSet64`,
      ]).toString();
      return Math.round(Number(out.trim()) / 2 ** 20);
    }
    const out = execFileSync("ps", ["-o", "rss=", "-p", String(pid)])
      .toString()
      .trim();
    return out ? Math.round(Number(out) / 1024) : null;
  } catch {
    return null;
  }
}

/** macOS: the memory the system charges to the process (what Activity Monitor shows). */
function footprintMb(pid: number): number | null {
  if (process.platform !== "darwin") return null;
  try {
    const out = execFileSync("footprint", ["-p", String(pid)], { stdio: ["ignore", "pipe", "ignore"] }).toString();
    const m = out.match(/Footprint:\s*([\d.]+)\s*(KB|MB|GB)/);
    if (!m) return null;
    const v = Number(m[1]);
    return Math.round(m[2] === "GB" ? v * 1024 : m[2] === "KB" ? v / 1024 : v);
  } catch {
    return null;
  }
}

/** The browser's processes by type (renderer, GPU…), through the browser's DevTools session. */
async function browserProcesses(r: Running): Promise<{ type: string; id: number }[]> {
  const s = await r.browser.newBrowserCDPSession();
  try {
    const info = (await s.send("SystemInfo.getProcessInfo")) as { processInfo: { type: string; id: number }[] };
    return info.processInfo;
  } finally {
    await s.detach().catch(() => {});
  }
}

/** Memory and DOM after a garbage collection: what the interface keeps, not what it has not freed yet. */
async function memory(r: Running, step: string): Promise<Row> {
  const gc = await r.page.context().newCDPSession(r.page);
  await gc.send("HeapProfiler.collectGarbage").catch(() => {});
  await gc.detach();
  const m = await cdpCounters(r);
  const dom = await r.page.evaluate(() => {
    const imgs = [...document.querySelectorAll("img")];
    const loaded = imgs.filter((i) => i.complete && i.naturalWidth > 0);
    return {
      imgs: imgs.length,
      imgsLoaded: loaded.length,
      // Decoded size of the loaded images (RGBA), what the renderer holds for them at most.
      decodedMb: Math.round(loaded.reduce((s, i) => s + i.naturalWidth * i.naturalHeight * 4, 0) / 2 ** 20),
      videos: document.querySelectorAll("video").length,
      posters: document.querySelectorAll(".poster").length,
    };
  });
  const layers = await layerCount(r);
  const procs = await browserProcesses(r);
  const renderers = procs.filter((p) => p.type === "renderer");
  const gpu = procs.find((p) => p.type === "GPU");
  const row: Row = {
    coreMb: rssMb(r.child.pid!),
    coreFootprintMb: footprintMb(r.child.pid!),
    rendererMb: renderers.reduce((s, p) => s + (rssMb(p.id) ?? 0), 0),
    rendererFootprintMb: renderers.length ? renderers.reduce((s, p) => s + (footprintMb(p.id) ?? 0), 0) || null : null,
    gpuMb: gpu ? rssMb(gpu.id) : null,
    jsHeapMb: Math.round((m.JSHeapUsedSize ?? 0) / 2 ** 20),
    layers,
    domNodes: m.Nodes ?? null,
    ...dom,
  };
  results.push({ step: `memory: ${step}`, ...row });
  return row;
}

/** Chromium's own memory breakdown (memory-infra): which allocator holds the renderer's memory. */
async function memoryInfra(r: Running, step: string): Promise<void> {
  try {
    await memoryInfraDump(r, step);
  } catch (e) {
    results.push({ step: `memory-infra: ${step}`, error: String(e) });
  }
}

async function memoryInfraDump(r: Running, step: string): Promise<void> {
  const s = await r.browser.newBrowserCDPSession();
  const chunks: unknown[] = [];
  s.on("Tracing.dataCollected", (e: { value: unknown[] }) => chunks.push(...e.value));
  const done = new Promise<void>((res) => s.once("Tracing.tracingComplete", () => res()));
  await s.send("Tracing.start", {
    transferMode: "ReportEvents",
    traceConfig: { includedCategories: ["disabled-by-default-memory-infra"], memoryDumpConfig: { triggers: [] } },
  });
  await s.send("Tracing.requestMemoryDump", { deterministic: true, levelOfDetail: "detailed" }).catch(() => {});
  await s.send("Tracing.end");
  await done;
  await s.detach().catch(() => {});
  const procs = await browserProcesses(r);
  const types = new Map(procs.map((p) => [p.id, p.type]));
  const out: Record<string, Record<string, number>> = {};
  for (const ev of chunks as {
    ph: string;
    pid: number;
    args?: { dumps?: { allocators?: Record<string, { attrs?: Record<string, { value: string }> }> } };
  }[]) {
    const al = ev.ph === "v" ? ev.args?.dumps?.allocators : undefined;
    if (!al) continue;
    const top: Record<string, number> = {};
    for (const [name, d] of Object.entries(al)) {
      // Top-level allocators and a few known children worth naming.
      if (
        name.split("/").length > 2 &&
        !/^(cc\/|skia\/sk_resource_cache|web_cache\/|blink_objects|discardable)/.test(name)
      )
        continue;
      const v = d.attrs?.effective_size?.value ?? d.attrs?.size?.value;
      if (!v) continue;
      const mb = Math.round(parseInt(v, 16) / 2 ** 20);
      if (mb >= 5) top[name] = mb;
    }
    out[`${types.get(ev.pid) ?? "?"}:${ev.pid}`] = top;
  }
  results.push({ step: `memory-infra: ${step}`, ...out });
}

/** Composited layers of the page (each one costs GPU memory). */
async function layerCount(r: Running): Promise<number | null> {
  const cdp = await r.page.context().newCDPSession(r.page);
  try {
    const got = new Promise<number>((res) =>
      cdp.on("LayerTree.layerTreeDidChange", (e: { layers?: unknown[] }) => e.layers && res(e.layers.length)),
    );
    await cdp.send("LayerTree.enable");
    return await Promise.race([got, new Promise<null>((res) => setTimeout(() => res(null), 2000))]);
  } catch {
    return null;
  } finally {
    await cdp.detach().catch(() => {});
  }
}

/** Records frame intervals and long tasks in the page from now on. */
async function probeStart(r: Running): Promise<void> {
  await r.page.evaluate(() => {
    const w = window as unknown as {
      __perf?: { frames: number[]; long: number[]; stop: boolean; obs?: PerformanceObserver };
    };
    w.__perf?.obs?.disconnect();
    const p = {
      frames: [] as number[],
      long: [] as number[],
      stop: false,
      obs: undefined as PerformanceObserver | undefined,
    };
    w.__perf = p;
    let last = performance.now();
    const tick = (t: number) => {
      p.frames.push(t - last);
      last = t;
      if (!p.stop) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    (p as unknown as { blank: number[] }).blank = [];
    const sample = () => {
      if (p.stop) return;
      let n = 0;
      for (const i of document.querySelectorAll<HTMLImageElement>(".view:not([hidden]) img.art")) {
        const b = i.getBoundingClientRect();
        if (
          b.bottom > 0 &&
          b.top < innerHeight &&
          b.right > 0 &&
          b.left < innerWidth &&
          !(i.complete && i.naturalWidth)
        )
          n++;
      }
      (p as unknown as { blank: number[] }).blank.push(n);
      setTimeout(sample, 100);
    };
    sample();
    try {
      p.obs = new PerformanceObserver((l) => {
        for (const e of l.getEntries()) p.long.push(e.duration);
      });
      p.obs.observe({ type: "longtask" });
    } catch {
      // WebKit has no long task timing.
    }
  });
}

/** One DevTools session per page: Chromium's counters start when a session enables them. */
const sessions = new WeakMap<Running, import("@playwright/test").CDPSession>();
async function cdpCounters(r: Running): Promise<Record<string, number>> {
  let cdp = sessions.get(r);
  if (!cdp) {
    cdp = await r.page.context().newCDPSession(r.page);
    await cdp.send("Performance.enable", { timeDomain: "threadTicks" });
    sessions.set(r, cdp);
  }
  const { metrics } = (await cdp.send("Performance.getMetrics")) as { metrics: { name: string; value: number }[] };
  return Object.fromEntries(metrics.map((x) => [x.name, x.value]));
}

const pct = (xs: number[], p: number) => {
  if (!xs.length) return 0;
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor((p / 100) * s.length))];
};

/** Runs `body` (input at the pad's pace) and records frames, long tasks and main-thread time. */
async function measure(r: Running, step: string, body: () => Promise<void>): Promise<Row> {
  const before = await cdpCounters(r);
  await probeStart(r);
  const t0 = Date.now();
  await body();
  const wall = Date.now() - t0;
  const { frames, long, blank } = await r.page.evaluate(() => {
    const p = (window as unknown as { __perf: { frames: number[]; long: number[]; stop: boolean } }).__perf;
    p.stop = true;
    return { frames: p.frames.slice(1), long: p.long, blank: (p as unknown as { blank: number[] }).blank };
  });
  const after = await cdpCounters(r);
  const d = (k: string) => Math.round(((after[k] ?? 0) - (before[k] ?? 0)) * 1000);
  const row: Row = {
    seconds: Math.round(wall / 100) / 10,
    frames: frames.length,
    fps: Math.round((frames.length / wall) * 1000),
    frameP50: Math.round(pct(frames, 50) * 10) / 10,
    frameP95: Math.round(pct(frames, 95) * 10) / 10,
    frameMax: Math.round(Math.max(0, ...frames)),
    over33ms: frames.filter((f) => f > 33.4).length,
    longTasks: long.length,
    longTaskMs: Math.round(long.reduce((s, x) => s + x, 0)),
    longTaskMax: Math.round(Math.max(0, ...long)),
    scriptMs: d("ScriptDuration"),
    layoutMs: d("LayoutDuration"),
    styleMs: d("RecalcStyleDuration"),
    taskMs: d("TaskDuration"),
    layouts: (after.LayoutCount ?? 0) - (before.LayoutCount ?? 0),
    // Covers on screen still without their image, sampled every 100 ms.
    blankTilesMax: Math.max(0, ...blank),
    blankSamplesPct: blank.length ? Math.round((blank.filter((b) => b > 0).length / blank.length) * 100) : 0,
  };
  results.push({ step, ...row });
  return row;
}

const press = async (r: Running, key: string, times: number) => {
  for (let i = 0; i < times; i++) {
    await r.page.keyboard.press(key);
    await r.page.waitForTimeout(REPEAT_MS);
  }
};

/** Starts GameUnite on `lib` and waits for the home with its covers on screen. */
async function boot(lib: BigLibrary, port: number, step: string): Promise<Running> {
  const t0 = Date.now();
  const r = await start(lib, port, {});
  const tBridge = Date.now() - t0;
  await r.page.locator(".track > .row").first().waitFor({ state: "visible", timeout: 120_000 });
  const tRows = Date.now() - t0;
  await r.page.locator(".fx.f").first().waitFor({ timeout: 30_000 });
  // Every cover of the first rows that is on screen has its image.
  await r.page.waitForFunction(
    () => {
      const vis = [...document.querySelectorAll<HTMLImageElement>(".track img.art")].filter((i) => {
        const b = i.getBoundingClientRect();
        return b.bottom > 0 && b.top < innerHeight && b.right > 0 && b.left < innerWidth;
      });
      return vis.length > 0 && vis.every((i) => i.complete);
    },
    undefined,
    { timeout: 120_000, polling: 50 },
  );
  const tCovers = Date.now() - t0;
  results.push({
    step,
    processAndPageMs: tBridge,
    homeRowsMs: tRows,
    coversOnScreenMs: tCovers,
    note: BRIDGE ? "includes launching Chromium (bridge)" : "WebView2",
  });
  await r.page.mouse.move(1, 1);
  return r;
}

/** The core's own timings from its log (import, roots). */
function coreLog(lib: BigLibrary): string[] {
  const dir = join(lib.data, "logs");
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .flatMap((f) => readFileSync(join(dir, f), "utf8").split("\n"))
    .filter((l) => /import|roots:|start:|games|thumbnail|WARN|ERROR/i.test(l))
    .slice(0, 40);
}

/**
 * The longest warm start accepted, in ms (docs/performance.md). Far above what it takes, for slow
 * runners, and far below what a query that grows with the square of the library costs.
 */
const WARM_MAX_MS = Number(process.env.GU_PERF_WARM_MAX_MS ?? 4000);

let root = "";
let lib: BigLibrary;
let r: Running | undefined;

test.beforeAll(() => {
  test.setTimeout(5 * 60_000);
  if (!existsSync(EXE)) throw new Error(`${EXE} is missing: build it first (docs/building.md, "Performance bench")`);
  root = mkdtempSync(join(tmpdir(), "gu-perf-"));
  lib = makeBigLibrary(root, GAMES);
});

test.afterEach(async () => {
  if (r) await stop(r);
  r = undefined;
});

test.afterAll(() => {
  const out = join(__dirname, "..", "..", "target", "perf");
  mkdirSync(out, { recursive: true });
  const name = `${new Date().toISOString().slice(0, 16).replace(/[:T]/g, "-")}-${process.platform}`;
  const report = {
    date: new Date().toISOString(),
    platform: process.platform,
    engine: BRIDGE ? "Chromium (Playwright, headless, through the e2e bridge)" : "WebView2",
    exe: EXE,
    games: lib.games,
    systems: lib.systems.length,
    results,
    coreLog: coreLog(lib),
  };
  writeFileSync(join(out, `${name}.json`), JSON.stringify(report, null, 2));
  for (const x of results) console.log(JSON.stringify(x));
  console.log(`\nreport: ${join(out, `${name}.json`)}`);
  if (!process.env.GU_PERF_KEEP) rmSync(root, { recursive: true, force: true });
  else console.log(`library kept in ${root}`);
});

// `npm run perf:startup` runs this one alone, on every pull request: a start that got four times
// slower went unseen between two releases.
test("startup", async () => {
  test.setTimeout(5 * 60_000);
  // 1. First start: empty thumbnail cache, the import from the gamelists.
  r = await boot(lib, 9480, `cold start (${lib.games} games, empty thumbnail cache)`);
  await r.page.waitForTimeout(3000);
  await memory(r, "home, idle after cold start");
  await stop(r);

  // 2. Second start: thumbnails cached, the database already there. The best of three.
  const warm: number[] = [];
  for (let i = 0; i < 3; i++) {
    r = await boot(lib, 9481 + i, "warm start");
    warm.push(Number(results.at(-1)?.coversOnScreenMs));
    if (i < 2) await stop(r);
  }
  await r!.page.waitForTimeout(3000);
  await memory(r!, "home, idle after warm start");
  expect(Math.min(...warm), `warm starts: ${warm.join(", ")} ms`).toBeLessThan(WARM_MAX_MS);
});

test("browsing", async () => {
  test.setTimeout(15 * 60_000);
  const big = lib.systems[0];
  r = await boot(lib, 9490, "start before browsing");
  await r.page.waitForTimeout(3000);

  // 3. The home at the pad's pace: along each row, then down.
  const rows = await r.page.locator(".track > .row").count();
  await measure(r, `home: ${rows} rows, 15 steps right in each`, async () => {
    for (let i = 0; i < rows; i++) {
      await press(r!, "ArrowRight", 15);
      await press(r!, "ArrowDown", 1);
    }
  });
  await memory(r, "home after browsing every row");
  await memoryInfra(r, "home after browsing every row");

  // 4. Resting on a game with a preview video (default delay), 8 s.
  await measure(r, "home: idle 8 s (preview video if the focused game has one)", async () => {
    await r!.page.waitForTimeout(8000);
  });

  // 5. The biggest console's grid, from top to bottom while held.
  await r.page.locator(`.top [data-tab="systems"]`).click();
  await r.page.locator(`.view:not([hidden]) [data-sys="${big.id}"]`).first().click();
  await r.page.locator(".view:not([hidden]) .grid.posters .poster").first().waitFor({ timeout: 30_000 });
  const cols = await r.page.evaluate(() => {
    const ps = [...document.querySelectorAll<HTMLElement>(".view:not([hidden]) .grid.posters .poster")];
    const top = ps[0]?.getBoundingClientRect().top;
    return ps.filter((p) => p.getBoundingClientRect().top === top).length || 1;
  });
  await r.page.waitForTimeout(1500);
  await memory(r, `${big.id} grid opened (${big.games} games)`);
  const downs = Math.ceil(big.games / cols);
  await measure(r, `${big.id} grid: held down to the end (${downs} rows of ${cols})`, async () => {
    await press(r!, "ArrowDown", downs);
  });
  await r.page.waitForTimeout(1500);
  await memory(r, `${big.id} grid at the end`);
  await memoryInfra(r, `${big.id} grid at the end`);
  await measure(r, `${big.id} grid: held up back to the top`, async () => {
    await press(r!, "ArrowUp", downs);
  });

  // 6. Back to the home: what the grid leaves behind.
  await r.page.keyboard.press("Escape");
  await r.page.waitForTimeout(400);
  await r.page.locator(`.top [data-tab="home"]`).click();
  await r.page.waitForTimeout(2000);
  await memory(r, "home after the grid (systems tab still mounted)");
  // Is what stays reclaimable? Chromium drops its caches on a memory pressure signal.
  const mp = await r.browser.newBrowserCDPSession();
  await mp.send("Memory.simulatePressureNotification", { level: "critical" }).catch(() => {});
  await mp.detach();
  const pp = await r.page.context().newCDPSession(r.page);
  await pp.send("Memory.simulatePressureNotification", { level: "critical" }).catch(() => {});
  await pp.detach();
  await r.page.waitForTimeout(2000);
  await memory(r, "home after the grid, after a memory pressure signal");

  // 7. Search: typing filters 3,000 games.
  await r.page.locator(`.top [data-tab="search"]`).click();
  await r.page.waitForTimeout(800);
  await memory(r, "search tab open");
});
