// Downloads for the contracts check. Nothing that comes from here is ever run: the files are
// unpacked, then read.
import { createHash } from "node:crypto";
import { createReadStream, createWriteStream, existsSync, renameSync } from "node:fs";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";

async function get(url) {
  const headers = {};
  if (url.startsWith("https://api.github.com/") && process.env.GITHUB_TOKEN)
    headers.authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  for (let attempt = 1; ; attempt++) {
    try {
      const r = await fetch(url, { headers });
      if (r.ok) return r;
      throw new Error(`${url}: HTTP ${r.status}`);
    } catch (e) {
      if (attempt === 3) throw e;
      await new Promise((ok) => setTimeout(ok, attempt * 2000));
    }
  }
}

export const json = async (url) => (await get(url)).json();
export const text = async (url) => (await get(url)).text();

async function sha256(file) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(file), hash);
  return hash.digest("hex");
}

/** A server that stops sending: given up after this long without a byte. */
const STALLED_MS = 30_000;

async function save(url, file) {
  const stop = new AbortController();
  let timer;
  const alive = () => {
    clearTimeout(timer);
    timer = setTimeout(() => stop.abort(new Error(`${url}: nothing received for ${STALLED_MS / 1000} s`)), STALLED_MS);
  };
  alive();
  try {
    const r = await fetch(url, { signal: stop.signal });
    if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
    const watched = new TransformStream({
      transform(chunk, to) {
        alive();
        to.enqueue(chunk);
      },
    });
    await pipeline(Readable.fromWeb(r.body.pipeThrough(watched)), createWriteStream(file), { signal: stop.signal });
  } finally {
    clearTimeout(timer);
  }
}

/** Downloads once; a file that is not the announced one is refused. */
export async function download({ url, sha256: expected }, file) {
  if (existsSync(file)) return;
  const part = `${file}.part`;
  for (let attempt = 1; ; attempt++) {
    try {
      await save(url, part);
      break;
    } catch (e) {
      if (attempt === 3) throw e;
    }
  }
  if (expected) {
    const found = await sha256(part);
    if (found !== expected) throw new Error(`${url}: SHA-256 ${found}, expected ${expected}`);
  }
  renameSync(part, file);
}
