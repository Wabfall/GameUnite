// Reads docs/reference: the feature sheets, the decisions and the devices. They are Markdown first,
// written to be read on GitHub; this keeps to the few shapes docs/reference/README.md describes.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

/** How far a device is supported (docs/reference/devices.md). */
export const LEVELS = {
  guaranteed: { en: "Guaranteed", fr: "Garanti" },
  expected: { en: "Should work", fr: "Devrait marcher" },
  "best effort": { en: "Best effort", fr: "Au mieux" },
  no: { en: "Not supported", fr: "Non pris en charge" },
};

/** `# Title · Titre` */
function title(line) {
  const [en, fr] = line
    .replace(/^#+\s*/, "")
    .split(" · ")
    .map((s) => s.trim());
  return { en, fr };
}

/** Splits on a separator that is not between backticks. */
const parts = (text, by) =>
  text
    .split(new RegExp(`${by}(?=(?:[^\`]*\`[^\`]*\`)*[^\`]*$)`))
    .map((s) => s.trim())
    .filter(Boolean);

const code = (text) => [...text.matchAll(/`([^`]+)`/g)].map((m) => m[1]);

/** `a.spec.ts › Settings › Play`; `b.rs › it_runs` */
const tests = (text) =>
  parts(text, ";").map((t) => {
    const [file, ...name] = (code(t)[0] ?? t).split(" › ");
    return { file, name: name.join(" › ") };
  });

/** `- **P1** Text.` and the indented lines under it: `FR:`, `Test:`, `By hand:`, `Decisions:`. */
function items(lines) {
  const list = [];
  for (const line of lines) {
    const start = line.match(/^- \*\*([A-Z]\d+)\*\* (.*)$/);
    if (start) {
      list.push({ id: start[1], en: start[2], fr: "", tests: [], hand: [], decisions: [] });
      continue;
    }
    const key = line.match(/^ {2}(FR|Test|By hand|Decisions): (.*)$/);
    const item = list.at(-1);
    if (!item || !key) {
      if (line.trim()) throw new Error(`not understood: ${line}`);
      continue;
    }
    if (key[1] === "FR") item.fr = key[2];
    if (key[1] === "Test") item.tests = tests(key[2]);
    if (key[1] === "By hand") item.hand = parts(key[2], ";").map((t) => t.replaceAll("`", ""));
    if (key[1] === "Decisions") item.decisions = key[2].split(/,\s*/);
  }
  return list;
}

/** The lines of a document by `## Heading`; what comes before the first one is under "". */
function sections(text) {
  const all = { "": [] };
  let at = "";
  for (const line of text.split("\n")) {
    const h = line.match(/^## (.*)$/);
    if (h) all[(at = h[1].trim())] = [];
    else all[at].push(line);
  }
  return all;
}

const paragraph = (lines) => {
  const fr = lines.find((l) => l.startsWith("FR: "));
  const en = lines.filter((l) => l.trim() && !l.startsWith("#") && !l.startsWith("FR: ")).join(" ");
  return { en, fr: fr?.slice(4) ?? "" };
};

const SHEET = ["", "Promises", "Out of scope", "Depends on", "Screens"];

export function readFeature(id, text) {
  const s = sections(text);
  const unknown = Object.keys(s).filter((k) => !SHEET.includes(k));
  if (unknown.length) throw new Error(`unknown heading "${unknown[0]}" (${SHEET.slice(1).join(", ")})`);
  return {
    id,
    title: title(s[""].find((l) => l.startsWith("# ")) ?? "#"),
    intro: paragraph(s[""]),
    promises: items(s.Promises ?? []),
    outside: items(s["Out of scope"] ?? []),
    depends: code((s["Depends on"] ?? []).join(" ")),
    screens: code((s.Screens ?? []).join(" ")),
  };
}

/** `## D12 · Title · Titre`, a line `2026-12-22 · Library · replaces D3`, then the text and its `FR:`. */
export function readDecisions(text) {
  const all = [];
  for (const [heading, lines] of Object.entries(sections(text))) {
    const h = heading.match(/^(D\d+) · (.+) · (.+)$/);
    if (!h) {
      if (heading) throw new Error(`not a decision: ## ${heading}`);
      continue;
    }
    const at = lines.findIndex((l) => l.trim());
    const [date, area, ...links] = lines[at].split(" · ").map((x) => x.trim());
    const link = (word) => links.flatMap((l) => l.match(new RegExp(`^${word} (D\\d+)$`))?.[1] ?? []);
    all.push({
      id: h[1],
      title: { en: h[2], fr: h[3] },
      date,
      area,
      replaces: link("replaces"),
      replacedBy: link("replaced by"),
      odd: links.filter((l) => !/^(replaces|replaced by) D\d+$/.test(l)),
      ...paragraph(lines.slice(at + 1)),
    });
  }
  return all;
}

/** How a change in an outside app is noticed (docs/reference/apps.md). */
export const CHECKED = {
  weekly: { en: "Read every week", fr: "Lue chaque semaine" },
  sample: { en: "A sample in the tests", fr: "Un exemple dans les tests" },
  "by hand": { en: "By hand", fr: "À la main" },
};

/** `## \`steam\` Steam · Steam`, what GameUnite uses, `Checked:`, `Test:`, then `If it changes:`. */
export function readApps(text) {
  const all = [];
  for (const [heading, lines] of Object.entries(sections(text))) {
    const h = heading.match(/^`([a-z0-9-]+)` (.+)$/);
    if (!h) continue; // "How a change is noticed"
    const at = lines.findIndex((l) => l.startsWith("Checked: "));
    const test = lines.find((l) => l.startsWith("Test: "));
    const change = lines.findIndex((l) => l.startsWith("If it changes: "));
    if (at < 0 || change < 0) throw new Error(`docs/reference/apps.md: ${h[1]} needs "Checked:" and "If it changes:"`);
    all.push({
      id: h[1],
      name: title(h[2]),
      uses: paragraph(lines.slice(0, at)),
      checked: lines[at].slice("Checked: ".length).trim(),
      tests: test ? tests(test.slice("Test: ".length)) : [],
      change: {
        en: lines[change].slice("If it changes: ".length),
        fr: paragraph(lines.slice(change)).fr,
      },
    });
  }
  return all;
}

/** The table of docs/reference/devices.md: `| Windows · Windows | guaranteed | … | FR: … |`. */
export function readDevices(text) {
  return text
    .split("\n")
    .filter((l) => /^\| (?!Device|---)/.test(l))
    .map((l) => {
      const c = l
        .split("|")
        .slice(1, -1)
        .map((x) => x.trim());
      return { name: title(c[0]), level: c[1], en: c[2], fr: c[3] };
    });
}

export function readReference(root) {
  const dir = join(root, "docs", "reference");
  const read = (...p) => readFileSync(join(dir, ...p), "utf8");
  return {
    features: readdirSync(join(dir, "features"))
      .filter((f) => f.endsWith(".md"))
      .sort()
      .map((f) => {
        try {
          return readFeature(f.slice(0, -3), read("features", f));
        } catch (e) {
          throw new Error(`docs/reference/features/${f}: ${e.message}`, { cause: e });
        }
      }),
    decisions: readDecisions(read("decisions.md")),
    devices: readDevices(read("devices.md")),
    apps: readApps(read("apps.md")),
  };
}
