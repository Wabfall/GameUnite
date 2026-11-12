import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "../i18n";
import type { Actions } from "./actions";
import { emptyContext, sectionItems, subItems } from "./sections";
import type { Settings } from "../bindings/Settings";

/** Every action does nothing: only the shape of the sections is tested. */
export const noActions = new Proxy({}, { get: () => () => undefined }) as Actions;

export const settings = {
  language: null,
  interface: { mode: "full", code: [], startFullscreen: false, startWithWindows: false, previews: true, previewDelayMs: 1300, previewSound: "auto" },
  screensaver: { delayMin: 10, kind: "video", source: "all" },
} as unknown as Settings;

describe("settings sections", () => {
  beforeEach(() => setLanguage("fr"));

  it("Interface: language, mode, start, previews", () => {
    const items = sectionItems("interface", settings, emptyContext(), noActions);
    expect(items.map((i) => i.id)).toEqual([
      "language", "mode", "code", "sep1", "startFullscreen", "startWithWindows", "sep2", "previews", "previewDelay", "previewSound",
    ]);
    const lang = items[0];
    if (lang.kind !== "choice") throw new Error();
    expect(lang.path).toBe("language");
    expect(lang.options.map((o) => o.value)).toEqual([null, "fr", "en"]);
  });

  it("Screensaver: the collections are sources", () => {
    const ctx = { ...emptyContext(), collections: [{ id: 1, name: "Canapé", kind: "custom", hidden: false }] } as ReturnType<typeof emptyContext>;
    const src = sectionItems("saver", settings, ctx, noActions).find((i) => i.id === "source");
    if (src?.kind !== "choice") throw new Error();
    expect(src.options.map((o) => o.value)).toEqual(["all", "favorites", "collection:Canapé"]);
  });

  it("Launching, Library, Events and About have their lines", () => {
    const full = {
      ...settings,
      launch: { exitCombo: true, killAfterS: 6, pcKillAfterS: 12, selfExitEmulators: ["retroarch"], pauseInterface: true, minimizeOnLaunch: false, returnToFront: true, trackPlaytime: true, emulatorLogs: {} },
      esde: { writeBack: true },
      esdeDataDir: null,
      esdeInstallDir: null,
      romDir: null,
      pcGames: { steam: true, epic: true, ubisoft: true, exclude: [], hideEsdeDuplicates: true },
      library: { purgeMissingAfterDays: 30, hiddenSystems: ["nes"], systemOrder: [] },
      kid: { maxAge: null, collections: [] },
      events: { timeoutS: 10 },
      updates: { enabled: false, endpoint: "" },
    } as unknown as Settings;
    const ctx = {
      ...emptyContext(),
      systems: [
        { id: "snes", fullName: "Super Nintendo", manufacturer: "Nintendo", gameCount: 3, hidden: false },
        { id: "nes", fullName: "NES", manufacturer: "Nintendo", gameCount: 1, hidden: true },
      ],
      scripts: [{ event: "game-start", scripts: ["mode-jeu.bat"] }],
      about: { version: "0.1.0", configDir: "C:\\cfg", logDir: "C:\\logs", portable: false, updatesReady: false },
    };
    const ids = (id: Parameters<typeof sectionItems>[0]) => sectionItems(id, full, ctx, noActions).map((i) => i.id);
    expect(ids("launch")).toContain("killAfterS");
    expect(ids("launch")).toContain("writeBack");
    const lib = sectionItems("library", full, ctx, noActions);
    expect(lib.find((i) => i.id === "systems")).toMatchObject({ value: "1 / 2" });
    expect(ids("events")).toEqual(["ev:game-start", "timeout", "folder"]);
    expect(ids("about")[0]).toBe("version");
    expect(ids("parental")).toEqual(["mode", "code", "maxAge", "kidCollections"]);
  });

  it("Controls: glyphs, pads, keyboard, exit combo; a pad lists its 10 actions", () => {
    const s = {
      ...settings,
      input: { nintendoConfirmEast: true, glyphs: "auto", profiles: {}, keyboard: {}, exitButtons: ["select", "start"] },
      launch: { exitCombo: true },
    } as unknown as Settings;
    const map = { profiles: { xbox: { accept: "south", favorite: "north" } }, customized: [] };
    const ids = sectionItems("controls", s, { ...emptyContext(), inputMap: map }, noActions).map((i) => i.id);
    expect(ids).toEqual(["glyphs", "confirmEast", "sep1", "pad:xbox", "pad:playstation", "pad:nintendo", "pad:generic", "keyboard", "sep2", "exitCombo", "exitButtons"]);
    const pad = subItems("pad:xbox", s, map, noActions);
    expect(pad.filter((i) => i.kind === "action" && i.id.startsWith("act:")).length).toBe(10);
    expect(pad.find((i) => i.id === "act:accept")).toMatchObject({ value: "A" });
    expect(subItems("keyboard", s, map, noActions).find((i) => i.id === "key:favorite")).toMatchObject({ value: "F" });
  });
});
