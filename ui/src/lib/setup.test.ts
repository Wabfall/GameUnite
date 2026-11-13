import { describe, expect, it } from "vitest";
import { defaultAnswers, firstStep, nextStep, progress, stepsToShow } from "./setup";

describe("setup flow", () => {
  it("starts at the first unanswered step", () => {
    expect(firstStep({ steps: { welcome: { status: "done", at: 1 } }, answers: {} })).toBe("existing");
  });

  it("hides steps that have nothing to show", () => {
    const shown = stepsToShow({ existing: { found: false }, bios: { systems: [] } });
    expect(shown).not.toContain("existing");
    expect(shown).not.toContain("bios");
    expect(shown[0]).toBe("welcome");
    expect(shown.at(-1)).toBe("summary");
  });

  it("goes forward and reports progress", () => {
    const shown = ["welcome", "roms", "summary"] as const;
    expect(nextStep([...shown], "welcome")).toBe("roms");
    expect(nextStep([...shown], "summary")).toBeNull();
    expect(progress([...shown], "roms")).toEqual({ index: 2, total: 3 });
  });

  it("proposes the found ROM folders and detected stores", () => {
    const roms = defaultAnswers("roms", {
      candidates: [{ path: "D:\\roms", system: null, counts: { snes: 2 } }],
      scratchSystems: ["snes"],
    });
    expect(roms.roots).toEqual([{ path: "D:\\roms", system: null }]);
    const stores = defaultAnswers("stores", { detected: { gog: true } });
    expect((stores.stores as Record<string, boolean>).gog).toBe(true);
    expect((stores.stores as Record<string, boolean>).steam).toBe(true);
  });
});
