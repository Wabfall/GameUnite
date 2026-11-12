import { describe, expect, it } from "vitest";
import type { RootRow } from "./bindings/RootRow";
import type { UnrecognisedRow } from "./bindings/UnrecognisedRow";
import { sortUnrecognised, summary, systemsForGuess, totalGames } from "./roots";

const root = (p: Partial<RootRow>): RootRow => ({
  id: "main",
  path: "C:\\roms",
  system: null,
  watch: true,
  network: false,
  rescanMinutes: 60,
  counts: {},
  ...p,
});

const unknown = (p: Partial<UnrecognisedRow>): UnrecognisedRow => ({
  rootId: "main",
  path: "C:\\roms\\x",
  isDir: false,
  guess: null,
  ...p,
});

describe("roots view model", () => {
  it("summarises games in catalog order", () => {
    expect(summary({ gba: 45, snes: 120 }, ["snes", "gba"])).toBe("SNES 120 · GBA 45");
    expect(summary({}, ["snes"])).toBe("");
  });

  it("keeps four systems then counts the rest", () => {
    const counts = { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6 };
    expect(summary(counts, ["a", "b", "c", "d", "e", "f"])).toBe("A 1 · B 2 · C 3 · D 4 · +2");
  });

  it("totals a root's games", () => {
    expect(totalGames(root({ counts: { snes: 2, gba: 3 } }))).toBe(5);
  });

  it("sorts unrecognised items by root then path", () => {
    const rows = [unknown({ path: "b" }), unknown({ rootId: "r1", path: "a" }), unknown({ path: "a" })];
    expect(sortUnrecognised(rows).map((r) => `${r.rootId}/${r.path}`)).toEqual([
      "main/a",
      "main/b",
      "r1/a",
    ]);
  });

  it("puts the guess first in the system choice", () => {
    const systems = [{ id: "snes" }, { id: "gba" }, { id: "nds" }];
    expect(systemsForGuess(systems, "gba").map((s) => s.id)).toEqual(["gba", "snes", "nds"]);
    expect(systemsForGuess(systems, null).map((s) => s.id)).toEqual(["snes", "gba", "nds"]);
    expect(systemsForGuess(systems, "ps2").map((s) => s.id)).toEqual(["snes", "gba", "nds"]);
  });
});
