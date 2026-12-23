import { describe, expect, it } from "vitest";
import type { ClientHostView } from "./bindings/ClientHostView";
import type { GameDetail } from "./bindings/GameDetail";
import { currentSource, sourceLabel, sourceOptions, sourcesOf } from "./sources";
import { setLanguage } from "./i18n";

const hosts = [{ id: "h1", name: "PC-Salon", addr: "x", online: true, macs: [] }] as ClientHostView[];
const game = (over: Record<string, unknown>, summary: Record<string, unknown> = {}) =>
  ({
    summary: { id: 1, name: "Game", systemId: "pcgames", installed: true, ...summary },
    storeKey: "steam:620",
    remote: null,
    localRunner: null,
    ...over,
  }) as unknown as GameDetail;

describe("where to play", () => {
  void setLanguage("en");

  it("a game only here has one place", () => {
    const s = sourcesOf(game({}), hosts, null);
    expect(s.map((x) => x.place)).toEqual(["local"]);
    expect(sourceLabel(s[0])).toBe("This device · Steam");
  });

  it("a PC's game this phone can run too: here with GameNative, or there", () => {
    const s = sourcesOf(
      game({ remote: { host: "h1", game: "5", alt: false }, localRunner: "GameNative" }),
      hosts,
      null,
    );
    expect(s.map((x) => [x.place, x.detail])).toEqual([
      ["local", "GameNative"],
      ["remote", "Online"],
    ]);
    expect(sourceLabel(s[1])).toBe("PC-Salon · Steam");
  });

  it("a ROM in both places says its region and its emulator", () => {
    const s = sourcesOf(
      game({ remote: { host: "h1", game: "5", alt: true } }, { systemId: "snes", name: "Super Metroid (USA)" }),
      hosts,
      "Snes9x",
    );
    expect(sourceLabel(s[0])).toBe("This device · USA");
    expect(s[0].detail).toBe("Snes9x");
  });

  it("the player's choice wins, then the setting, then what is there", () => {
    const both = sourcesOf(game({ remote: { host: "h1", game: "5", alt: true } }), hosts, null);
    expect(currentSource(both, null, "local")?.place).toBe("local");
    expect(currentSource(both, null, "remote")?.place).toBe("remote");
    expect(currentSource(both, "local", "remote")?.place).toBe("local");
    // The PC is not paired any more: the choice waits, the game starts here.
    expect(currentSource(sourcesOf(game({}), hosts, null), "remote", "local")?.place).toBe("local");
  });

  it("one heading per device, the current one ticked, what is missing said", () => {
    const list = sourcesOf(game({ remote: { host: "h1", game: "5", alt: true } }, { installed: false }), hosts, null);
    const o = sourceOptions(list, list[1]);
    expect(o.filter((x) => x.heading).map((x) => x.label)).toEqual(["On this device", "On PC-Salon, remotely"]);
    expect(o.find((x) => x.id === "remote")?.on).toBe(true);
    expect(o.find((x) => x.id === "local")?.detail).toBe("To install");
  });
});
