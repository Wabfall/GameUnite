import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { biasLabel, hasQuality, isNativeApp, qualityEntries } from "./gamequality";

describe("a game's quality lines", () => {
  beforeEach(() => setLanguage("en"));

  it("shows widescreen and 60 fps only when a patch exists", () => {
    const e = qualityEntries({ bias: 0, widescreen: null, fps60: false }, { widescreen: true, fps60: false }, true);
    expect(e.map((x) => x.id)).toEqual(["quality", "widescreen"]);
    const f = qualityEntries({ bias: 1, widescreen: null, fps60: true }, { widescreen: false, fps60: true }, true);
    expect(f.map((x) => x.id)).toEqual(["quality", "fps60"]);
  });

  it("says when a line follows the default", () => {
    const [q, ws] = qualityEntries(
      { bias: 0, widescreen: null, fps60: false },
      { widescreen: true, fps60: false },
      false,
    );
    expect(q.value).toBe("Automatic (default)");
    expect(ws.value).toBe("Off (default)");
    const [p, on] = qualityEntries(
      { bias: 1, widescreen: true, fps60: false },
      { widescreen: true, fps60: false },
      false,
    );
    expect(p.value).toBe("Prettier");
    expect(on.value).toBe("On");
  });

  it("names the bias for the game page chip", () => {
    expect([-1, 0, 1].map(biasLabel)).toEqual(["Smoother", "Automatic", "Prettier"]);
  });
});

describe("which games have a quality choice", () => {
  it("leaves out store games and native Android apps", () => {
    expect(hasQuality("snes")).toBe(true);
    expect(hasQuality("pcgames")).toBe(false);
    expect(hasQuality("androidgames")).toBe(false);
    expect(hasQuality("androidapps")).toBe(false);
  });

  it("tells native Android apps from store games", () => {
    expect(isNativeApp("androidgames")).toBe(true);
    expect(isNativeApp("androidapps")).toBe(true);
    expect(isNativeApp("pcgames")).toBe(false);
    expect(isNativeApp("gba")).toBe(false);
  });
});
