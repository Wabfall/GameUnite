import { describe, expect, it } from "vitest";
import type { ClientHostView } from "./bindings/ClientHostView";
import type { GameDetail } from "./bindings/GameDetail";
import { currentSource, sourceLabel, sourceOptions, sourcesOf } from "./sources";
import { setLanguage } from "./i18n";

const hosts = [{ id: "h1", name: "PC-Salon", addr: "x", state: "online", macs: [] }] as ClientHostView[];
const game = (over: Record<string, unknown>, summary: Record<string, unknown> = {}) =>
  ({
    summary: { id: 1, name: "Game", systemId: "pcgames", installed: true, ...summary },
    storeKey: "steam:620",
    remote: null,
    localRunner: null,
    ...over,
  }) as unknown as GameDetail;

const none = () => null;

describe("where to play", () => {
  void setLanguage("en");

  it("a game only here has one place", () => {
    const s = sourcesOf(game({}), hosts, none);
    expect(s.map((x) => x.place)).toEqual(["local"]);
    expect(sourceLabel(s[0])).toBe("This device · Steam");
  });

  it("a PC's game this phone can run too: here with GameNative, or there", () => {
    const s = sourcesOf(
      game({ remote: { host: "h1", game: "5", alt: false }, localRunner: "GameNative" }),
      hosts,
      none,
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
      () => "Snes9x",
    );
    expect(sourceLabel(s[0])).toBe("This device · USA");
    expect(s[0].detail).toBe("Snes9x");
  });

  it("the player's choice wins, then the setting, then what is there", () => {
    const both = sourcesOf(game({ remote: { host: "h1", game: "5", alt: true } }), hosts, none);
    expect(currentSource(both, 1, null, "local")?.place).toBe("local");
    expect(currentSource(both, 1, null, "remote")?.place).toBe("remote");
    expect(currentSource(both, 1, "local", "remote")?.place).toBe("local");
    // The PC is not paired any more: the choice waits, the game starts here.
    expect(currentSource(sourcesOf(game({}), hosts, none), 1, "remote", "local")?.place).toBe("local");
  });

  it("one heading per device, the current one ticked, what is missing said", () => {
    const list = sourcesOf(game({ remote: { host: "h1", game: "5", alt: true } }, { installed: false }), hosts, none);
    const o = sourceOptions(list, list[1], true);
    expect(o.filter((x) => x.heading).map((x) => x.label)).toEqual(["On this device", "On PC-Salon, remotely"]);
    expect(o.find((x) => x.id === "1:remote")?.on).toBe(true);
    expect(o.find((x) => x.id === "1:local")?.detail).toBe("To install");
  });

  it("a game with copies: each region or store in its place, this device first", () => {
    const copy = (id: number, label: string, over: Record<string, unknown> = {}) => ({
      id,
      label,
      installed: true,
      remote: null,
      storeKey: null,
      playFrom: null,
      localRunner: null,
      ...over,
    });
    const d = game(
      {
        storeKey: null,
        copies: [
          copy(1, "USA"),
          copy(3, "USA", { remote: { host: "h1", game: "9", alt: false } }),
          copy(2, "Europe", { remote: { host: "h1", game: "8", alt: true } }),
        ],
      },
      { systemId: "snes", name: "Super Metroid" },
    );
    const list = sourcesOf(d, hosts, (id) => (id === 1 ? "RetroArch" : "Snes9x"));
    expect(list.map((s) => [s.game, sourceLabel(s)])).toEqual([
      [1, "This device · USA"],
      [2, "This device · Europe"],
      [3, "PC-Salon · USA"],
      [2, "PC-Salon · Europe"],
    ]);
    expect(list.slice(0, 2).map((s) => s.detail)).toEqual(["RetroArch", "Snes9x"]);
    // The copy shown is the one that plays; the setting only chooses among its places.
    expect(currentSource(list, 1, null, "remote")).toBe(list[0]);
    expect(currentSource(list, 2, null, "remote")).toBe(list[3]);
    // One heading per device, not per copy.
    const lines = sourceOptions(list, list[0], true);
    expect(lines.filter((x) => x.heading)).toHaveLength(2);
    expect(lines.filter((x) => x.on).map((x) => x.id)).toEqual(["1:local"]);
  });
});
