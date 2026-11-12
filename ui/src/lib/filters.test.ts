import { beforeEach, describe, expect, it } from "vitest";
import { describeFilter, emptyFilter, mergeQuery, nextSort, PRESETS, presetOf, stars, withPreset } from "./filters";
import { setLanguage } from "./i18n";

describe("filters", () => {
  beforeEach(() => setLanguage("fr"));

  it("narrows the page's query, never widens it", () => {
    const base = { favoritesOnly: true, system: "snes" };
    expect(mergeQuery(base, emptyFilter())).toEqual(base);
    expect(
      mergeQuery(base, withPreset({ genres: ["RPG"], minPlayers: 2, text: "  mana ", neverPlayed: true })),
    ).toEqual({ favoritesOnly: true, system: "snes", genres: ["RPG"], minPlayers: 2, text: "mana", neverPlayed: true });
  });

  it("knows which chip a filter is", () => {
    expect(presetOf(emptyFilter())).toBe("all");
    expect(presetOf(withPreset({ minRating: 0.8 }))).toBe("top");
    expect(presetOf(withPreset({ systems: ["n64"] }))).toBe("sys:n64");
    expect(presetOf(withPreset({ minRating: 0.8, favoritesOnly: true }))).toBeNull();
    expect(presetOf(withPreset({ text: "   " }))).toBe("all");
  });

  it("has an Installed chip", () => {
    const chip = PRESETS.find((p) => p.id === "installed");
    expect(chip?.filter).toEqual({ installedOnly: true });
    expect(presetOf(withPreset({ installedOnly: true }))).toBe("installed");
  });

  it("describes a filter and cycles sorts", () => {
    expect(
      describeFilter(withPreset({ minPlayers: 2, minRating: 0.8, systems: ["snes"] }), (id) => id.toUpperCase()),
    ).toBe("SNES · 2 joueurs et plus · ★ 4 et plus");
    expect(stars(0.9)).toBe("4,5");
    expect(nextSort(["name", "ratingDesc"], "ratingDesc")).toBe("name");
  });
});
