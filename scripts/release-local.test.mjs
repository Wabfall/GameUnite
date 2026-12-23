// node --test 'scripts/*.test.mjs'   (npm run test:scripts)
// The fixtures were signed with a throwaway key (`tauri signer generate`), not the project's.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
  builtBinaries,
  checkFile,
  checkSignature,
  hostPlatform,
  latestJson,
  leaksIn,
  parseArgs,
  pathRemapEnv,
  privateNeedles,
  repoSlug,
  updateFiles,
  windowsBuild,
} from "./release-local.mjs";

const fixtures = join(dirname(fileURLToPath(import.meta.url)), "fixtures/release-local");
const payload = join(fixtures, "payload.txt");
const sig = readFileSync(join(fixtures, "payload.txt.sig"), "utf8");
const keyA = readFileSync(join(fixtures, "key-a.pub"), "utf8").trim();
const keyB = readFileSync(join(fixtures, "key-b.pub"), "utf8").trim();

test("a signature of the right key holds", async () => {
  assert.equal(await checkSignature(payload, sig, keyA), null);
});

test("a signature of another key is refused, naming both keys", async () => {
  const why = await checkSignature(payload, sig, keyB);
  assert.match(why, /wrong TAURI_SIGNING_PRIVATE_KEY/);
  // Both ids as the .pub files' comments print them.
  const id = (pub) => /public key: ([0-9A-F]{16})/.exec(Buffer.from(pub, "base64").toString())[1];
  assert.ok(why.includes(id(keyA)) && why.includes(id(keyB)), why);
});

test("a changed file is refused", async () => {
  const dir = mkdtempSync(join(tmpdir(), "gu-sig-"));
  const changed = join(dir, "payload.txt");
  writeFileSync(changed, readFileSync(payload, "utf8") + "!");
  assert.equal(await checkSignature(changed, sig, keyA), "the signature does not match the file");
});

test("a changed trusted comment is refused", async () => {
  const lines = Buffer.from(sig, "base64").toString("utf8").split("\n");
  lines[2] = lines[2].replace("payload.txt", "other.txt");
  const forged = Buffer.from(lines.join("\n")).toString("base64");
  assert.equal(await checkSignature(payload, forged, keyA), "the trusted comment's signature does not match");
});

test("garbage is reported, not thrown", async () => {
  assert.equal(await checkSignature(payload, "bm9wZQ==", keyA), "unreadable signature or public key");
  assert.equal(await checkSignature(payload, sig, "bm9wZQ=="), "unreadable signature or public key");
});

const complete = [
  "GameUnite-0.5.0-arm64.apk",
  "GameUnite-0.5.0-arm64.apk.sha256",
  "GameUnite.app.tar.gz",
  "GameUnite.app.tar.gz.sig",
  "GameUnite_0.5.0_amd64.AppImage",
  "GameUnite_0.5.0_amd64.AppImage.sig",
  "GameUnite_0.5.0_universal.dmg",
  "GameUnite_0.5.0_x64-setup.exe",
  "GameUnite_0.5.0_x64-setup.exe.sig",
];

test("a complete release has a file to update from on every platform", () => {
  assert.deepEqual(updateFiles(complete, "0.5.0"), {
    files: {
      windows: "GameUnite_0.5.0_x64-setup.exe",
      macos: "GameUnite.app.tar.gz",
      linux: "GameUnite_0.5.0_amd64.AppImage",
      android: "GameUnite-0.5.0-arm64.apk",
    },
    missing: [],
  });
});

test("a platform without its file, its signature or its version is missing", () => {
  const without = (...gone) => updateFiles(complete.filter((n) => !gone.includes(n)), "0.5.0").missing;
  // 0.5.0-rc.5: GitHub had no Mac for the macOS job.
  assert.deepEqual(without("GameUnite.app.tar.gz", "GameUnite.app.tar.gz.sig", "GameUnite_0.5.0_universal.dmg"), ["macos"]);
  assert.deepEqual(without("GameUnite_0.5.0_x64-setup.exe.sig"), ["windows"]);
  assert.deepEqual(without("GameUnite-0.5.0-arm64.apk.sha256"), ["android"]);
  // Left from another version: only the macOS archive has no version in its name.
  assert.deepEqual(updateFiles(complete, "0.5.1").missing, ["windows", "linux", "android"]);
  assert.deepEqual(updateFiles([], "0.5.0").missing, ["windows", "macos", "linux", "android"]);
});

test("latest.json has every desktop platform's key, URL and signature", () => {
  const url = (a) => `https://github.com/Wabfall/GameUnite/releases/download/v0.5.0/${a}`;
  const latest = latestJson({
    version: "0.5.0",
    repo: "Wabfall/GameUnite",
    tag: "v0.5.0",
    signed: {
      windows: { name: "GameUnite_0.5.0_x64-setup.exe", signature: "W\n" },
      macos: { name: "GameUnite.app.tar.gz", signature: "M" },
      linux: { name: "a.AppImage", signature: "L" },
    },
    date: new Date("2027-01-12T10:00:00Z"),
  });
  assert.deepEqual(latest, {
    version: "0.5.0",
    notes: "GameUnite 0.5.0",
    pub_date: "2027-01-12T10:00:00.000Z",
    platforms: {
      "windows-x86_64": { signature: "W", url: url("GameUnite_0.5.0_x64-setup.exe") },
      "darwin-aarch64": { signature: "M", url: url("GameUnite.app.tar.gz") },
      "darwin-x86_64": { signature: "M", url: url("GameUnite.app.tar.gz") },
      "linux-x86_64": { signature: "L", url: url("a.AppImage") },
    },
  });
});

test("a release file is checked against its signature or its checksum", async () => {
  assert.equal(await checkFile("windows", payload, keyA), null);
  assert.match(await checkFile("windows", payload, keyB), /wrong TAURI_SIGNING_PRIVATE_KEY/);
  const apk = join(mkdtempSync(join(tmpdir(), "gu-apk-")), "a.apk");
  writeFileSync(apk, "apk");
  writeFileSync(`${apk}.sha256`, `${"0".repeat(64)}  a.apk\n`);
  assert.equal(await checkFile("android", apk, keyA), "the SHA-256 does not match the file");
  const sum = createHash("sha256").update("apk").digest("hex");
  writeFileSync(`${apk}.sha256`, `${sum}  a.apk\n`);
  assert.equal(await checkFile("android", apk, keyA), null);
});

test("arguments", () => {
  assert.deepEqual(parseArgs(["v0.5.0", "--platform", "android", "--dry-run", "--no-install"]), {
    tag: "v0.5.0",
    platform: "android",
    dryRun: true,
    skipBuild: false,
    install: false,
    screenscraper: true,
    prettyDmg: false,
    publish: false,
    allowMissing: false,
  });
  assert.equal(parseArgs(["v1", "--publish"]).publish, true);
  assert.equal(parseArgs(["v1", "--publish", "--allow-missing"]).allowMissing, true);
  assert.throws(() => parseArgs([]), /usage/);
  assert.throws(() => parseArgs(["v1", "--platform", "ios"]), /--platform/);
  assert.throws(() => parseArgs(["v1", "--force"]), /unknown option/);
  assert.throws(() => parseArgs(["v1", "v2"]), /one tag/);
});

test("platform and repository", () => {
  assert.equal(hostPlatform("win32"), "windows");
  assert.equal(hostPlatform("darwin"), "macos");
  assert.equal(hostPlatform("linux"), "linux");
  assert.throws(() => hostPlatform("freebsd"));
  assert.equal(repoSlug("https://github.com/Wabfall/GameUnite"), "Wabfall/GameUnite");
  assert.equal(repoSlug("https://github.com/Wabfall/GameUnite.git"), "Wabfall/GameUnite");
  assert.equal(repoSlug("git@github.com:Wabfall/GameUnite.git"), "Wabfall/GameUnite");
  assert.equal(repoSlug("https://gitlab.com/a/b"), null);
});

test("Windows builds natively on Windows, cross-compiled elsewhere", () => {
  assert.deepEqual(windowsBuild("win32"), { args: ["build"], bundle: "release/bundle/nsis", cross: false });
  for (const os of ["darwin", "linux"]) {
    const w = windowsBuild(os);
    assert.equal(w.cross, true);
    assert.deepEqual(w.args, ["build", "--runner", "cargo-xwin", "--target", "x86_64-pc-windows-msvc"]);
    assert.equal(w.bundle, "x86_64-pc-windows-msvc/release/bundle/nsis");
  }
});

test("the home folder and the checkout are remapped for every release target, C flags off MSVC", () => {
  const env = pathRemapEnv({ home: "/Users/someone", checkout: "/Users/someone/src/GameUnite", env: {} });
  const mac = env.CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS;
  // rustc takes the last matching prefix: the checkout must come after the home that holds it.
  assert.equal(mac, "--remap-path-prefix=/Users/someone=~ --remap-path-prefix=/Users/someone/src/GameUnite=.");
  for (const t of ["X86_64_APPLE_DARWIN", "X86_64_UNKNOWN_LINUX_GNU", "AARCH64_LINUX_ANDROID", "X86_64_PC_WINDOWS_MSVC"]) {
    assert.equal(env[`CARGO_TARGET_${t}_RUSTFLAGS`], mac);
  }
  assert.match(env.CFLAGS_aarch64_linux_android, /^-ffile-prefix-map=\/Users\/someone=~ /);
  assert.equal(env.CFLAGS_x86_64_pc_windows_msvc, undefined);
  assert.equal(env.RUSTFLAGS, undefined, "RUSTFLAGS would replace cargo-xwin's linker flags");
});

test("flags already set for a target are kept", () => {
  const env = pathRemapEnv({
    home: "/h",
    checkout: "/h/c",
    env: { CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS: "-C target-feature=+crt-static", CFLAGS_x86_64_apple_darwin: "-O2" },
  });
  assert.equal(
    env.CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS,
    "-C target-feature=+crt-static --remap-path-prefix=/h=~ --remap-path-prefix=/h/c=.",
  );
  assert.equal(env.CFLAGS_x86_64_apple_darwin, "-O2 -ffile-prefix-map=/h=~ -ffile-prefix-map=/h/c=.");
});

test("a home folder or user name left in a binary is found, in UTF-8 and UTF-16", () => {
  const dir = mkdtempSync(join(tmpdir(), "gu-leak-"));
  const clean = join(dir, "clean.bin");
  const utf8 = join(dir, "utf8.bin");
  const utf16 = join(dir, "utf16.bin");
  writeFileSync(clean, Buffer.from("panicked at ~/.cargo/registry/src/x.rs:1"));
  writeFileSync(utf8, Buffer.concat([Buffer.from([0, 1]), Buffer.from("/Users/someone/.cargo/registry/x.rs")]));
  writeFileSync(utf16, Buffer.from("C:\\Users\\someone\\x.rs", "utf16le"));
  const needles = privateNeedles("/Users/someone", "someone");
  assert.deepEqual(leaksIn(clean, needles), []);
  assert.deepEqual(leaksIn(utf8, needles), ["/Users/someone", "someone"]);
  assert.deepEqual(leaksIn(utf16, needles), ["someone"]);
});

test("a short user name is not searched (it would match by chance)", () => {
  assert.deepEqual(privateNeedles("/root", "root"), ["/root"]);
});

test("the binary checked is the one each platform bundles", () => {
  assert.equal(builtBinaries("macos", "/t")[0], "/t/universal-apple-darwin/release/gameunite");
  assert.equal(builtBinaries("android", "/t")[0], "/t/aarch64-linux-android/release/libgameunite_lib.so");
  assert.equal(builtBinaries("windows", "/t", "darwin")[0], "/t/x86_64-pc-windows-msvc/release/gameunite.exe");
  assert.equal(builtBinaries("windows", "/t", "win32")[0], "/t/release/gameunite.exe");
});
