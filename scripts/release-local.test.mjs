// node --test 'scripts/*.test.mjs'   (npm run test:scripts)
// The fixtures were signed with a throwaway key (`tauri signer generate`), not the project's.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import {
  checkSignature,
  hostPlatform,
  otherPlatforms,
  parseArgs,
  repoSlug,
  updaterPart,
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

test("updater parts have release.yml's shape", () => {
  const common = { version: "0.5.0", repo: "Wabfall/GameUnite", tag: "v0.5.0", signature: "SIG\n" };
  const url = (a) => `https://github.com/Wabfall/GameUnite/releases/download/v0.5.0/${a}`;
  assert.deepEqual(updaterPart({ ...common, platform: "windows", asset: "GameUnite_0.5.0_x64-setup.exe" }), {
    version: "0.5.0",
    platforms: {
      "windows-x86_64": { signature: "SIG", url: url("GameUnite_0.5.0_x64-setup.exe") },
    },
  });
  const mac = updaterPart({ ...common, platform: "macos", asset: "GameUnite.app.tar.gz" });
  assert.deepEqual(Object.keys(mac.platforms), ["darwin-aarch64", "darwin-x86_64"]);
  assert.equal(mac.platforms["darwin-x86_64"].url, url("GameUnite.app.tar.gz"));
  const linux = updaterPart({ ...common, platform: "linux", asset: "a.AppImage" });
  assert.deepEqual(Object.keys(linux.platforms), ["linux-x86_64"]);
});

test("otherPlatforms keeps the other machines' entries and drops ours", () => {
  const latest = {
    version: "0.5.0",
    notes: "GameUnite 0.5.0",
    platforms: {
      "windows-x86_64": { signature: "W", url: "w" },
      "darwin-aarch64": { signature: "OLD", url: "m" },
      "darwin-x86_64": { signature: "OLD", url: "m" },
    },
  };
  assert.deepEqual(otherPlatforms(latest, ["darwin-aarch64", "darwin-x86_64"]), {
    version: "0.5.0",
    platforms: { "windows-x86_64": { signature: "W", url: "w" } },
  });
  assert.equal(otherPlatforms(latest, Object.keys(latest.platforms)), null);
  assert.equal(otherPlatforms(null, ["linux-x86_64"]), null);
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
