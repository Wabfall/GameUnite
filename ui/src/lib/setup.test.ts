import { describe, expect, it } from "vitest";
import type { Capabilities } from "./bindings/Capabilities";
import { defaultAnswers, firstStep, nextStep, progress, stepsToShow } from "./setup";

function caps(platform: Capabilities["platform"], stores: string[] = []): Capabilities {
  return {
    platform,
    canKillGame: platform !== "android",
    hasExitCombo: platform !== "android",
    canWatchProcess: platform !== "android",
    canInstallEmulators: true,
    canConfigureEmulators: true,
    launchesByIntent: platform === "android",
    canAutostart: true,
    canAddToSteam: platform === "linux",
    hasHomeApp: platform === "android",
    hasUsageAccess: platform === "android",
    stores,
  };
}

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

  it("hides the desktop-only steps on Android and keeps the ones that apply", () => {
    const shown = stepsToShow(
      {
        existing: { found: true, games: 10 },
        stores: { detected: {} },
        roms: {},
        emulators: { systems: [] },
        bios: { systems: [] },
        accounts: {},
        startup: {},
      },
      caps("android"),
    );
    expect(shown).toEqual(["welcome", "roms", "emulators", "accounts", "startup", "summary"]);
    const desktop = stepsToShow(
      { existing: { found: true, games: 10 }, stores: { detected: {} }, players: {}, quality: {} },
      caps("windows", ["steam"]),
    );
    expect(desktop).toContain("existing");
    expect(desktop).toContain("stores");
    expect(desktop).toContain("players");
    expect(desktop).toContain("quality");
  });

  it("proposes the Android channels and the SAF picker on Android", () => {
    const emulators = defaultAnswers(
      "emulators",
      {
        systems: [
          {
            system: "dreamcast",
            present: false,
            emulator: "flycast",
            channels: [
              { channel: "playStore", version: null },
              { channel: "apk", version: "2.7" },
            ],
          },
          { system: "snes", present: true, emulator: "retroarch", channels: [] },
        ],
      },
      caps("android"),
    );
    expect(emulators.androidInstalls).toEqual([{ id: "flycast", channel: "playStore" }]);
    expect(emulators.install).toEqual([]);
    const roms = defaultAnswers("roms", { candidates: [], scratchSystems: [] }, caps("android"));
    expect(roms.rootsSaf).toEqual([]);
    expect(defaultAnswers("startup", {}, caps("android"))).toEqual({ homeApp: false });
  });

  it("shows the existing step for another frontend and ticks the latest one only", () => {
    const shown = stepsToShow({ existing: { found: false, frontends: [{ kind: "pegasus", dir: "E:\\roms" }] } });
    expect(shown).toContain("existing");

    const answers = defaultAnswers("existing", {
      frontends: [
        { kind: "pegasus", dir: "E:\\roms", games: 12, modified: 20 },
        { kind: "playnite", dir: "C:\\Playnite", games: 3, modified: 20 },
      ],
    });
    const ticked = (answers.frontends as { kind: string; import: boolean }[]).filter((f) => f.import);
    expect(ticked.map((f) => f.kind)).toEqual(["playnite"]);
  });
});
