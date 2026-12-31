// `npm run coverage`: how much of the code the tests run, and a failure when that goes down.
//
// Rust: every line run by the unit tests and by the end-to-end tests together, since a command of the
// app is mostly tested through its interface. The interface: the logic (`ui/src/lib`), by its own
// tests; its views are tested end to end, which is not counted.
//
//   npm run coverage            all of it (about 6 minutes; macOS or Linux, like the bridge the tests use)
//   npm run coverage -- --ui    the interface alone
//
// Needs cargo-llvm-cov and the toolchain's llvm-tools (docs/building.md). Reports: target/coverage/.
import { execFileSync, spawnSync } from "node:child_process";
import { appendFileSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(import.meta.dirname, "..");
const OUT = join(ROOT, "target", "coverage");
// Lines run, in percent. A floor, not a goal: raised when the measure rises for good, never lowered
// to let a change through.
const FLOORS = { rust: 78, ui: 60 };

function run(cmd, args, env = process.env) {
  console.log(`\n> ${cmd} ${args.join(" ")}`);
  const r = spawnSync(cmd, args, { cwd: ROOT, stdio: "inherit", env });
  if (r.status !== 0) process.exit(r.status ?? 1);
}

function ui() {
  run("npm", ["--prefix", "ui", "run", "coverage"]);
  const { total } = JSON.parse(readFileSync(join(ROOT, "target/coverage-ui/coverage-summary.json"), "utf8"));
  return { count: total.lines.total, covered: total.lines.covered };
}

function rust() {
  mkdirSync(OUT, { recursive: true });
  // The profiles of an earlier run would count too.
  for (const f of readdirSync(OUT)) if (/\.(profraw|profdata)$|profraw-list$/.test(f)) rmSync(join(OUT, f));
  // No debug info: a build folder three times smaller, and the lines are counted without it.
  const base = { ...process.env, CARGO_TARGET_DIR: OUT, CARGO_PROFILE_DEV_DEBUG: "0", CARGO_PROFILE_TEST_DEBUG: "0" };
  const shown = execFileSync("cargo", ["llvm-cov", "show-env"], { cwd: ROOT, env: base, encoding: "utf8" });
  const set = Object.fromEntries(
    [...shown.matchAll(/^(\w+)=(['"]?)(.*)\2$/gm)].map(([, name, , value]) => [name, value]),
  );
  const env = { ...base, ...set };
  run("cargo", ["test", "--workspace"], env);
  run("npm", ["--prefix", "ui", "run", "build"]);
  run("cargo", ["build", "-p", "gameunite", "--features", "e2e-bridge"], env);
  // One file for each start of the app, which writes it as it goes (src-tauri/src/e2e_bridge.rs).
  run("npm", ["run", "e2e"], {
    ...env,
    GU_EXE: join(OUT, "debug", "gameunite"),
    LLVM_PROFILE_FILE: join(OUT, "e2e-%p.profraw"),
  });
  // `all`: the profile of an app stopped while it was writing cannot be read, the others can.
  const lcov = join(OUT, "rust.lcov");
  run("cargo", ["llvm-cov", "report", "--failure-mode=all", "--lcov", "--output-path", lcov], env);
  return countRust(readFileSync(lcov, "utf8"));
}

/** The lines of the `#[cfg(test)] mod … { … }` of a file: tests run themselves, that is no measure. */
export function testLines(source) {
  const lines = source.split("\n");
  const out = new Set();
  for (let i = 0; i < lines.length - 1; i++) {
    if (!/^#\[cfg\((test|all\(test\b.*)\)\]$/.test(lines[i])) continue;
    let end = i + 1;
    while (end < lines.length && lines[end] !== "}" && !/^(mod|use) .*;$/.test(lines[end])) end++;
    for (let l = i; l <= end; l++) out.add(l + 1);
    i = end;
  }
  return out;
}

/** The lines of an LCOV report, by crate, without those of the tests. */
export function countRust(lcov, read = (file) => readFileSync(file, "utf8")) {
  const total = { count: 0, covered: 0 };
  const parts = new Map();
  for (const record of lcov.split("end_of_record")) {
    const file = record.match(/^SF:(.*)$/m)?.[1];
    if (!file) continue;
    const name = relative(ROOT, file).split(/[\\/]/).slice(0, 2).join("/").replace("src-tauri/src", "src-tauri");
    const part = parts.get(name) ?? { count: 0, covered: 0 };
    const skip = testLines(read(file));
    for (const [, line, times] of record.matchAll(/^DA:(\d+),(\d+)/gm)) {
      if (skip.has(Number(line))) continue;
      for (const p of [part, total]) {
        p.count++;
        if (times !== "0") p.covered++;
      }
    }
    parts.set(name, part);
  }
  return { ...total, parts: [...parts].sort(([a], [b]) => a.localeCompare(b)) };
}

const percent = (p) => (100 * p.covered) / Math.max(p.count, 1);
function main() {
  const only = process.argv.includes("--ui");
  const results = { ui: ui(), ...(only ? {} : { rust: rust() }) };

  const NAMES = { rust: "Rust, unit and end-to-end tests", ui: "Interface, its logic" };
  const lines = ["## Lines run by the tests", "", "| | Lines | Run | Floor |", "|---|---:|---:|---:|"];
  const low = [];
  for (const [id, r] of Object.entries(results)) {
    lines.push(`| ${NAMES[id]} | ${r.count} | ${percent(r).toFixed(1)} % | ${FLOORS[id]} % |`);
    if (percent(r) < FLOORS[id]) low.push(`${NAMES[id]}: ${percent(r).toFixed(1)} %, under the floor of ${FLOORS[id]} %`);
  }
  if (results.rust) {
    lines.push("", "| Rust, by part | Lines | Run |", "|---|---:|---:|");
    for (const [name, p] of results.rust.parts) lines.push(`| ${name} | ${p.count} | ${percent(p).toFixed(1)} % |`);
  }
  console.log(`\n${lines.join("\n")}\n`);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${lines.join("\n")}\n`);
  if (low.length) {
    console.error(low.join("\n"));
    process.exit(1);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
