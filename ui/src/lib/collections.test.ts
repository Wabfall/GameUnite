import { beforeEach, describe, expect, it } from "vitest";
import { collectionName, groupLabel } from "./collections";
import { setLanguage } from "./i18n";

describe("collections", () => {
  beforeEach(() => setLanguage("fr"));
  it("translates automatic collections only", () => {
    expect(collectionName({ kind: "auto", name: "auto:recent" })).toBe("Derniers joués");
    expect(collectionName({ kind: "custom", name: "auto:x" })).toBe("auto:x");
    setLanguage("en");
    expect(collectionName({ kind: "auto", name: "auto:all" })).toBe("All games");
  });

  it("names smart collections from their metadata", () => {
    expect(collectionName({ kind: "auto", name: "smart:genre:Sports" })).toBe("Sports");
    expect(collectionName({ kind: "auto", name: "smart:theme:Football" })).toBe("Football");
    expect(collectionName({ kind: "auto", name: "smart:decade:1990" })).toBe("Années 1990");
    expect(collectionName({ kind: "auto", name: "smart:top" })).toBe("Les mieux notés");
    expect(collectionName({ kind: "auto", name: "smart:series:Pokémon" })).toBe("Pokémon");
    expect(groupLabel("smart:series")).toBe("Séries");
    expect(groupLabel("smart:themes")).toBe("Thèmes");
    expect(groupLabel(null)).toBe("Collections");
    expect(groupLabel("Mes jeux")).toBe("Mes jeux");
  });
});
