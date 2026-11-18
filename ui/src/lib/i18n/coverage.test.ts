// What the code asks of the translations, checked against the files: every key the interface
// reads exists, every language has the plural forms its grammar needs, no language is English
// copied, and no code formats text in a language other than the interface's.

import { afterAll, describe, expect, it } from "vitest";
import en from "./en.json";
import { LANGUAGES, lang, locale, plural, setLanguage, t } from "./index";

type Dict = Record<string, string>;
const files = import.meta.glob<Dict>("./*.json", { eager: true, import: "default" });
const dict = (id: string): Dict => files[`./${id}.json`];
const EN = en as Dict;

/** The interface's own code (tests excluded), by path. */
const sources = Object.fromEntries(
  Object.entries(
    import.meta.glob<string>(["/src/**/*.ts", "/src/**/*.svelte", "!/src/**/*.test.ts"], {
      eager: true,
      query: "?raw",
      import: "default",
    }),
  ),
);
const lines = Object.entries(sources).flatMap(([file, text]) =>
  text.split("\n").map((line, i) => ({ at: `${file}:${i + 1}`, line })),
);

/** Keys read with a literal: `t("a.b")`, `plural("a.b", n)`. */
const literal = (fn: string) =>
  lines.flatMap(({ at, line }) =>
    [...line.matchAll(new RegExp(`\\b${fn}\\(\\s*["']([\\w.-]+)["']`, "g"))].map((m) => ({ at, key: m[1] })),
  );
/** Keys built at run time: `t(\`set.${key}\`)` → the fixed part before the first `${`. */
const templated = (fn: string) =>
  lines.flatMap(({ at, line }) =>
    [...line.matchAll(new RegExp(`\\b${fn}\\(\\s*\`([^\`]*)\``, "g"))].map((m) => ({
      at,
      prefix: m[1].split("${")[0],
    })),
  );

/** Plural categories a language uses for whole counts (`few`, `many` for pl, ru, uk). */
const categories = (loc: string): string[] => {
  const rules = new Intl.PluralRules(loc);
  return [...new Set(Array.from({ length: 1000 }, (_, n) => rules.select(n)))];
};

describe("i18n coverage", () => {
  afterAll(() => setLanguage("fr"));

  it("finds the interface's code", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(50);
    expect(literal("t").length).toBeGreaterThan(300);
  });

  it("every key read with t() exists in English (else the key itself shows on screen)", () => {
    const missing = literal("t").filter(({ key }) => !(key in EN));
    expect(missing.map(({ at, key }) => `${at} ${key}`)).toEqual([]);
  });

  it("every key read with plural() has its one and other forms in English", () => {
    const missing = literal("plural").filter(({ key }) => !(`${key}.one` in EN && `${key}.other` in EN));
    expect(missing.map(({ at, key }) => `${at} ${key}`)).toEqual([]);
  });

  it("every key built at run time starts like at least one English key", () => {
    const orphans = [...templated("t"), ...templated("plural")].filter(
      ({ prefix }) => prefix !== "" && !Object.keys(EN).some((k) => k.startsWith(prefix)),
    );
    expect(orphans.map(({ at, prefix }) => `${at} ${prefix}…`)).toEqual([]);
  });

  // `plural()` falls back to `.other` when a form is missing: "5 игры" instead of "5 игр".
  const bases = Object.keys(EN)
    .filter((k) => k.endsWith(".one") && `${k.slice(0, -4)}.other` in EN)
    .map((k) => k.slice(0, -4));
  for (const l of LANGUAGES) {
    it(`${l.id}: every plural has the forms ${l.locale} needs for whole counts`, () => {
      const d = dict(l.id);
      const missing = bases.flatMap((b) =>
        categories(l.locale)
          .filter((c) => !(`${b}.${c}` in d))
          .map((c) => `${b}.${c}`),
      );
      expect(missing).toEqual([]);
    });
  }

  it("plural() writes the count in every form of every language", () => {
    const counts = [0, 1, 2, 3, 5, 11, 21, 22, 25, 101, 1000];
    for (const l of LANGUAGES) {
      setLanguage(l.id);
      for (const b of bases)
        for (const n of counts) {
          const s = plural(b, n);
          expect(s, `${l.id} ${b} ${n}`).not.toMatch(/\{\w+\}/);
          if (/\{n\}/.test(EN[`${b}.other`])) expect(s, `${l.id} ${b} ${n}`).toContain(String(n));
        }
    }
  });

  // A few texts stay the same (Steam, Xbox, Collections, "{n} min"…); a file copied from English
  // would be far above this.
  for (const l of LANGUAGES.filter((l) => l.id !== "en")) {
    it(`${l.id}: is translated, not English copied`, () => {
      const d = dict(l.id);
      const words = Object.keys(EN).filter((k) => /\p{L}{4,}/u.test(EN[k].replace(/\{\w+\}/g, "")));
      const same = words.filter((k) => d[k] === EN[k]);
      expect(same.length / words.length, `${same.length} of ${words.length} texts identical to English`).toBeLessThan(
        0.15,
      );
    });
  }

  it("each language switches the document, the locale and the texts together", () => {
    for (const l of LANGUAGES) {
      setLanguage(l.id);
      expect(lang()).toBe(l.id);
      expect(locale()).toBe(l.locale);
      expect(document.documentElement.lang).toBe(l.locale);
      expect(t("tabs.home")).toBe(dict(l.id)["tabs.home"]);
      // Dates and numbers in that locale: Intl knows every tag of LANGUAGES.
      expect(Intl.DateTimeFormat.supportedLocalesOf([l.locale])).toEqual([l.locale]);
    }
  });
});

// The rule of AGENTS.md: dates and numbers through `locale()`, never a test on one language.
// A line listed here is a known exception, with its reason.
const KNOWN: Record<string, string> = {
  // The core describes BIOS files in French and English only (BiosLine.purposeFr / purposeEn).
  "/src/views/SystemFiles.svelte": 'lang() === "fr" ? l.purposeFr : l.purposeEn',
};

describe("locale-sensitive code", () => {
  const offending = (re: RegExp) =>
    lines.filter(
      ({ at, line }) =>
        re.test(line) && !Object.entries(KNOWN).some(([f, l]) => at.startsWith(`${f}:`) && line.includes(l)),
    );

  it("never branches on one language", () => {
    expect(offending(/\blang\(\)\s*[!=]==?/).map(({ at, line }) => `${at} ${line.trim()}`)).toEqual([]);
  });

  it("never hardcodes a locale tag (they live in languages.ts)", () => {
    const tags = LANGUAGES.map((l) => l.locale).join("|");
    const hits = offending(new RegExp(`["'](${tags})["']`)).filter(
      ({ at }) => !at.startsWith("/src/lib/i18n/languages.ts:"),
    );
    expect(hits.map(({ at, line }) => `${at} ${line.trim()}`)).toEqual([]);
  });

  it("formats dates and numbers in the interface's locale, not the system's", () => {
    // `toLocaleString()` / `Intl.DateTimeFormat(undefined…)` follow Windows, not the setting.
    const hits = offending(/\.toLocale(Date|Time)?String\(\s*\)|Intl\.\w+\(\s*(undefined|\[\]|\))/);
    expect(hits.map(({ at, line }) => `${at} ${line.trim()}`)).toEqual([]);
  });
});
