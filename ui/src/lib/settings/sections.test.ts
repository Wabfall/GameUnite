import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "../i18n";
import type { Actions } from "./actions";
import { emptyContext, sectionItems } from "./sections";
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
});
