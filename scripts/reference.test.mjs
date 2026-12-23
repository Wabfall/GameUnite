import assert from "node:assert/strict";
import { test } from "node:test";
import { hasTest, problems, screenFiles } from "./reference/check.mjs";
import { pair, summary } from "./reference/compare.mjs";
import { readApps, readDecisions, readDevices, readFeature } from "./reference/sheets.mjs";

const SHEET = `# Launching · Lancer

One press on Play.

FR: Un appui.

## Promises

- **P1** The game runs.
  FR: Le jeu tourne.
  Test: \`a.spec.ts › Settings › Play: it runs; it ends\`; \`b.rs › it_runs\`
  Decisions: D1
- **P2** It looks good.
  FR: C'est beau.
  By hand: \`docs/manual.md\`

## Out of scope

- **O1** Crashes.
  FR: Les plantages.

## Depends on

\`retroarch\`

## Screens

\`game\`
`;
const DECISIONS = `# Decisions

Words.

## D1 · One · Un

2026-01-01 · Area · replaced by D2

First.

FR: Premier.

## D2 · Two · Deux

2026-01-02 · Area · replaces D1

Second.

FR: Second.
`;
const DEVICES = `| Device | Level | What | FR |
|---|---|---|---|
| Windows PC · PC Windows | guaranteed | All. | Tout. |
`;

const APPS = `# Outside apps

## How a change is noticed

Words.

## \`retroarch\` RetroArch · RetroArch

Its settings.

FR: Ses réglages.

Checked: sample
Test: \`b.rs › it_runs\`

If it changes: nothing starts.
FR: Rien ne démarre.
`;

test("a sheet is read whole", () => {
  const f = readFeature("launching", SHEET);
  assert.deepEqual(f.title, { en: "Launching", fr: "Lancer" });
  assert.deepEqual(f.intro, { en: "One press on Play.", fr: "Un appui." });
  assert.deepEqual(f.promises[0].tests, [
    { file: "a.spec.ts", name: "Settings › Play: it runs; it ends" },
    { file: "b.rs", name: "it_runs" },
  ]);
  assert.deepEqual(f.promises[1].hand, ["docs/manual.md"]);
  assert.deepEqual([f.outside[0].fr, f.depends, f.screens], ["Les plantages.", ["retroarch"], ["game"]]);
});

test("a line that is not understood is refused, not skipped", () => {
  assert.throws(() => readFeature("x", SHEET.replace("  Test:", "  Tests:")), /not understood/);
  assert.throws(() => readFeature("x", SHEET.replace("## Screens", "## Screen")), /unknown heading/);
});

test("decisions and devices", () => {
  const [one, two] = readDecisions(DECISIONS);
  assert.deepEqual([one.replacedBy, two.replaces, two.fr], [["D2"], ["D1"], "Second."]);
  assert.deepEqual(readDevices(DEVICES), [
    { name: { en: "Windows PC", fr: "PC Windows" }, level: "guaranteed", en: "All.", fr: "Tout." },
  ]);
});

const files = {
  "ui/src/views/Game.svelte": "",
  "a.spec.ts": 'test("Settings › Play: it runs; it ends", …)',
  "b.rs": "fn it_runs() {}",
  "docs/manual.md": "",
};
const found = ({ sheet = SHEET, decisions = DECISIONS, views = ["views/Game"], screens, apps = APPS } = {}) =>
  problems(
    {
      features: [readFeature("launching", sheet)],
      decisions: readDecisions(decisions),
      devices: readDevices(DEVICES),
      apps: readApps(apps),
    },
    screens ?? [{ id: "game", shows: "views/Game" }],
    views,
    (f) => files[f] ?? null,
  );

test("outside apps", () => {
  assert.deepEqual(readApps(APPS), [
    {
      id: "retroarch",
      name: { en: "RetroArch", fr: "RetroArch" },
      uses: { en: "Its settings.", fr: "Ses réglages." },
      checked: "sample",
      tests: [{ file: "b.rs", name: "it_runs" }],
      change: { en: "nothing starts.", fr: "Rien ne démarre." },
    },
  ]);
  const good = SHEET.replace("  Decisions: D1", "  Decisions: D2");
  const other = APPS.replace("`retroarch`", "`dolphin`");
  assert.match(found({ sheet: good, apps: other }).join(), /depends on "retroarch", which apps\.md does not have/);
  assert.match(found({ sheet: good, apps: other }).join(), /apps\.md dolphin: no feature sheet depends on it/);
  assert.match(found({ sheet: good, apps: APPS.replace("it_runs", "it_walks") }).join(), /has no test "it_walks"/);
  assert.match(found({ sheet: good, apps: APPS.replace("sample", "never") }).join(), /"never" is not a check/);
});

test("what the check refuses", () => {
  const good = SHEET.replace("  Decisions: D1", "  Decisions: D2");
  assert.deepEqual(found({ sheet: good }), []);
  assert.match(found().join(), /rests on D1, replaced by D2/);
  assert.match(found({ sheet: good, views: ["views/Game", "views/New"] }).join(), /no picture of ui\/src\/views\/New/);
  assert.match(found({ sheet: good.replace("it_runs", "it_walks") }).join(), /b\.rs has no test "it_walks"/);
  assert.match(found({ sheet: good.replace("  By hand: `docs/manual.md`\n", "") }).join(), /neither a test nor/);
  assert.match(found({ sheet: good.replace("  FR: C'est beau.\n", "") }).join(), /P2: has no FR/);
  assert.match(
    found({ sheet: good, decisions: DECISIONS.replace(" · replaces D1", "") }).join(),
    /is replaced by D2, which does not say/,
  );
  assert.match(
    found({
      sheet: good,
      screens: [
        { id: "game", shows: "views/Game" },
        { id: "lost", shows: "views/Game" },
      ],
    }).join(),
    /screen lost: is in no feature sheet/,
  );
});

test("a test is found by its function or its title", () => {
  assert.ok(hasTest("a.rs", "it_runs", "    fn it_runs() {"));
  assert.ok(!hasTest("a.rs", "it_run", "    fn it_runs() {"));
  assert.ok(hasTest("a.ts", "it's here", 'it("it\'s here", () => {})'));
});

test("the views, the setup screens and the dialogs are screens; the pieces of a page are not", () => {
  const dirs = { views: ["Game"], "components/setup": ["Roms"], components: ["TextModal", "Poster", "LaunchError"] };
  assert.deepEqual(
    screenFiles((d) => dirs[d]),
    ["views/Game", "components/setup/Roms", "components/TextModal", "components/LaunchError"],
  );
});

test("two galleries: what is new, gone or changed", () => {
  const shot = (device, screen) => ({ device, screen });
  assert.deepEqual(pair([shot("tv", "a"), shot("tv", "b")], [shot("tv", "b"), shot("tv", "c")]), {
    added: ["tv/c"],
    removed: ["tv/a"],
    both: ["tv/b"],
  });
  const text = summary({ added: ["tv/c"], removed: [], changed: [{ key: "tv/b" }, { key: "phone/b" }], same: 4 });
  assert.match(text, /2 pictures changed, 1 new, 0 gone, 4 identical/);
  assert.match(text, /- `b` — tv, phone/);
  assert.match(summary({ added: [], removed: [], changed: [], same: 3 }), /No screen changed \(3 pictures\)/);
});
