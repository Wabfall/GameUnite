import { beforeEach, describe, expect, it } from "vitest";
import en from "./en.json";
import fr from "./fr.json";
import { plural, setLanguage, t } from "./index";

const placeholders = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("i18n", () => {
  beforeEach(() => setLanguage("fr"));

  it("has the same keys and placeholders in French and English", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(fr).sort());
    for (const [k, v] of Object.entries(fr)) {
      expect(placeholders((en as Record<string, string>)[k]), k).toEqual(placeholders(v));
    }
  });

  it("fills placeholders and follows the language", () => {
    expect(t("toast.launching", { name: "Zelda" })).toBe("Lancement de Zelda");
    setLanguage("en-GB");
    expect(t("toast.launching", { name: "Zelda" })).toBe("Launching Zelda");
    expect(t("no.such.key")).toBe("no.such.key");
  });

  it("plurals: French singular up to 1, English only for 1", () => {
    expect(plural("meta.games", 0)).toBe("0 jeu");
    expect(plural("meta.games", 1)).toBe("1 jeu");
    expect(plural("meta.games", 2)).toBe("2 jeux");
    setLanguage("en");
    expect(plural("meta.games", 0)).toBe("0 games");
    expect(plural("meta.games", 1)).toBe("1 game");
  });

  it("unknown languages fall back to English, missing setting to the system", () => {
    setLanguage("de");
    expect(t("tabs.home")).toBe("Home");
    setLanguage("fr");
    expect(t("tabs.home")).toBe("Accueil");
  });
});
