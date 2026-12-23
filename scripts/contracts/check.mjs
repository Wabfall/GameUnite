// Do the outside apps still have what GameUnite expects of them? (docs/reference/apps.md)
//
//   npm run contracts                    checks the builds newer than the ones already checked
//   npm run contracts -- --all           checks every build again
//   npm run contracts -- --app dolphin   only these apps (repeat it for several)
//   npm run contracts -- --accept        writes what was found in catalog/checked.json
//   npm run contracts -- --offline       only says which contracts changed since their check
//   npm run contracts -- --report f.md   writes the result as Markdown (the weekly job)
//
// `catalog/contracts.json` lists the names GameUnite relies on. Each build is downloaded from its
// official source, unpacked and read: a name that the checked build had and that the new one no
// longer has is a setting, an option or a screen that was renamed or removed.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { CORES, TARGETS, builds, renamed } from "./builds.mjs";
import { names } from "./names.mjs";
import { download } from "./net.mjs";
import { markdown, summary } from "./report.mjs";
import { unpack } from "./unpack.mjs";
import { Words, readable } from "./words.mjs";

const ROOT = join(import.meta.dirname, "..", "..");
const read = (file) => JSON.parse(readFileSync(join(ROOT, file), "utf8"));

/** Changes when a name is added to the contract or removed: the app has to be read again. */
export function fingerprint(wanted) {
  return createHash("sha256")
    .update([...wanted.keys()].sort().join("\n"))
    .digest("hex")
    .slice(0, 12);
}

/** Compares what a build has with what was found in the checked one. */
export function judge(wanted, has, checked) {
  const absent = [...wanted.keys()].filter((n) => readable(n) && !has(n));
  const known = new Set(checked?.absent ?? []);
  return { absent, missing: checked ? absent.filter((n) => !known.has(n)) : [] };
}

async function pool(jobs, width) {
  const queue = [...jobs];
  await Promise.all(
    Array.from({ length: width }, async () => {
      for (let job = queue.shift(); job; job = queue.shift()) await job();
    }),
  );
}

async function look(app, target, build, wanted, checked) {
  const row = { app: app.id, name: app.name, target, version: build.version, from: checked?.version ?? null };
  if (build.readable === false) return { ...row, state: "version only", missing: [], absent: [] };
  try {
    const dir = join(ROOT, "target", "contracts", app.id, target, build.version.replace(/[^\w.-]/g, "_"));
    mkdirSync(dir, { recursive: true });
    const files = [];
    for (const part of build.parts ?? [build]) {
      const archive = join(dir, part.file.replace(/[^\w.-]/g, "_"));
      await download(part, archive);
      files.push(...unpack(app, target, build, archive));
    }
    if (!files.length)
      // Nothing to record: GameUnite would install this build and not find it.
      return { ...row, state: "broken", missing: [`the program (${build.exe ?? build.app ?? app.id})`] };
    const words = new Words();
    for (const f of files) words.add(readFileSync(f));
    const { absent, missing } = judge(wanted, (n) => words.has(n), checked);
    return { ...row, state: missing.length ? "broken" : checked ? "holds" : "new", missing, absent };
  } catch (e) {
    return { ...row, state: "not read", missing: [], note: e.message };
  }
}

function options(argv) {
  const out = { apps: [] };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--app") out.apps.push(argv[++i]);
    else if (argv[i] === "--report") out.report = argv[++i];
    else if (["--all", "--accept", "--offline"].includes(argv[i])) out[argv[i].slice(2)] = true;
    else throw new Error(`unknown option ${argv[i]}`);
  }
  return out;
}

async function main(argv) {
  const opts = options(argv);
  const contracts = read("catalog/contracts.json").apps;
  const catalogue = read("catalog/emulators.json").emulators;
  const FILE = join(ROOT, "catalog", "checked.json");
  const checked = existsSync(FILE) ? JSON.parse(readFileSync(FILE, "utf8")) : {};

  if (opts.offline) {
    const stale = Object.entries(checked).flatMap(([id, targets]) =>
      Object.entries(targets)
        .filter(([t, c]) => c.contract && c.contract !== fingerprint(names(contracts[id] ?? {}, t)))
        .map(([t]) => `${id} (${TARGETS[t]})`),
    );
    if (!stale.length) return 0;
    console.error(`✗ What GameUnite expects changed, and was not looked for in: ${stale.join(", ")}`);
    console.error("  Run: npm run contracts -- --accept, then read the names it did not find.");
    return 1;
  }

  const rows = [];
  const jobs = [...catalogue, CORES]
    .filter((a) => !opts.apps.length || opts.apps.includes(a.id))
    .map((app) => async () => {
      let list;
      try {
        list = await builds(app);
      } catch (e) {
        rows.push({ app: app.id, name: app.name, target: null, state: "not read", missing: [], note: e.message });
        return;
      }
      for (const [target, build] of Object.entries(list)) {
        const wanted = names(contracts[app.id] ?? {}, target);
        const before = checked[app.id]?.[target];
        const lost = await renamed(app, target, build);
        if (lost) rows.push(lost);
        const same =
          before?.version === build.version && (build.readable === false || before.contract === fingerprint(wanted));
        if (same && !opts.all) {
          rows.push({ app: app.id, name: app.name, target, version: build.version, state: "checked", missing: [] });
          continue;
        }
        const row = await look(app, target, build, wanted, before);
        rows.push(row);
        if (opts.accept && row.absent && (row.state !== "broken" || opts.apps.includes(app.id))) {
          (checked[app.id] ??= {})[target] = {
            version: build.version,
            on: new Date().toISOString().slice(0, 10),
            contract: row.state === "version only" ? undefined : fingerprint(wanted),
            absent: row.absent?.length ? row.absent.sort() : undefined,
          };
        }
      }
    });
  await pool(jobs, 4);
  const order = Object.keys(TARGETS);
  rows.sort((a, b) => a.app.localeCompare(b.app) || order.indexOf(a.target) - order.indexOf(b.target));

  if (opts.accept) {
    const sorted = Object.fromEntries(
      Object.entries(checked)
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([id, t]) => [id, Object.fromEntries(order.filter((o) => t[o]).map((o) => [o, t[o]]))]),
    );
    writeFileSync(FILE, `${JSON.stringify(sorted, null, 2)}\n`);
  }
  if (opts.report) writeFileSync(opts.report, markdown(rows));
  console.log(summary(rows));
  return rows.some((r) => r.state === "broken") && !opts.accept ? 1 : 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url))
  process.exit(await main(process.argv.slice(2)));
