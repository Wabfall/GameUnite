import { describe, expect, it } from "vitest";
import type { Capabilities } from "./bindings/Capabilities";
import {
  availableWays,
  defaultAnswers,
  detectedWays,
  emulatorLine,
  firstScreen,
  foundWays,
  hasExisting,
  nextScreen,
  previousScreen,
  progress,
  SCREEN_STEPS,
  screenOf,
  screensFor,
  STEP_ORDER,
  startWithSystemKey,
} from "./setup";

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

const windows = caps("windows", ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"]);

describe("setup ways of playing", () => {
  it("offers what each platform can do, most likely first", () => {
    expect(availableWays(windows)).toEqual(["pc", "emulation", "remote", "host"]);
    expect(availableWays(caps("macos", ["steam"]))).toEqual(["remote", "pc", "emulation"]);
    expect(availableWays(caps("android"))).toEqual(["emulation", "android", "remote"]);
    // No store on this platform: no PC games card.
    expect(availableWays(caps("linux"))).toEqual(["emulation", "remote", "host"]);
  });

  it("ticks what the machine already shows", () => {
    expect(detectedWays({}, windows)).toEqual([]);
    const infos = {
      stores: { detected: { steam: true } },
      roms: { candidates: [{ path: "D:\\roms", counts: { snes: 3 } }] },
      remote: { found: [{ id: "pc" }], paired: [] },
      host: { enabled: false, apollo: { installed: true } },
    };
    expect(detectedWays(infos, windows)).toEqual(["pc", "emulation", "remote", "host"]);
    // A folder without games is not a sign of emulation; an ES-DE library is.
    expect(detectedWays({ roms: { candidates: [{ path: "D:\\x", counts: { snes: 0 } }] } }, windows)).toEqual([]);
    expect(detectedWays({ existing: { found: true, games: 12 } }, windows)).toEqual(["emulation"]);
    // Android always plays emulated games; it never shares.
    expect(detectedWays({ host: { apollo: { installed: true } } }, caps("android"))).toEqual(["emulation", "android"]);
    // Ticked at first, but "Found here" is only said of what was found.
    expect(foundWays({}, caps("android"))).toEqual([]);
  });

  it("shows only the screens of the ways chosen", () => {
    expect(screensFor([], windows)).toEqual(["welcome", "profile", "summary"]);
    expect(screensFor(["pc"], windows)).toEqual(["welcome", "profile", "stores", "summary"]);
    expect(screensFor(["emulation", "remote"], windows)).toEqual([
      "welcome",
      "profile",
      "roms",
      "emulators",
      "remote",
      "summary",
    ]);
    expect(screensFor(["pc", "emulation", "remote", "host"], windows)).toHaveLength(8);
    // A way the platform does not offer is ignored, even when remembered from elsewhere.
    expect(screensFor(["pc", "host", "remote"], caps("android"))).toEqual(["welcome", "profile", "remote", "summary"]);
  });

  it("covers every step of the core with exactly one screen", () => {
    const covered = Object.values(SCREEN_STEPS).flat();
    expect([...covered].sort()).toEqual([...STEP_ORDER].sort());
    expect(screenOf("bios")).toBe("emulators");
    expect(screenOf("existing")).toBe("profile");
    expect(screenOf("startup")).toBe("summary");
  });

  it("resumes at the first unanswered screen and moves through the chosen ones", () => {
    const screens = screensFor(["emulation"], windows);
    expect(firstScreen({ steps: {} }, screens)).toBe("welcome");
    const done = { status: "done" as const, at: 1 };
    expect(firstScreen({ steps: { welcome: done, profile: done } }, screens)).toBe("roms");
    expect(nextScreen(screens, "profile")).toBe("roms");
    expect(nextScreen(screens, "summary")).toBeNull();
    expect(previousScreen(screens, "roms")).toBe("profile");
    expect(previousScreen(screens, "welcome")).toBeNull();
    expect(progress(screens, "emulators")).toEqual({ index: 4, total: 5 });
  });

  it("shows the existing collections for ES-DE or another frontend", () => {
    expect(hasExisting(null)).toBe(false);
    expect(hasExisting({ found: false, games: 0, frontends: [] })).toBe(false);
    expect(hasExisting({ found: false, frontends: [{ kind: "pegasus", dir: "E:\\roms" }] })).toBe(true);
    expect(hasExisting({ found: true, games: 0 })).toBe(true);
  });
});

describe("the emulator of a console", () => {
  const line = { emulatorName: "DuckStation", note: "Its author does not allow repackaging" };

  it("is said by its name, with the system files still missing", () => {
    expect(emulatorLine(line, false)).toBe("DuckStation");
    expect(emulatorLine(line, false, ["scph5502.bin"])).toBe("DuckStation · scph5502.bin");
    expect(emulatorLine({ emulatorName: null, note: "" }, false)).toBe("—");
  });

  it("is on Android the apps that run it, the ones GameUnite does not install too", () => {
    expect(emulatorLine({ emulatorName: null, note: "DraStic, melonDS" }, true)).toBe("DraStic, melonDS");
    expect(emulatorLine({ emulatorName: "RetroArch", note: "" }, true)).toBe("RetroArch");
  });
});

describe("setup default answers", () => {
  it("follows the system language until it is changed", () => {
    expect(defaultAnswers("welcome", { language: null })).toEqual({});
  });

  it("keeps the ways chosen at the last run", () => {
    expect(defaultAnswers("profile", { chosen: ["pc"] })).toEqual({ ways: ["pc"] });
    expect(defaultAnswers("profile", null)).toEqual({ ways: [] });
  });

  it("proposes the found ROM folders and the stores of the platform", () => {
    const roms = defaultAnswers("roms", {
      candidates: [
        { path: "D:\\roms", system: null, counts: { snes: 2 } },
        { path: "E:\\empty", system: null, counts: { snes: 0 } },
      ],
      scratchSystems: ["snes"],
    });
    expect(roms.roots).toEqual([{ path: "D:\\roms", system: null }]);
    const stores = defaultAnswers("stores", { detected: { gog: true } }, windows).stores as Record<string, boolean>;
    expect(stores.gog).toBe(true);
    expect(stores.steam).toBe(true);
    expect(stores.epic, "found the day it is installed").toBe(true);
    const mac = defaultAnswers("stores", { detected: {} }, caps("macos", ["steam", "gog"])).stores;
    expect(Object.keys(mac as object)).toEqual(["steam", "gog"]);
  });

  it("queues each missing emulator once, even for several consoles", () => {
    const emulators = defaultAnswers(
      "emulators",
      {
        systems: [
          { system: "snes", present: false, install: true, emulator: "retroarch" },
          { system: "gba", present: false, install: true, emulator: "retroarch" },
          { system: "ps2", present: true, emulator: "pcsx2" },
          { system: "switch", present: false, install: false, guided: false, emulator: "ryujinx" },
        ],
      },
      windows,
    );
    expect(emulators.install).toEqual(["retroarch"]);
  });

  it("picks the Play Store first on Android and the SAF picker for folders", () => {
    const emulators = defaultAnswers(
      "emulators",
      {
        systems: [
          {
            system: "dreamcast",
            present: false,
            emulator: "flycast",
            channels: [
              { channel: "apk", version: "2.7" },
              { channel: "playStore", version: null },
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

  it("turns sharing on when the user asked to share this PC", () => {
    expect(defaultAnswers("host", { enabled: false })).toEqual({ enabled: true });
  });

  it("ticks only the latest frontend to import", () => {
    const answers = defaultAnswers("existing", {
      frontends: [
        { kind: "pegasus", dir: "E:\\roms", games: 12, modified: 20 },
        { kind: "playnite", dir: "C:\\Playnite", games: 3, modified: 20 },
      ],
    });
    const ticked = (answers.frontends as { kind: string; import: boolean }[]).filter((f) => f.import);
    expect(ticked.map((f) => f.kind)).toEqual(["playnite"]);
  });

  it("names the start-up option after the system", () => {
    expect(startWithSystemKey(windows)).toBe("set.startWithWindows");
    expect(startWithSystemKey(caps("macos"))).toBe("setup.startup.withMacos");
    expect(startWithSystemKey(caps("linux"))).toBe("setup.startup.withLinux");
  });
});
