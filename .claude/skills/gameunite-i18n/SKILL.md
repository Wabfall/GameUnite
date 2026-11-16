---
name: gameunite-i18n
description: Keep GameUnite's interface translated into all its languages (en, fr, de, es, it, pt, nl, pl, ru, uk, tr, ja, ko, zh). Use it whenever a change adds, renames, rewords or removes text the user sees in the interface (a label, a toast, a menu entry, an error, a setting), and when Wabfall asks for a new language or to fix a translation ("ajoute le suédois", "la traduction japonaise est bizarre"), even if he does not mention translations.
---

# Translate GameUnite's interface

The interface is in 14 languages. Each one is a flat JSON file in `ui/src/lib/i18n/` (`en.json`, `fr.json`, `ja.json`…), and `ui/src/lib/i18n/languages.ts` lists them (id, native name, BCP 47 locale). English is the reference and the fallback. `ui/src/lib/i18n/i18n.test.ts` fails as soon as one file misses a key, has an empty text or other `{placeholders}` than English: a new string is not done until every language has it.

Reply to Wabfall in French, short; code, keys, commits stay in English (`AGENTS.md`).

## Adding or changing text

1. **In the code**, never write user-visible text: `t("area.what", { name })`, or `plural("area.things", n)` for a count. Dates and numbers: `toLocaleString(locale())` / `toLocaleDateString(locale(), …)`. Units go through keys too (`unit.gb`). Never branch on `lang() === "fr"`.
2. **Keys**: `<area>.<what>` in lowercase, the area being your lane's prefix (`store.*`, `download.*`, `setup.*`…, execution order section 4). Placeholders are `{name}`, `{n}`, `{path}`…, identical in every language.
3. **Translate into every language yourself**, as a native speaker would write it for a TV game launcher: short, natural, the platform's usual words (Steam, Android, Windows terms in that language), the same tone as the file around it (French and most others use the informal *tu/du*; Japanese and Korean polite forms; Russian and Ukrainian *вы*). Brand and product names stay as they are (GameUnite, Steam, RetroAchievements, ScreenScraper…). Read neighbouring keys of the same file to reuse its words: e.g. *Konsole*, *ゲーム機*, *游戏机* for "console"; *Sammlung*, *コレクション*, *合集* for "collection".
4. **Write them in one block file** (in your scratchpad, not the repository) and add it to every locale file at once:

   ```json
   {
     "store.sync": { "en": "Sync now", "fr": "Synchroniser", "de": "Jetzt synchronisieren", "es": "Sincronizar ahora", "it": "Sincronizza ora", "pt": "Sincronizar agora", "nl": "Nu synchroniseren", "pl": "Synchronizuj teraz", "ru": "Синхронизировать", "uk": "Синхронізувати", "tr": "Şimdi eşitle", "ja": "今すぐ同期", "ko": "지금 동기화", "zh": "立即同步" }
   }
   ```

   ```sh
   node .claude/skills/gameunite-i18n/scripts/i18n.mjs add <block.json>
   ```

   It refuses a block that misses a language, changes a placeholder or reuses an existing key, and appends the keys at the end of each file without touching the rest.
5. **Plurals**: give `<base>.one` and `<base>.other` like English. Polish, Russian and Ukrainian also need `few` and `many`, written under the `.other` entry as `"pl.few"`, `"pl.many"`, `"ru.few"`… (e.g. ru: one "{n} игра", few "{n} игры", many "{n} игр"). `plural()` picks the form with `Intl.PluralRules`. Japanese, Korean, Chinese and Turkish use the same text for both.
6. **Rewording** an existing English text: change it in every file (edit the JSON directly; the meaning changed, so every translation must follow). **Removing** a key: `i18n.mjs remove <key>…`.
7. **Check**: `node .claude/skills/gameunite-i18n/scripts/i18n.mjs check` (add `--verbose` to also list texts left identical to English), then `npm --prefix ui test`.

## Adding a language

1. A line in `ui/src/lib/i18n/languages.ts`: `id` = lowercase ISO 639 code (also the `language` setting and the file name), `name` in the language itself, `locale` with its region (`sv-SE`).
2. `ui/src/lib/i18n/<id>.json` with **every** key of `en.json`, in the same order, translated (plus `few`/`many`… if `Intl.PluralRules` gives them for whole numbers). Work through `en.json` from top to bottom in chunks; never machine-copy English.
3. If Steam has that language, map it in `crates/gu-app/src/steam.rs` (`language`: Steam's API code and a country) so store descriptions come in it, with a line in the `languages_map_to_steam_codes…` test.
4. Run `i18n.mjs check`, `npm --prefix ui test`, `npm --prefix ui run check`, `cargo test -p gu-app steam::`.
5. Right-to-left languages (Arabic, Hebrew, Persian) also need `dir="rtl"` on the document and a check of every screen: tell Wabfall before starting one.

The Rust side accepts any 2–3 letter id for the `language` setting (`crates/gu-app/src/settings.rs`); an id the interface does not know shows English.
