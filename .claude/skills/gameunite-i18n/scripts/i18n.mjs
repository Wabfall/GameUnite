#!/usr/bin/env node
// GameUnite interface translations: check what is missing, add or remove keys in every locale file.
//
//   node .claude/skills/gameunite-i18n/scripts/i18n.mjs check [--verbose]   (--verbose: also texts left identical to English)
//   node .claude/skills/gameunite-i18n/scripts/i18n.mjs add <block.json>
//   node .claude/skills/gameunite-i18n/scripts/i18n.mjs remove <key> [<key>…]
//
// <block.json> maps each new key to its text in every language:
//   { "store.sync": { "en": "Sync now", "fr": "Synchroniser", "de": "Jetzt synchronisieren", … } }
// Plural keys come as `<base>.one` / `<base>.other`; for pl, ru and uk also give `<base>.few` and
// `<base>.many` under the `.other` entry: { "x.other": { "en": "{n} rows", "ru": "{n} ряда",
// "ru.few": "{n} ряда", "ru.many": "{n} рядов", … } }.
// `add` refuses a block that misses a language, changes placeholders or reuses an existing key;
// it appends at the end of each file and keeps everything else as is.
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../../..");
const dir = join(root, "ui/src/lib/i18n");
const registry = readFileSync(join(dir, "languages.ts"), "utf8");
const langs = [...registry.matchAll(/\{\s*id:\s*"([a-z]+)",\s*name:\s*"[^"]*",\s*locale:\s*"([^"]+)"/g)].map(
  ([, id, locale]) => ({ id, locale }),
);
const read = (id) => JSON.parse(readFileSync(join(dir, `${id}.json`), "utf8"));
const write = (id, d) => writeFileSync(join(dir, `${id}.json`), JSON.stringify(d, null, 2) + "\n");
const ph = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
/** Extra plural forms a language needs for whole counts (pl, ru, uk: few and many); `one`/`other` are the English keys. */
const extraForms = (locale) => {
  const rules = new Intl.PluralRules(locale);
  const used = new Set(Array.from({ length: 1000 }, (_, n) => rules.select(n)));
  return ["zero", "two", "few", "many"].filter((c) => used.has(c));
};
/** Plural bases: English keys that come as both `<base>.one` and `<base>.other`. */
const pluralBases = (en) => Object.keys(en).filter((k) => k.endsWith(".one") && `${k.slice(0, -4)}.other` in en).map((k) => k.slice(0, -4));
const fail = (msg) => {
  console.error(msg);
  process.exit(1);
};

const [cmd, ...args] = process.argv.slice(2);

if (cmd === "check") {
  const en = read("en");
  const files = readdirSync(dir).filter((f) => f.endsWith(".json")).map((f) => f.slice(0, -5));
  let problems = 0;
  for (const f of files) if (!langs.some((l) => l.id === f)) (problems++, console.log(`${f}.json is not in languages.ts`));
  for (const { id, locale } of langs.filter((l) => l.id !== "en")) {
    let d;
    try {
      d = read(id);
    } catch {
      problems++;
      console.log(`${id}: no ${id}.json`);
      continue;
    }
    const missing = Object.keys(en).filter((k) => !(k in d));
    const sameAsEnglish = Object.keys(en).filter((k) => d[k] === en[k] && /[a-z]{4}/i.test(en[k].replace(/\{\w+\}/g, "")));
    const badPh = Object.keys(en).filter((k) => k in d && ph(d[k]) !== ph(en[k]));
    const pluralGaps = pluralBases(en).flatMap((b) => extraForms(locale).map((c) => `${b}.${c}`)).filter((k) => !(k in d));
    if (missing.length) (problems++, console.log(`${id}: missing ${missing.join(", ")}`));
    if (badPh.length) (problems++, console.log(`${id}: placeholders differ in ${badPh.join(", ")}`));
    if (pluralGaps.length) (problems++, console.log(`${id}: plural forms missing ${pluralGaps.join(", ")}`));
    if (sameAsEnglish.length && process.argv.includes("--verbose")) console.log(`${id}: ${sameAsEnglish.length} text(s) identical to English (fine for names, check the rest): ${sameAsEnglish.slice(0, 12).join(", ")}${sameAsEnglish.length > 12 ? "…" : ""}`);
  }
  console.log(problems ? `${problems} problem(s)` : `OK: ${langs.length} languages, ${Object.keys(en).length} keys`);
  process.exit(problems ? 1 : 0);
}

if (cmd === "add") {
  if (!args[0]) fail("usage: i18n.mjs add <block.json>");
  const block = JSON.parse(readFileSync(args[0], "utf8"));
  const dicts = Object.fromEntries(langs.map((l) => [l.id, read(l.id)]));
  for (const [key, texts] of Object.entries(block)) {
    if (key in dicts.en) fail(`${key} already exists in en.json`);
    if (!texts.en) fail(`${key}: no English text`);
    for (const { id, locale } of langs) {
      if (typeof texts[id] !== "string" || !texts[id].trim()) fail(`${key}: no "${id}" text`);
      if (ph(texts[id]) !== ph(texts.en)) fail(`${key}: "${id}" placeholders {${ph(texts[id])}} ≠ English {${ph(texts.en)}}`);
      if (key.endsWith(".other") && `${key.slice(0, -6)}.one` in block)
        for (const c of extraForms(locale))
          if (typeof texts[`${id}.${c}`] !== "string") fail(`${key}: "${id}" needs "${id}.${c}" (plural form)`);
    }
  }
  for (const [key, texts] of Object.entries(block))
    for (const { id } of langs) {
      dicts[id][key] = texts[id];
      if (key.endsWith(".other"))
        for (const c of ["zero", "two", "few", "many"])
          if (texts[`${id}.${c}`]) dicts[id][`${key.slice(0, -6)}.${c}`] = texts[`${id}.${c}`];
    }
  for (const { id } of langs) write(id, dicts[id]);
  console.log(`added ${Object.keys(block).length} key(s) to ${langs.length} files`);
  process.exit(0);
}

if (cmd === "remove") {
  if (!args.length) fail("usage: i18n.mjs remove <key> [<key>…]");
  for (const { id } of langs) {
    const d = read(id);
    for (const k of args) {
      delete d[k];
      // Removing a plural's `.other` also drops the extra forms (`.few`, `.many`…) of that base.
      if (k.endsWith(".other")) for (const c of ["zero", "two", "few", "many"]) delete d[`${k.slice(0, -6)}.${c}`];
    }
    write(id, d);
  }
  console.log(`removed ${args.join(", ")} from ${langs.length} files`);
  process.exit(0);
}

fail("usage: i18n.mjs check | add <block.json> | remove <key>…");
