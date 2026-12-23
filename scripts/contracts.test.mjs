import assert from "node:assert/strict";
import { test } from "node:test";
import { fingerprint, judge } from "./contracts/check.mjs";
import { shape } from "./contracts/builds.mjs";
import { names } from "./contracts/names.mjs";
import { markdown, summary } from "./contracts/report.mjs";
import { Words, readable } from "./contracts/words.mjs";

const program = (...parts) => {
  const w = new Words();
  w.add(Buffer.concat(parts.map((p) => (typeof p === "string" ? Buffer.from(`${p}\0`, "latin1") : p))));
  return w;
};
const utf16 = (s) => Buffer.concat([Buffer.from([0]), Buffer.from(s, "utf16le"), Buffer.from([0, 0])]);

test("a name is found in either alphabet, at any address", () => {
  const w = program("\x01\x02", "VerticalSync", utf16("upscale_multiplier"), "\x03", utf16("OddAddress"));
  assert.ok(w.has("VerticalSync"));
  assert.ok(w.has("upscale_multiplier"));
  assert.ok(w.has("OddAddress"));
  assert.ok(!w.has("VSyncInterval"));
});

test("a short name must stand alone, a long one may be part of another", () => {
  const w = program("Uppercase", "xInternalResolutionScale");
  assert.ok(!w.has("Up"));
  assert.ok(!w.has("case"));
  assert.ok(w.has("InternalResolution"));
  assert.ok(readable("VSync") && !readable("L1") && !readable("-f"));
});

test("names that the program puts together when it runs", () => {
  const w = program("player_%d_button_a", "Main Stick", "Down", "fullscreen", "Hotkeys", "new.toml", "rewind");
  assert.ok(w.has("player_*_button_a"));
  assert.ok(!w.has("player_*_button_b"));
  assert.ok(w.has("Main Stick/Down"));
  assert.ok(!w.has("Main Stick/Left"));
  assert.ok(w.has("--fullscreen"));
  assert.ok(w.has("input_rewind_btn") && w.has("input_rewind_axis"));
  assert.ok(!w.has("input_screenshot_btn"));
  assert.ok(w.has("Hotkeys.ini"));
  assert.ok(w.has("old.toml|new.toml"));
});

const CONTRACT = {
  files: { main: ["config/qt-config.ini"], game: ["GameSettings/{GAME}.ini"] },
  settings: { main: { Controls: ["profiles\\*\\button_a", "profiles\\*\\button_a\\default"], UI: ["Main%20Window"] } },
  options: ["-f"],
  android: { components: ["org.app/.Play", "org.old/.Play"], actions: ["android.intent.action.VIEW"], extras: ["ROM"] },
};

test("what is looked for in a build", () => {
  assert.deepEqual(
    [...names(CONTRACT, "windows-x64").keys()],
    ["qt-config.ini", "Controls", "button_a", "UI", "Main Window", "-f"],
  );
  assert.deepEqual([...names(CONTRACT, "android-arm64").keys()], ["org.app", "org.app.Play", "ROM"]);
});

test("a name the checked build had, and the new one does not, is a break", () => {
  const wanted = new Map([
    ["VSyncInterval", "setting"],
    ["InternalResolution", "setting"],
    ["put_together", "setting"],
  ]);
  const old = program("VSyncInterval", "InternalResolution");
  const checked = { absent: judge(wanted, (n) => old.has(n)).absent };
  assert.deepEqual(checked.absent, ["put_together"]);
  const renamed = program("VerticalSync", "InternalResolution");
  assert.deepEqual(judge(wanted, (n) => renamed.has(n), checked).missing, ["VSyncInterval"]);
  assert.deepEqual(judge(wanted, (n) => old.has(n), checked).missing, []);
});

test("a file keeps its shape from one version to the next, until it is renamed", () => {
  const now = shape("rpcs3-v0.0.44-20776-ffbb3493_win64_msvc.7z");
  assert.equal(shape("rpcs3-v0.0.43-20581-fd027c99_win64_msvc.7z"), now);
  assert.notEqual(shape("rpcs3-v0.0.44-20776-ffbb3493_macos.7z"), now);
  assert.notEqual(shape("azahar-2124.3-windows-msvc.zip"), shape("azahar-windows-msvc-2127.1.1.zip"));
});

test("a contract that changes has to be looked for again", () => {
  const wanted = names(CONTRACT, "windows-x64");
  const before = fingerprint(wanted);
  assert.equal(fingerprint(new Map([...wanted].reverse())), before);
  assert.notEqual(fingerprint(new Map([...wanted, ["new", "setting"]])), before);
});

test("the weekly issue starts with what broke, and is empty when nothing did", () => {
  const row = { app: "ppsspp", name: "PPSSPP", target: "windows-x64", version: "2.0", from: "1.13", missing: [] };
  const broken = { ...row, state: "broken", missing: ["VSyncInterval"] };
  const text = markdown([{ ...row, state: "holds", absent: [] }, broken]);
  assert.ok(text.indexOf("VSyncInterval") < text.indexOf("nothing GameUnite uses has gone"));
  assert.match(text, /\| PPSSPP \| Windows \| 1\.13 \| 2\.0 \| `VSyncInterval` \|/);
  assert.equal(
    markdown([
      { ...row, state: "checked" },
      { ...row, state: "holds", absent: [] },
    ]),
    "",
  );
  assert.match(summary([broken]), /1\.13 → 2\.0: VSyncInterval/);
});
