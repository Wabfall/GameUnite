#!/usr/bin/env node
// Builds GameUnite for one platform on this machine and adds it to the GitHub release of a tag,
// like `.github/workflows/release.yml`, without GitHub Actions. Each machine adds its platform
// to a draft release (the PC for Windows, the Mac for macOS, Linux for the AppImage, any of them
// for Android), then `--publish` checks the files, writes `latest.json` and makes the release
// public once every platform is on it: until then no installed copy sees the new version. The
// workflow ends with the same `--publish`, and a platform it could not build can be added here.
//
//   node scripts/release-local.mjs <tag> [--platform windows|macos|linux|android] [options]
//   node scripts/release-local.mjs <tag> --publish
//
//   --platform P        what to build; default: this machine's desktop platform. Windows also
//                       builds on macOS or Linux, cross-compiled with cargo-xwin (see windowsBuild)
//   --dry-run           build, collect and check the signatures; publish nothing
//   --skip-build        reuse the bundle already in target/ (after a dry run)
//   --no-install        skip `npm ci`
//   --no-screenscraper  build without the ScreenScraper developer account (scraping then needs
//                       each user's own developer credentials)
//   --pretty-dmg        macOS: lay the DMG window out with Finder (opens Finder windows and needs
//                       the Automation permission); by default the DMG is built like on CI
//   --publish           make the draft release public; refused while a platform is missing or a
//                       signature is wrong
//   --allow-missing     with --publish: publish anyway (those platforms get no update)
//
// Environment (never committed):
//   TAURI_SIGNING_PRIVATE_KEY, TAURI_SIGNING_PRIVATE_KEY_PASSWORD  updater key, path or content
//   GU_SS_DEVID, GU_SS_DEVPASSWORD                                  ScreenScraper developer account
//   ANDROID_KEYSTORE_FILE (or ANDROID_KEYSTORE_BASE64), ANDROID_KEYSTORE_PASSWORD,
//   ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD                         Android release key
//
// The tag must be `v<version of src-tauri/tauri.conf.json>`, pushed, and checked out with no
// local change. Run the machines one after another, not at the same time: each run rewrites the
// release's latest.json with its own platform added.

import { spawnSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import {
  copyFileSync,
  createReadStream,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { homedir, tmpdir, userInfo } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { releaseNotes } from "./release-ready.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The updater keys of each desktop platform, as tauri-plugin-updater looks them up. */
export const UPDATER_KEYS = {
  windows: ["windows-x86_64"],
  // The universal archive serves both: the updater never asks for `darwin-universal`.
  macos: ["darwin-aarch64", "darwin-x86_64"],
  linux: ["linux-x86_64"],
};
const PLATFORMS = ["windows", "macos", "linux", "android"];

/** The Windows target when the installer is cross-compiled from macOS or Linux (cargo-xwin). */
export const WINDOWS_CROSS = "x86_64-pc-windows-msvc";

/** Every target a release builds: the per-target variables below are set for all of them. */
const RELEASE_TARGETS = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "aarch64-linux-android",
  "x86_64-pc-windows-msvc",
];

/** Environment that keeps the builder's folders out of the binaries. rustc and C compilers write
 * source paths into them (panic messages, `file!()`, `__FILE__`): the dependencies' sources live
 * under ~/.cargo, so without this a release carries the home folder and its user name. The home
 * folder becomes `~` and the checkout `.` (rustc uses the last matching prefix, so the checkout
 * comes after the home folder that holds it; either way no user name is left).
 * Per-target variables (`CARGO_TARGET_<T>_RUSTFLAGS`, `CFLAGS_<t>`), never RUSTFLAGS: cargo-xwin
 * merges a target's flags into its own linker flags, where RUSTFLAGS would replace them. The C
 * flags skip the MSVC target, whose compiler is clang-cl. */
export function pathRemapEnv({ home, checkout, env = process.env }) {
  const pairs = [
    [home, "~"],
    [checkout, "."],
  ].filter(([from]) => from);
  const rust = pairs.map(([from, to]) => `--remap-path-prefix=${from}=${to}`).join(" ");
  const c = pairs.map(([from, to]) => `-ffile-prefix-map=${from}=${to}`).join(" ");
  const out = {};
  const add = (name, flags) => (out[name] = [env[name], flags].filter(Boolean).join(" "));
  for (const t of RELEASE_TARGETS) {
    add(`CARGO_TARGET_${t.toUpperCase().replaceAll("-", "_")}_RUSTFLAGS`, rust);
    if (!t.endsWith("-msvc")) add(`CFLAGS_${t.replaceAll("-", "_")}`, c);
  }
  return out;
}

/** The words of `needles` found in `file` (bytes, any encoding of a path written as UTF-8 or as
 * UTF-16 by Windows tools). */
export function leaksIn(file, needles) {
  const data = readFileSync(file);
  return needles.filter(
    (n) => n && (data.includes(Buffer.from(n, "utf8")) || data.includes(Buffer.from(n, "utf16le"))),
  );
}

/** What must not appear in a release binary: the home folder and the user name (when it is long
 * enough not to match by chance). */
export function privateNeedles(home = homedir(), user = userInfo().username) {
  return [home, user && user.length >= 5 ? user : null].filter(Boolean);
}

/** How Windows is built on `nodePlatform`: natively on Windows, else cross-compiled with
 * cargo-xwin (the MSVC CRT and Windows SDK it downloads) and NSIS's makensis. */
export function windowsBuild(nodePlatform = process.platform) {
  return nodePlatform === "win32"
    ? { args: ["build"], bundle: "release/bundle/nsis", cross: false }
    : {
        args: ["build", "--runner", "cargo-xwin", "--target", WINDOWS_CROSS],
        bundle: `${WINDOWS_CROSS}/release/bundle/nsis`,
        cross: true,
      };
}

/** Homebrew's LLVM is keg-only: its clang, llvm-rc and llvm-ar are not on PATH. */
const LLVM_BIN = ["/opt/homebrew/opt/llvm/bin", "/usr/local/opt/llvm/bin"].find((d) => existsSync(d));
const crossEnv = () =>
  LLVM_BIN ? { PATH: `${LLVM_BIN}${process.platform === "win32" ? ";" : ":"}${process.env.PATH}` } : {};

/** What a cross-compiled Windows build lacks on this machine, each with how to get it. */
function missingCrossTools() {
  const has = (cmd, args) =>
    spawnSync(cmd, args, { encoding: "utf8", env: { ...process.env, ...crossEnv() } }).status === 0;
  const out = [];
  if (!has("cargo", ["xwin", "--version"])) out.push("cargo-xwin: cargo install --locked cargo-xwin");
  if (!has("makensis", ["-VERSION"])) out.push("makensis: brew install nsis (apt install nsis)");
  // cargo-xwin makes its own clang-cl and lld-link (clang, rustup's rust-lld); LLVM brings llvm-rc.
  if (!has("llvm-rc", ["/?"]) && !has("llvm-ar", ["--version"]))
    out.push("LLVM (llvm-rc, llvm-ar): brew install llvm (apt install llvm clang)");
  const targets = output("rustup", ["target", "list", "--installed"]) ?? "";
  if (!targets.split("\n").includes(WINDOWS_CROSS)) out.push(`the Rust target: rustup target add ${WINDOWS_CROSS}`);
  return out;
}

export function parseArgs(argv) {
  const opts = {
    tag: null,
    platform: null,
    dryRun: false,
    skipBuild: false,
    install: true,
    screenscraper: true,
    prettyDmg: false,
    publish: false,
    allowMissing: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--platform") opts.platform = argv[++i];
    else if (a === "--dry-run") opts.dryRun = true;
    else if (a === "--skip-build") opts.skipBuild = true;
    else if (a === "--no-install") opts.install = false;
    else if (a === "--no-screenscraper") opts.screenscraper = false;
    else if (a === "--pretty-dmg") opts.prettyDmg = true;
    else if (a === "--publish") opts.publish = true;
    else if (a === "--allow-missing") opts.allowMissing = true;
    else if (a.startsWith("-")) throw new Error(`unknown option ${a}`);
    else if (opts.tag) throw new Error(`one tag only (got ${opts.tag} and ${a})`);
    else opts.tag = a;
  }
  if (!opts.tag) throw new Error("usage: release-local.mjs <tag> [--platform P] [options]");
  if (opts.platform && !PLATFORMS.includes(opts.platform)) {
    throw new Error(`--platform must be one of ${PLATFORMS.join(", ")}`);
  }
  return opts;
}

/** This machine's desktop platform. */
export function hostPlatform(nodePlatform = process.platform) {
  const p = { win32: "windows", darwin: "macos", linux: "linux" }[nodePlatform];
  if (!p) throw new Error(`no GameUnite build for ${nodePlatform}`);
  return p;
}

/** `owner/name` from a GitHub URL (https or ssh), or null. */
export function repoSlug(url) {
  const m = /github\.com[/:]([^/]+)\/([^/]+?)(\.git)?\/?$/.exec(url.trim());
  return m ? `${m[1]}/${m[2]}` : null;
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The file each platform's copies update from, among a release's assets. */
const UPDATE_FILE = {
  windows: (v) => new RegExp(`_${v}_x64-setup\\.exe$`),
  macos: () => /\.app\.tar\.gz$/,
  linux: (v) => new RegExp(`_${v}_amd64\\.AppImage$`),
  android: (v) => new RegExp(`^GameUnite-${v}-arm64\\.apk$`),
};

/** What goes with it: the updater signature, or the APK's checksum. */
const proofOf = (platform, name) => `${name}.${platform === "android" ? "sha256" : "sig"}`;

/** Which file of a release each platform updates from, and the platforms that lack one (or its
 * signature). */
export function updateFiles(names, version) {
  const files = {};
  const missing = [];
  for (const p of PLATFORMS) {
    const name = names.find((n) => UPDATE_FILE[p](escape(version)).test(n));
    if (name && names.includes(proofOf(p, name))) files[p] = name;
    else missing.push(p);
  }
  return { files, missing };
}

/** The one `latest.json` tauri-plugin-updater reads, for every desktop platform.
 * `signed`: `{ windows: { name, signature }, … }`. */
export function latestJson({ version, repo, tag, signed, date = new Date() }) {
  const platforms = {};
  for (const [p, { name, signature }] of Object.entries(signed)) {
    const url = `https://github.com/${repo}/releases/download/${tag}/${name}`;
    for (const key of UPDATER_KEYS[p]) platforms[key] = { signature: signature.trim(), url };
  }
  return { version, notes: `GameUnite ${version}`, pub_date: date.toISOString(), platforms };
}

const SPKI_ED25519 = Buffer.from("302a300506032b6570032100", "hex");
const TRUSTED = "trusted comment: ";

/**
 * Checks a Tauri updater signature (`.sig`: base64 of a minisign signature) of `file` against
 * `pubkey` (`plugins.updater.pubkey` of tauri.conf.json: base64 of a minisign public key).
 * Returns null when it holds, else why not. A release signed with another key than the one
 * built into the installed copies would offer them an update they refuse forever.
 */
export async function checkSignature(file, sig, pubkey) {
  let pk, raw, trusted, globalSig;
  try {
    pk = Buffer.from(Buffer.from(pubkey, "base64").toString("utf8").trim().split("\n")[1], "base64");
    const lines = Buffer.from(sig.trim(), "base64").toString("utf8").trim().split("\n");
    raw = Buffer.from(lines[1], "base64");
    trusted = lines[2];
    globalSig = Buffer.from(lines[3], "base64");
  } catch {
    return "unreadable signature or public key";
  }
  if (pk.length !== 42 || raw.length !== 74 || !trusted?.startsWith(TRUSTED)) {
    return "unreadable signature or public key";
  }
  if (!raw.subarray(2, 10).equals(pk.subarray(2, 10))) {
    return `signed with key ${hex(raw.subarray(2, 10))}, but tauri.conf.json's public key is ${hex(pk.subarray(2, 10))}: wrong TAURI_SIGNING_PRIVATE_KEY`;
  }
  const key = createPublicKey({
    key: Buffer.concat([SPKI_ED25519, pk.subarray(10)]),
    format: "der",
    type: "spki",
  });
  const alg = raw.subarray(0, 2).toString("latin1");
  let message;
  if (alg === "ED") message = await blake2b512(file);
  else if (alg === "Ed") message = readFileSync(file);
  else return `unknown signature algorithm ${alg}`;
  const signature = raw.subarray(10);
  if (!verify(null, message, key, signature)) return "the signature does not match the file";
  const comment = Buffer.from(trusted.slice(TRUSTED.length), "utf8");
  if (!verify(null, Buffer.concat([signature, comment]), key, globalSig)) {
    return "the trusted comment's signature does not match";
  }
  return null;
}

// Key ids are stored little-endian; minisign prints them reversed (`minisign public key: F85A…`).
const hex = (b) => Buffer.from(b).reverse().toString("hex").toUpperCase();

function blake2b512(file) {
  return new Promise((resolve, reject) => {
    const h = createHash("blake2b512");
    createReadStream(file)
      .on("data", (d) => h.update(d))
      .on("end", () => resolve(h.digest()))
      .on("error", reject);
  });
}

function sha256(file) {
  return new Promise((resolve, reject) => {
    const h = createHash("sha256");
    createReadStream(file)
      .on("data", (d) => h.update(d))
      .on("end", () => resolve(h.digest("hex")))
      .on("error", reject);
  });
}

// ---------------------------------------------------------------------------------------------

class Stop extends Error {}
const stop = (msg) => {
  throw new Stop(msg);
};
const step = (msg) => console.log(`\n== ${msg}`);
const warn = (msg) => console.warn(`warning: ${msg}`);

/** Runs a command in the repository, its output on this terminal; stops on failure. */
function run(cmd, args, { env, shell = false } = {}) {
  console.log(`$ ${cmd} ${args.join(" ")}`);
  const r = spawnSync(cmd, args, {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, ...env },
    shell,
  });
  if (r.error) stop(`${cmd}: ${r.error.message}`);
  if (r.status !== 0) stop(`${cmd} ${args[0] ?? ""} failed (exit ${r.status})`);
}

/** Runs a command and returns its output, or null when it fails. */
function output(cmd, args) {
  const r = spawnSync(cmd, args, { cwd: root, encoding: "utf8" });
  return r.status === 0 ? r.stdout.trim() : null;
}

const npm = (args) => run("npm", args, { shell: process.platform === "win32" });
const tauri = (args, env) =>
  run(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), ...args], { env });

function gh(args) {
  const r = spawnSync("gh", args, { cwd: root, encoding: "utf8" });
  if (r.error) stop(`gh: ${r.error.message} (install the GitHub CLI and run \`gh auth login\`)`);
  if (r.status !== 0) stop(`gh ${args.slice(0, 2).join(" ")} failed: ${r.stderr.trim()}`);
  return r.stdout.trim();
}

/** The release of `tag` (drafts included), or null. */
function releaseInfo(repo, tag) {
  const r = spawnSync("gh", ["release", "view", tag, "-R", repo, "--json", "isDraft,isPrerelease,body,assets"], {
    cwd: root,
    encoding: "utf8",
  });
  if (r.error) stop(`gh: ${r.error.message} (install the GitHub CLI and run \`gh auth login\`)`);
  return r.status === 0 ? JSON.parse(r.stdout) : null;
}

function readConfig() {
  const conf = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
  const cargo = readFileSync(join(root, "Cargo.toml"), "utf8");
  const repoUrl = /^repository\s*=\s*"([^"]+)"/m.exec(cargo)?.[1];
  const repo = repoUrl && repoSlug(repoUrl);
  if (!repo) stop("no GitHub `repository` in Cargo.toml");
  return { version: conf.version, pubkey: conf.plugins?.updater?.pubkey, repo };
}

/** Everything that would make the release wrong, checked before a long build. */
function preflight(opts, { version, pubkey, repo }) {
  step(`Checks: ${opts.tag}, ${opts.platform}, ${repo}${opts.dryRun ? " (dry run)" : ""}`);
  const problems = [];
  const soft = (msg) => (opts.dryRun ? warn(msg) : problems.push(msg));

  if (opts.tag !== `v${version}`) {
    problems.push(`the tag must be v${version} (src-tauri/tauri.conf.json), not ${opts.tag}`);
  }
  if (output("git", ["status", "--porcelain", "--untracked-files=no"])) {
    soft("local changes: the build would not be the tagged commit (commit or stash them)");
  }
  const head = output("git", ["rev-parse", "HEAD"]);
  const tagged = output("git", ["rev-parse", "--verify", "--quiet", `${opts.tag}^{commit}`]);
  if (!tagged) soft(`no tag ${opts.tag} here: git tag ${opts.tag} && git push origin ${opts.tag}`);
  else if (tagged !== head) soft(`HEAD is not ${opts.tag}: git checkout ${opts.tag}`);
  if (!opts.dryRun && tagged) {
    const remote = output("git", ["ls-remote", "origin", `refs/tags/${opts.tag}`, `refs/tags/${opts.tag}^{}`]);
    const lines = (remote ?? "").split("\n").filter(Boolean);
    const peeled = (lines.find((l) => l.endsWith("^{}")) ?? lines[0])?.split(/\s+/)[0];
    if (!peeled) problems.push(`${opts.tag} is not on GitHub: git push origin ${opts.tag}`);
    else if (peeled !== tagged) problems.push(`${opts.tag} on GitHub is not the local ${opts.tag}`);
  }
  const origin = repoSlug(output("git", ["remote", "get-url", "origin"]) ?? "");
  if (origin !== repo) {
    soft(`origin is ${origin}, but installed copies look for updates on ${repo} (Cargo.toml)`);
  }

  if (opts.platform === "android") {
    const e = process.env;
    if (!e.ANDROID_KEYSTORE_FILE && !e.ANDROID_KEYSTORE_BASE64) {
      problems.push("ANDROID_KEYSTORE_FILE (or ANDROID_KEYSTORE_BASE64) is not set");
    } else if (e.ANDROID_KEYSTORE_FILE && !existsSync(e.ANDROID_KEYSTORE_FILE)) {
      problems.push(`ANDROID_KEYSTORE_FILE: no file ${e.ANDROID_KEYSTORE_FILE}`);
    }
    for (const k of ["ANDROID_KEYSTORE_PASSWORD", "ANDROID_KEY_ALIAS", "ANDROID_KEY_PASSWORD"]) {
      if (!e[k]) problems.push(`${k} is not set`);
    }
  } else if (!opts.skipBuild) {
    if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
      problems.push("TAURI_SIGNING_PRIVATE_KEY is not set (the updater key, path or content)");
    }
    if (!pubkey) problems.push("no plugins.updater.pubkey in tauri.conf.json");
  }
  if (opts.screenscraper && !opts.skipBuild) {
    for (const k of ["GU_SS_DEVID", "GU_SS_DEVPASSWORD"]) {
      if (!process.env[k]) {
        problems.push(`${k} is not set (or --no-screenscraper: users then need their own)`);
      }
    }
  }
  if (!opts.dryRun && output("gh", ["auth", "status"]) === null) {
    problems.push("the GitHub CLI is not signed in: gh auth login");
  }
  if (opts.platform === "macos" && process.platform !== "darwin") {
    problems.push("the macOS build runs on a Mac");
  }
  if (opts.platform === "windows" && windowsBuild().cross && !opts.skipBuild) {
    for (const m of missingCrossTools()) problems.push(`Windows from ${process.platform} needs ${m}`);
  }
  if (opts.platform === "linux" && process.platform !== "linux") {
    problems.push("the AppImage is built on Linux");
  }
  if (problems.length) stop(`cannot release:\n  - ${problems.join("\n  - ")}`);
}

const targetDir = () => process.env.CARGO_TARGET_DIR || join(root, "target");

/** The newest file of `dir` whose name matches, or null. */
function newest(dir, re) {
  if (!existsSync(dir)) return null;
  const files = readdirSync(dir)
    .filter((f) => re.test(f))
    .map((f) => join(dir, f))
    .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
  return files[0] ?? null;
}

/** Builds the bundle and returns the files to upload and, for a desktop build, the updater file. */
function build(opts, version) {
  const p = opts.platform;
  const started = Date.now();
  if (!opts.skipBuild) {
    if (opts.install) {
      step("npm ci");
      npm(["ci"]);
      npm(["ci", "--prefix", "ui"]);
    }
    // The build rewrites it: an outdated file would ship licenses the tagged commit does not hold.
    const licenses = [join(root, "scripts/third-party-licenses.mjs"), "--check"];
    if (output(process.execPath, licenses) === null) {
      const msg = "src-tauri/resources/THIRD-PARTY-LICENSES.txt is out of date: npm run licenses, commit, then tag";
      if (opts.dryRun) warn(msg);
      else stop(msg);
    }
    step(`Build (${p})`);
    const remap = pathRemapEnv({ home: homedir(), checkout: root });
    if (p === "windows") {
      const w = windowsBuild();
      if (w.cross) warn("Windows cross-compiled: install it on a Windows PC before publishing");
      tauri(w.args, { ...remap, ...(w.cross ? crossEnv() : {}) });
    } else if (p === "linux") {
      npm(["--prefix", "ui", "run", "build"]);
      tauri(["build", "--bundles", "appimage"], remap);
    } else if (p === "macos") {
      run("rustup", ["target", "add", "x86_64-apple-darwin", "aarch64-apple-darwin"]);
      const conf = join(mkdtempSync(join(tmpdir(), "gu-release-")), "macos.json");
      writeFileSync(conf, JSON.stringify({ bundle: { createUpdaterArtifacts: true } }));
      // With CI set the DMG is made like on GitHub's runners: no Finder window, no AppleScript.
      const env = opts.prettyDmg ? { TAURI_BUNDLER_DMG_IGNORE_CI: "true" } : { CI: "true" };
      tauri(["build", "--target", "universal-apple-darwin", "--config", conf], { ...remap, ...env });
    } else buildAndroid(remap);
  }
  checkNoPrivatePaths(p, opts);

  const v = escape(version);
  const t = targetDir();
  const fresh = (f) => {
    if (!f) return null;
    if (!opts.skipBuild && statSync(f).mtimeMs < started - 1000) {
      stop(`${f} was not rewritten by this build`);
    }
    return f;
  };
  const need = (f, what) => fresh(f) ?? stop(`no ${what} for ${version}${opts.skipBuild ? " (build it first)" : ""}`);
  if (p === "windows") {
    const setup = need(newest(join(t, windowsBuild().bundle), new RegExp(`_${v}_.*-setup\\.exe$`)), "installer");
    return { files: [setup, `${setup}.sig`], updater: setup };
  }
  if (p === "linux") {
    const img = need(newest(join(t, "release/bundle/appimage"), new RegExp(`_${v}_.*\\.AppImage$`)), "AppImage");
    return { files: [img, `${img}.sig`], updater: img };
  }
  if (p === "macos") {
    const bundle = join(t, "universal-apple-darwin/release/bundle");
    const dmg = need(newest(join(bundle, "dmg"), new RegExp(`_${v}_universal\\.dmg$`)), "DMG");
    const tgz = need(newest(join(bundle, "macos"), /\.app\.tar\.gz$/), "updater archive");
    return { files: [dmg, tgz, `${tgz}.sig`], updater: tgz };
  }
  const apk = need(apks().sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0] ?? null, "APK");
  return { files: [apk], updater: null };
}

/** The program a platform's bundles wrap, before it is compressed into an installer. */
export function builtBinaries(p, t, nodePlatform = process.platform) {
  if (p === "macos") return [join(t, "universal-apple-darwin/release/gameunite")];
  if (p === "linux") return [join(t, "release/gameunite")];
  if (p === "android") return [join(t, "aarch64-linux-android/release/libgameunite_lib.so")];
  return [nodePlatform === "win32" ? join(t, "release/gameunite.exe") : join(t, WINDOWS_CROSS, "release/gameunite.exe")];
}

/** Stops when a built program still holds this machine's home folder or user name. */
function checkNoPrivatePaths(p, opts) {
  const needles = privateNeedles();
  for (const bin of builtBinaries(p, targetDir())) {
    if (!existsSync(bin)) {
      warn(`${bin} not found: its paths were not checked`);
      continue;
    }
    const found = leaksIn(bin, needles);
    if (found.length === 0) continue;
    const msg = `${bin} holds ${found.join(", ")}: rebuild without --skip-build (pathRemapEnv)`;
    if (opts.dryRun) warn(msg);
    else stop(msg);
  }
}

const androidDir = () => join(root, "src-tauri/gen/android");

/** The APKs under the Gradle outputs (their folder depends on the target and flavour). */
function apks(dir = join(androidDir(), "app/build/outputs/apk")) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((d) =>
    d.isDirectory() ? apks(join(dir, d.name)) : d.name.endsWith(".apk") ? [join(dir, d.name)] : [],
  );
}

/** The signed arm64 APK, with keystore.properties written for this build only (as on CI). */
function buildAndroid(env) {
  const e = process.env;
  const tmp = mkdtempSync(join(tmpdir(), "gu-release-"));
  let store = e.ANDROID_KEYSTORE_FILE;
  if (!store) {
    store = join(tmp, "gameunite-release.jks");
    writeFileSync(store, Buffer.from(e.ANDROID_KEYSTORE_BASE64, "base64"));
  }
  const props = join(androidDir(), "keystore.properties");
  // A test key may be linked there (on-device test builds): put it back afterwards.
  const saved = existsSync(props) ? join(tmp, "keystore.properties.saved") : null;
  if (saved) copyFileSync(props, saved);
  rmSync(props, { force: true });
  writeFileSync(
    props,
    [
      `keyAlias=${e.ANDROID_KEY_ALIAS}`,
      `storePassword=${e.ANDROID_KEYSTORE_PASSWORD}`,
      `keyPassword=${e.ANDROID_KEY_PASSWORD}`,
      `storeFile=${store.replaceAll("\\", "/")}`,
      "",
    ].join("\n"),
  );
  try {
    tauri(["android", "build", "--apk", "--target", "aarch64", "--ci"], env);
  } finally {
    rmSync(props, { force: true });
    if (saved) copyFileSync(saved, props);
    rmSync(tmp, { recursive: true, force: true });
  }
}

/** Copies the files under target/release-local/<tag>/<platform>/ with their release names. */
async function collect(opts, built, { version, pubkey }) {
  step("Collect");
  const out = join(targetDir(), "release-local", opts.tag, opts.platform);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const files = [];
  for (const f of built.files) {
    if (!existsSync(f)) stop(`missing ${f}`);
    const name = opts.platform === "android" ? `GameUnite-${version}-arm64.apk` : basename(f);
    copyFileSync(f, join(out, name));
    files.push(join(out, name));
  }
  let sha = null;
  if (built.updater) {
    const sig = readFileSync(`${built.updater}.sig`, "utf8");
    const why = await checkSignature(built.updater, sig, pubkey);
    if (why && !opts.dryRun) stop(`updater signature: ${why}`);
    if (why) warn(`updater signature: ${why} (a real release stops here)`);
    else console.log("updater signature: matches tauri.conf.json's public key");
  } else {
    const apk = files[0];
    sha = await sha256(apk);
    writeFileSync(`${apk}.sha256`, `${sha}  ${basename(apk)}\n`);
    files.push(`${apk}.sha256`);
  }
  for (const f of files) console.log(`  ${basename(f)}  ${(statSync(f).size / 1e6).toFixed(1)} MB`);
  return { out, files, sha };
}

/** Uploads to the draft release, created if needed. `latest.json` comes with `--publish`. */
export function publishPlatform(opts, collected, { version, repo }) {
  step(`Upload to ${repo} ${opts.tag}`);
  let rel = releaseInfo(repo, opts.tag);
  if (!rel) {
    const args = ["release", "create", opts.tag, "-R", repo, "--verify-tag", "--draft"];
    const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
    args.push("--title", `GameUnite ${version}`, "--notes", releaseNotes({ version, changelog }));
    if (version.includes("-")) args.push("--prerelease");
    gh(args);
    rel = releaseInfo(repo, opts.tag) ?? stop("the release was not created");
    console.log(`draft release ${opts.tag} created`);
  } else if (!rel.isDraft) {
    warn(`${opts.tag} is already public: installed copies see this upload at once`);
  }
  gh(["release", "upload", opts.tag, "-R", repo, "--clobber", ...collected.files]);

  if (collected.sha) {
    // Android: the APK's SHA-256 in the notes, as release.yml writes it.
    const name = basename(collected.files[0]);
    const line = `Android arm64 APK: \`${name}\` (SHA-256: \`${collected.sha}\`)`;
    const body = (rel.body ?? "")
      .split("\n")
      .filter((l) => !l.startsWith("Android arm64 APK: "))
      .join("\n")
      .trimEnd();
    gh(["release", "edit", opts.tag, "-R", repo, "--notes", `${body}\n\n${line}`]);
  }
}

/** Why a downloaded release file must not be offered, or null. */
export async function checkFile(platform, file, pubkey) {
  const proof = readFileSync(proofOf(platform, file), "utf8");
  if (platform !== "android") return checkSignature(file, proof, pubkey);
  return proof.split(/\s+/)[0] === (await sha256(file)) ? null : "the SHA-256 does not match the file";
}

/** Checks every platform's file, writes latest.json and makes the draft public. */
export async function publishRelease(opts, { version, pubkey, repo }) {
  step(`Publish ${repo} ${opts.tag}`);
  if (opts.tag !== `v${version}`) stop(`this checkout is ${version}, not ${opts.tag}: git checkout ${opts.tag}`);
  const rel = releaseInfo(repo, opts.tag) ?? stop(`no release ${opts.tag} on ${repo}`);
  const { files, missing } = updateFiles(rel.assets.map((a) => a.name), version);
  if (missing.length && !opts.allowMissing) {
    stop(`not published: ${missing.join(", ")} missing (add them, or --allow-missing to publish anyway)`);
  }
  if (missing.length) {
    warn(`publishing without ${missing.join(", ")}: those copies get no update from this release`);
  }

  const tmp = mkdtempSync(join(tmpdir(), "gu-release-"));
  try {
    const signed = {};
    const wrong = [];
    for (const [p, name] of Object.entries(files)) {
      const patterns = [name, proofOf(p, name)].flatMap((n) => ["-p", n]);
      gh(["release", "download", opts.tag, "-R", repo, "-D", tmp, ...patterns]);
      const why = await checkFile(p, join(tmp, name), pubkey);
      console.log(`  ${p.padEnd(8)} ${why ?? "checked"}  ${name}`);
      if (why) wrong.push(`${name}: ${why}`);
      else if (p !== "android") signed[p] = { name, signature: readFileSync(join(tmp, `${name}.sig`), "utf8") };
    }
    if (wrong.length) stop(`not published:\n  - ${wrong.join("\n  - ")}`);
    const latest = join(tmp, "latest.json");
    writeFileSync(latest, JSON.stringify(latestJson({ version, repo, tag: opts.tag, signed }), null, 2) + "\n");
    gh(["release", "upload", opts.tag, "-R", repo, "--clobber", latest]);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  if (rel.isDraft) gh(["release", "edit", opts.tag, "-R", repo, "--draft=false"]);
  console.log(`${opts.tag} is public${rel.isPrerelease ? " (pre-release: offered to pre-release copies only)" : ""}.`);
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const config = readConfig();
  if (opts.publish) {
    if (output("gh", ["auth", "status"]) === null) stop("the GitHub CLI is not signed in: gh auth login");
    await publishRelease(opts, config);
    return;
  }
  opts.platform ??= hostPlatform();
  preflight(opts, config);
  const built = build(opts, config.version);
  const collected = await collect(opts, built, config);
  if (opts.dryRun) {
    console.log(`\nDry run: nothing published. Files in ${collected.out}`);
    return;
  }
  publishPlatform(opts, collected, config);
  console.log(
    `\n${opts.platform} is on the draft release ${opts.tag}. When every platform is there:` +
      `\n  node scripts/release-local.mjs ${opts.tag} --publish`,
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((e) => {
    console.error(`\n${e instanceof Stop ? "" : "unexpected: "}${e.message}`);
    process.exit(1);
  });
}
