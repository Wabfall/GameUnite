/**
 * Every interface language. Adding one (see `.claude/skills/gameunite-i18n/SKILL.md`):
 * 1. a line here (`id` = the JSON file name and the `language` setting, lowercase);
 * 2. `<id>.json` next to `en.json`, with every key of `en.json` translated;
 * 3. if Steam has the language, a line in `crates/gu-app/src/steam.rs` (`language`).
 * `i18n.test.ts` fails until the file and this list agree.
 */
export interface Language {
  /** Setting value and file name: `pt` → `pt.json`. */
  id: string;
  /** The language's own name, shown as is in every language. */
  name: string;
  /** BCP 47 tag for dates, numbers and plural rules. */
  locale: string;
}

export const LANGUAGES: readonly Language[] = [
  { id: "en", name: "English", locale: "en-GB" },
  { id: "fr", name: "Français", locale: "fr-FR" },
  { id: "de", name: "Deutsch", locale: "de-DE" },
  { id: "es", name: "Español", locale: "es-ES" },
  { id: "it", name: "Italiano", locale: "it-IT" },
  { id: "pt", name: "Português (Brasil)", locale: "pt-BR" },
  { id: "nl", name: "Nederlands", locale: "nl-NL" },
  { id: "pl", name: "Polski", locale: "pl-PL" },
  { id: "ru", name: "Русский", locale: "ru-RU" },
  { id: "uk", name: "Українська", locale: "uk-UA" },
  { id: "tr", name: "Türkçe", locale: "tr-TR" },
  { id: "ja", name: "日本語", locale: "ja-JP" },
  { id: "ko", name: "한국어", locale: "ko-KR" },
  { id: "zh", name: "简体中文", locale: "zh-CN" },
];
