import { LANGUAGES, type Language } from "./languages";

export { LANGUAGES, type Language } from "./languages";

/** A language id of `LANGUAGES` (`"fr"`, `"en"`, `"ja"`…). */
export type Lang = string;

type Dict = Record<string, string>;
const files = import.meta.glob<Dict>("./*.json", { eager: true, import: "default" });
const dicts: Record<string, Dict> = Object.fromEntries(
  Object.entries(files).map(([path, dict]) => [path.slice(2, -".json".length), dict]),
);

const english = LANGUAGES[0];
let current: Language = english;
let rules = new Intl.PluralRules(english.locale);

/** The language for a setting or a system code: `pt-BR` → `pt`; unknown → English. */
export function resolveLanguage(code: string): Language {
  const c = code.toLowerCase();
  return LANGUAGES.find((l) => l.id === c) ?? LANGUAGES.find((l) => l.id === c.split(/[-_]/)[0]) ?? english;
}

/** The setting's language; without a setting, the system's; anything unknown → English. */
export function setLanguage(setting?: string | null): void {
  current = resolveLanguage(setting || (typeof navigator !== "undefined" ? navigator.language : "en"));
  rules = new Intl.PluralRules(current.locale);
  if (typeof document !== "undefined") document.documentElement.lang = current.locale;
}

export const lang = (): Lang => current.id;
export const locale = (): string => current.locale;

let mac = false;

/** The platform `{device}` names in the texts about this computer: a Mac is not called a PC. */
export function setPlatform(platform: string | null | undefined): void {
  mac = platform === "macos";
}

export function t(key: string, params: Record<string, string | number> = {}): string {
  const s = dicts[current.id]?.[key] ?? dicts.en[key] ?? key;
  return s.replace(/\{(\w+)\}/g, (whole, k: string) => {
    if (k in params) return String(params[k]);
    return k === "device" ? (mac ? "Mac" : t("device.pc")) : whole;
  });
}

/**
 * `<key>.<category>` for the language's plural category of `n` (`one`, `few`, `many`, `other`…,
 * CLDR via `Intl.PluralRules`), else `<key>.other`. `{n}` is the count unless `params.n` overrides it.
 */
export function plural(key: string, n: number, params: Record<string, string | number> = {}): string {
  const category = rules.select(n);
  const dict = dicts[current.id] ?? dicts.en;
  const k = `${key}.${category}` in dict ? `${key}.${category}` : `${key}.other`;
  return t(k, { n, ...params });
}
