// The versions the install and update check runs on.

import assert from "node:assert/strict";
import { test } from "node:test";
import { parseArgs, patiently, pick } from "./windows-install-update.mjs";

const release = (v, extra = {}) => ({
  tag_name: `v${v}`,
  draft: false,
  assets: [{ name: `GameUnite_${v}_x64-setup.exe`, browser_download_url: `https://example.org/${v}.exe` }],
  ...extra,
});
const LIST = [
  release("0.5.0-rc.12", { draft: true }),
  release("0.5.0-rc.11"),
  release("0.5.0-rc.10", { assets: [] }),
  release("0.5.0-rc.9"),
  release("0.5.0-rc.8"),
];

test("the newest published version, from the one before it that has an installer", () => {
  assert.deepEqual(pick(LIST, parseArgs([])), {
    from: "0.5.0-rc.9",
    to: "0.5.0-rc.11",
    setup: "https://example.org/0.5.0-rc.9.exe",
  });
});

test("the installer of a Mac", () => {
  const dmg = (v) => release(v, { assets: [{ name: `GameUnite_${v}_universal.dmg`, browser_download_url: `${v}.dmg` }] });
  assert.equal(pick([dmg("0.5.0"), dmg("0.4.0")], parseArgs([]), "_universal.dmg").setup, "0.4.0.dmg");
});

test("two chosen versions", () => {
  assert.equal(pick(LIST, parseArgs(["--from", "v0.5.0-rc.8", "--to", "0.5.0-rc.9"])).from, "0.5.0-rc.8");
});

test("nothing to update from, or a version without an installer", () => {
  assert.throws(() => pick(LIST, { from: "0.5.0-rc.11", to: "0.5.0-rc.9" }), /no published version before/);
  assert.throws(() => pick(LIST, { from: null, to: "0.5.0-rc.10" }), /no published installer/);
  assert.throws(() => parseArgs(["now"]), /unexpected argument/);
});

test("the search for an update is asked again while GitHub refuses it", async () => {
  let asked = 0;
  const ask = () => {
    if (++asked < 3) throw new Error("refused");
    return "found";
  };
  assert.equal(await patiently(ask, { wait: 0, list: "data:,refused" }), "found");
  assert.equal(asked, 3);
});
