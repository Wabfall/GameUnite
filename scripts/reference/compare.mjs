// Compares two galleries (`npm run gallery`) and names the screens that changed:
//
//   node scripts/reference/compare.mjs <before> <after> [out]
//
// `before` and `after` are `target/gallery` folders. `out` gets `changes.json`, `summary.md` (for the
// pull request) and, for each changed screen, a picture: before, after, and what differs in red.
// A change is not a failure: it is there to be looked at.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** A colour closer than this (0-255, on every channel) is the same: fonts and WebP. */
const TOLERANCE = 40;
/** Fewer different pixels than this share of the picture is noise. */
const NOISE = 0.0005;

/** What to do with every picture of the two lists (`{device, screen, width, height}`). */
export function pair(before, after) {
  const key = (s) => `${s.device}/${s.screen}`;
  const old = new Map(before.map((s) => [key(s), s]));
  const now = new Map(after.map((s) => [key(s), s]));
  return {
    added: [...now.keys()].filter((k) => !old.has(k)),
    removed: [...old.keys()].filter((k) => !now.has(k)),
    both: [...now.keys()].filter((k) => old.has(k)),
  };
}

/** The Markdown of the pull request: one line per screen, with the devices where it changed. */
export function summary({ added, removed, changed, same }) {
  const byScreen = (keys) => {
    const m = new Map();
    for (const k of keys) {
      const [device, screen] = k.split("/");
      m.set(screen, [...(m.get(screen) ?? []), device]);
    }
    return [...m].map(([screen, devices]) => `- \`${screen}\` — ${devices.join(", ")}`);
  };
  const part = (title, keys) => (keys.length ? ["", `### ${title}`, "", ...byScreen(keys)] : []);
  const total = added.length + removed.length + changed.length;
  return [
    "## Screens",
    "",
    total
      ? `${changed.length} pictures changed, ${added.length} new, ${removed.length} gone, ${same} identical. Look at each one: a change that this pull request does not announce is a regression.`
      : `No screen changed (${same} pictures).`,
    ...part(
      "Changed",
      changed.map((c) => c.key),
    ),
    ...part("New", added),
    ...part("Gone", removed),
    "",
  ].join("\n");
}

/** Runs in the page: how many pixels differ, and the three pictures side by side when enough do. */
async function look([a, b, tolerance, noise]) {
  const load = async (b64) => {
    const i = new Image();
    i.src = `data:image/webp;base64,${b64}`;
    await i.decode();
    return i;
  };
  const [x, y] = await Promise.all([load(a), load(b)]);
  const w = Math.max(x.naturalWidth, y.naturalWidth);
  const h = Math.max(x.naturalHeight, y.naturalHeight);
  const pixels = (i) => {
    const c = new OffscreenCanvas(w, h).getContext("2d", { willReadFrequently: true });
    c.drawImage(i, 0, 0);
    return c.getImageData(0, 0, w, h);
  };
  const [p, q] = [pixels(x), pixels(y)];
  const marked = new ImageData(new Uint8ClampedArray(q.data), w, h);
  // A pixel is the same when the other picture has its colour there or right next to it: text drawn
  // a fraction of a pixel away is not a change.
  const near = (from, to, x, y) => {
    const k = (y * w + x) * 4;
    for (let j = Math.max(0, y - 1); j <= Math.min(h - 1, y + 1); j++)
      for (let i = Math.max(0, x - 1); i <= Math.min(w - 1, x + 1); i++) {
        const m = (j * w + i) * 4;
        if (
          Math.abs(from[k] - to[m]) <= tolerance &&
          Math.abs(from[k + 1] - to[m + 1]) <= tolerance &&
          Math.abs(from[k + 2] - to[m + 2]) <= tolerance &&
          Math.abs(from[k + 3] - to[m + 3]) <= tolerance
        )
          return true;
      }
    return false;
  };
  let n = 0;
  for (let j = 0; j < h; j++)
    for (let i = 0; i < w; i++) {
      const k = (j * w + i) * 4;
      if (near(p.data, q.data, i, j) && near(q.data, p.data, i, j)) {
        for (let c = 0; c < 3; c++) marked.data[k + c] = q.data[k + c] * 0.35;
      } else {
        n++;
        marked.data.set([255, 40, 40, 255], k);
      }
    }
  const share = n / (w * h);
  if (share <= noise) return { share };
  const c = document.createElement("canvas");
  c.width = w * 3 + 32;
  c.height = h;
  const g = c.getContext("2d");
  g.drawImage(x, 0, 0);
  g.drawImage(y, w + 16, 0);
  g.putImageData(marked, (w + 16) * 2, 0);
  return { share, picture: c.toDataURL("image/webp", 0.8).split(",")[1] };
}

export async function compare(before, after, out) {
  const read = (dir) => JSON.parse(readFileSync(join(dir, "shots.json"), "utf8")).shots;
  const { added, removed, both } = pair(read(before), read(after));
  const file = (dir, key) => join(dir, "shots", `${key}.webp`);
  const changed = [];
  const todo = both.filter((k) => !readFileSync(file(before, k)).equals(readFileSync(file(after, k))));
  if (out) {
    if (existsSync(join(out, "changes.json"))) rmSync(out, { recursive: true, force: true });
    mkdirSync(out, { recursive: true });
  }
  if (todo.length) {
    const { chromium } = await import("@playwright/test");
    const browser = await chromium.launch();
    let next = 0;
    await Promise.all(
      Array.from({ length: Math.max(2, Math.min(6, availableParallelism() / 2)) }, async () => {
        const page = await browser.newPage();
        while (next < todo.length) {
          const key = todo[next++];
          const b64 = (dir) => readFileSync(file(dir, key)).toString("base64");
          const { share, picture } = await page.evaluate(look, [b64(before), b64(after), TOLERANCE, NOISE]);
          if (!picture) continue;
          changed.push({ key, share });
          if (out) {
            const to = join(out, `${key}.webp`);
            mkdirSync(dirname(to), { recursive: true });
            writeFileSync(to, Buffer.from(picture, "base64"));
          }
        }
        await page.close();
      }),
    );
    await browser.close();
  }
  changed.sort((a, b) => (a.key < b.key ? -1 : 1));
  const result = { added, removed, changed, same: both.length - changed.length };
  if (out) {
    writeFileSync(join(out, "changes.json"), JSON.stringify(result, null, 1));
    writeFileSync(join(out, "summary.md"), summary(result));
  }
  return result;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [before, after, out] = process.argv.slice(2);
  if (!before || !after) {
    console.error("usage: node scripts/reference/compare.mjs <before> <after> [out]");
    process.exit(2);
  }
  const r = await compare(before, after, out);
  console.log(summary(r));
  for (const c of r.changed) console.log(`${c.key}: ${(c.share * 100).toFixed(2)} %`);
}
