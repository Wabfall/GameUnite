import { beforeEach, describe, expect, it } from "vitest";
import en from "./en.json";
import { LANGUAGES, lang, locale, plural, resolveLanguage, setLanguage, setPlatform, t } from "./index";

type Dict = Record<string, string>;
const files = import.meta.glob<Dict>("./*.json", { eager: true, import: "default" });
const dict = (id: string): Dict => files[`./${id}.json`];
/** `{device}` ("Mac" or "PC") is filled by `t` itself: a language may just say "computer". */
const placeholders = (s: string) =>
  [...s.matchAll(/\{(\w+)\}/g)]
    .map((m) => m[1])
    .filter((p) => p !== "device")
    .sort();
/** `meta.games.one` → `meta.games`: the keys `plural()` reads. */
const pluralBase = (k: string) => k.match(/^(.*)\.(zero|one|two|few|many|other)$/)?.[1];

describe("i18n", () => {
  beforeEach(() => setLanguage("fr"));

  it("has one JSON file per language of LANGUAGES, and no other", () => {
    const ids = LANGUAGES.map((l) => l.id).sort();
    const fileIds = Object.keys(files)
      .map((p) => p.slice(2, -".json".length))
      .sort();
    expect(fileIds).toEqual(ids);
    expect(new Set(ids).size).toBe(ids.length);
    for (const l of LANGUAGES) expect(l.id, l.id).toMatch(/^[a-z]{2,3}$/);
  });

  // Every language translates every key: adding a key to en.json means adding it to every file.
  for (const l of LANGUAGES.filter((l) => l.id !== "en")) {
    it(`${l.id}: every English key, same placeholders, plural forms of its own language`, () => {
      const d = dict(l.id);
      const missing = Object.keys(en).filter((k) => !(k in d));
      expect(missing, `${l.id}.json misses keys`).toEqual([]);
      const categories = new Intl.PluralRules(l.locale).resolvedOptions().pluralCategories as string[];
      for (const [k, v] of Object.entries(d)) {
        expect(typeof v, k).toBe("string");
        expect(v.trim(), `${l.id}: ${k} is empty`).not.toBe("");
        const reference = (en as Dict)[k] ?? (en as Dict)[`${pluralBase(k)}.other`];
        expect(reference, `${l.id}: ${k} is not an English key nor a plural form of one`).toBeDefined();
        if (!(k in en)) {
          const category = k.slice(k.lastIndexOf(".") + 1);
          expect(categories, `${l.id}: ${k} is not a plural category of ${l.locale}`).toContain(category);
        }
        expect(placeholders(v), `${l.id}: ${k}`).toEqual(placeholders(reference));
      }
    });
  }

  it("fills placeholders and follows the language", () => {
    expect(t("toast.launching", { name: "Zelda" })).toBe("Lancement de Zelda");
    setLanguage("en-GB");
    expect(t("toast.launching", { name: "Zelda" })).toBe("Launching Zelda");
    expect(t("no.such.key")).toBe("no.such.key");
  });

  it("names this computer for what it is", () => {
    expect(t("settings.sec.host")).toBe("Partager ce PC");
    setPlatform("macos");
    expect(t("settings.sec.host")).toBe("Partager ce Mac");
    setPlatform("windows");
    expect(t("settings.sec.host")).toBe("Partager ce PC");
  });

  it("plurals: French singular up to 1, English only for 1", () => {
    expect(plural("meta.games", 0)).toBe("0 jeu");
    expect(plural("meta.games", 1)).toBe("1 jeu");
    expect(plural("meta.games", 2)).toBe("2 jeux");
    setLanguage("en");
    expect(plural("meta.games", 0)).toBe("0 games");
    expect(plural("meta.games", 1)).toBe("1 game");
  });

  it("plurals: the language's own categories, else `other`", () => {
    setLanguage("ru");
    expect(plural("meta.games", 1)).toBe("1 игра");
    expect(plural("meta.games", 3)).toBe("3 игры");
    expect(plural("meta.games", 5)).toBe("5 игр");
    setLanguage("ja");
    expect(plural("meta.games", 1)).toBe("ゲーム 1 本");
  });

  it("the home's emulator banner counts its consoles", () => {
    setLanguage("en");
    expect(plural("assistant.emu.title", 1)).toBe("1 console has games but no emulator");
    expect(plural("assistant.emu.title", 3)).toBe("3 consoles have games but no emulator");
    setLanguage("fr");
    expect(plural("assistant.emu.title", 1)).toBe("1 console a des jeux mais pas d'émulateur");
  });

  it("system codes pick the language by its first part; unknown ones fall back to English", () => {
    expect(resolveLanguage("pt-BR").id).toBe("pt");
    expect(resolveLanguage("zh_CN").id).toBe("zh");
    expect(resolveLanguage("DE").id).toBe("de");
    setLanguage("xx");
    expect(lang()).toBe("en");
    expect(t("tabs.home")).toBe("Home");
    setLanguage("ja");
    expect(locale()).toBe("ja-JP");
    setLanguage("fr");
    expect(t("tabs.home")).toBe("Accueil");
  });
});
