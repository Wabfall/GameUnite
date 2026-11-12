import en from "./en.json";
import fr from "./fr.json";

export type Lang = "fr" | "en";
const dicts: Record<Lang, Record<string, string>> = { fr, en };
let current: Lang = "en";

/** `fr…` → French, anything else → English; without a setting, the system language. */
export function setLanguage(setting?: string | null): void {
  const code = (setting || (typeof navigator !== "undefined" ? navigator.language : "en")).toLowerCase();
  current = code.startsWith("fr") ? "fr" : "en";
  if (typeof document !== "undefined") document.documentElement.lang = current;
}

export const lang = (): Lang => current;
export const locale = (): string => (current === "fr" ? "fr-FR" : "en-GB");

export function t(key: string, params: Record<string, string | number> = {}): string {
  const s = dicts[current][key] ?? dicts.en[key] ?? key;
  return s.replace(/\{(\w+)\}/g, (whole, k: string) => (k in params ? String(params[k]) : whole));
}

/** `<key>.one` / `<key>.other`; `{n}` is the count unless `params.n` overrides it. */
export function plural(key: string, n: number, params: Record<string, string | number> = {}): string {
  const one = current === "fr" ? n <= 1 : n === 1;
  return t(`${key}.${one ? "one" : "other"}`, { n, ...params });
}
