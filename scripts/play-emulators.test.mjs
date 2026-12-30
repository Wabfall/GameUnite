import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { RUNS, atari2600, msx, partOf } from "./play-emulators.mjs";

const read = (f) => JSON.parse(readFileSync(new URL(`../catalog/${f}`, import.meta.url), "utf8"));

test("every emulator GameUnite announces is installed, and played when a free game exists", () => {
  // Eden and Ryujinx: their files are never fetched. RetroArch: its cores have their own checks.
  // Moonlight, Apollo and the stores' helpers are not emulators.
  const others = ["eden", "ryujinx", "retroarch", "moonlight", "apollo", "legendary", "gogdl"];
  const all = read("emulators.json").emulators.map((e) => e.id);
  const missing = all.filter((id) => !others.includes(id) && !RUNS.some((r) => r.id === id));
  assert.deepEqual(missing, []);
});

test("each run names a launch line of its console, for that emulator", () => {
  const systems = read("systems.json").systems;
  for (const r of RUNS.filter((r) => r.game)) {
    const lines = systems.find((s) => s.id === r.game).commands;
    for (const os of ["windows", "macos", "linux"])
      assert.ok(
        lines[os].some((l) => l.label === r.with && l.emulator === r.id),
        `${r.id} on ${r.game}, ${os}`,
      );
  }
});

test("the parts share the emulators, without cutting one in two", () => {
  const parts = ["1/3", "2/3", "3/3"].map((p) => partOf(RUNS, p));
  assert.equal(parts.flat().length, RUNS.length);
  for (const id of new Set(RUNS.map((r) => r.id)))
    assert.equal(parts.filter((p) => p.some((r) => r.id === id)).length, 1);
});

test("our own cartridges have the size and the start their consoles ask for", () => {
  assert.equal(atari2600().length, 4096);
  assert.equal(atari2600().readUInt16LE(0xffc), 0xf000);
  assert.equal(msx().length, 16384);
  assert.equal(msx().toString("latin1", 0, 2), "AB");
});
