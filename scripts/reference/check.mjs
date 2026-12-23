// Keeps the reference true (`npm run reference:check`, in CI's lint job):
//
// - every view, setup screen and dialog of `ui/src` is in the gallery, and in a feature sheet;
// - every promise of a sheet is checked by a test that exists, or by hand with a written procedure;
// - every decision named exists and still stands, and a reversal is written on both sides;
// - every app or service a sheet depends on is in apps.md, and the reverse;
// - every text is there in English and in French.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { CHECKED, LEVELS, readReference } from "./sheets.mjs";

const ROOT = join(import.meta.dirname, "..", "..");

/** The files of the interface that are a screen of their own. */
export function screenFiles(list) {
  return [
    ...list("views").map((f) => `views/${f}`),
    ...list("components/setup").map((f) => `components/setup/${f}`),
    ...list("components")
      .filter((f) => /(Modal|Error|Screen|Code|End|saver)$/.test(f))
      .map((f) => `components/${f}`),
  ];
}

/** Does this test exist? Rust: `fn name(`; the others: their title. */
export function hasTest(file, name, source) {
  if (!name) return false;
  if (file.endsWith(".rs")) return new RegExp(`\\bfn ${name}\\(`).test(source);
  return ['"', "'", "`"].some((q) => source.includes(`${q}${name}${q}`));
}

export function problems({ features, decisions, devices, apps }, screens, files, read) {
  const out = [];
  const say = (where, what) => out.push(`${where}: ${what}`);

  const shown = new Set(screens.flatMap((s) => s.shows));
  for (const f of files) if (!shown.has(f)) say("e2e/gallery/screens.ts", `no picture of ui/src/${f}.svelte`);
  for (const s of screens)
    for (const f of [s.shows].flat())
      if (read(`ui/src/${f}.svelte`) === null) say(`screen ${s.id}`, `ui/src/${f}.svelte does not exist`);

  const known = new Map(decisions.map((d) => [d.id, d]));
  if (known.size !== decisions.length) say("decisions.md", "a number is used twice");
  decisions.forEach((d, i) => {
    const at = `decisions.md ${d.id}`;
    if (d.id !== `D${i + 1}`) say(at, `should be D${i + 1}: decisions are added at the end and never removed`);
    if (!/^\d{4}-\d\d-\d\d$/.test(d.date)) say(at, `the date is "${d.date}"`);
    if (i && d.date < decisions[i - 1].date) say(at, "is older than the one before it");
    if (!d.en || !d.fr) say(at, "needs its text and its FR: line");
    for (const o of d.odd) say(at, `"${o}" is neither "replaces D…" nor "replaced by D…"`);
    for (const r of d.replaces)
      if (!known.get(r)?.replacedBy.includes(d.id)) say(at, `replaces ${r}, which does not say "replaced by ${d.id}"`);
    for (const r of d.replacedBy)
      if (!known.get(r)?.replaces.includes(d.id)) say(at, `is replaced by ${r}, which does not say "replaces ${d.id}"`);
  });

  const exists = (at, tests) => {
    for (const t of tests) {
      const source = read(t.file);
      if (source === null) say(at, `${t.file} does not exist`);
      else if (!hasTest(t.file, t.name, source)) say(at, `${t.file} has no test "${t.name}"`);
    }
  };
  for (const a of apps) {
    const at = `apps.md ${a.id}`;
    if (!CHECKED[a.checked]) say(at, `"${a.checked}" is not a check (${Object.keys(CHECKED).join(", ")})`);
    if (a.checked === "sample" && !a.tests.length) say(at, "names no test for its sample");
    exists(at, a.tests);
    if (!a.name.fr || !a.uses.en || !a.uses.fr || !a.change.en || !a.change.fr)
      say(at, "needs its texts in both languages");
    if (!features.some((f) => f.depends.includes(a.id))) say(at, "no feature sheet depends on it");
  }

  const ids = new Set(screens.map((s) => s.id));
  const covered = new Set(features.flatMap((f) => f.screens));
  for (const s of screens) if (!covered.has(s.id)) say(`screen ${s.id}`, "is in no feature sheet");
  for (const f of features) {
    const at = `features/${f.id}.md`;
    if (!f.title.en || !f.title.fr) say(at, "the title is `# English · Français`");
    if (!f.intro.en || !f.intro.fr) say(at, "needs its first line and its FR: line");
    if (!f.promises.length) say(at, "promises nothing");
    for (const s of f.screens) if (!ids.has(s)) say(at, `the gallery has no screen "${s}"`);
    for (const [letter, list] of [
      ["P", f.promises],
      ["O", f.outside],
    ])
      list.forEach((p, i) => {
        if (p.id !== `${letter}${i + 1}`) say(`${at} ${p.id}`, `should be ${letter}${i + 1}`);
        if (!p.fr) say(`${at} ${p.id}`, "has no FR: line");
        for (const d of p.decisions) {
          if (!known.has(d)) say(`${at} ${p.id}`, `${d} does not exist`);
          else if (known.get(d).replacedBy.length)
            say(`${at} ${p.id}`, `rests on ${d}, replaced by ${known.get(d).replacedBy}`);
        }
      });
    for (const d of f.depends)
      if (!apps.some((a) => a.id === d)) say(at, `depends on "${d}", which apps.md does not have`);
    for (const p of f.promises) {
      if (!p.tests.length && !p.hand.length) say(`${at} ${p.id}`, "has neither a test nor a check by hand");
      exists(`${at} ${p.id}`, p.tests);
      for (const h of p.hand) if (read(h) === null) say(`${at} ${p.id}`, `${h} does not exist`);
    }
  }
  for (const d of devices) {
    if (!LEVELS[d.level])
      say(`devices.md ${d.name.en}`, `"${d.level}" is not a level (${Object.keys(LEVELS).join(", ")})`);
    if (!d.name.fr || !d.en || !d.fr) say(`devices.md ${d.name.en}`, "needs a French name and both texts");
  }
  return out;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { SCREENS } = await import("../../e2e/gallery/screens.ts");
  const list = (dir) =>
    readdirSync(join(ROOT, "ui", "src", dir))
      .filter((f) => f.endsWith(".svelte"))
      .map((f) => f.slice(0, -7));
  const read = (file) => (existsSync(join(ROOT, file)) ? readFileSync(join(ROOT, file), "utf8") : null);
  const reference = readReference(ROOT);
  const found = problems(reference, SCREENS, screenFiles(list), read);
  for (const p of found) console.error(`✗ ${p}`);
  const promises = reference.features.flatMap((f) => f.promises);
  const tested = promises.filter((p) => p.tests.length).length;
  console.log(
    `${SCREENS.length} screens, ${reference.features.length} features, ${promises.length} promises (${tested} tested, ${promises.length - tested} by hand only), ${reference.decisions.length} decisions, ${reference.apps.length} outside apps`,
  );
  if (found.length) process.exit(1);
}
