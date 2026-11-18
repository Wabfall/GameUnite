# Menus Reorganisation Implementation Plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every setting exactly one home: a grouped quick menu, a per-game "Quality and image" dialog (quick menu and game-page chip), Settings split into five titled groups with misfiled lines moved, and a settings icon in the top bar.

**Architecture:** Interface only (`ui/`): no `settings.json` key, Rust command or binding changes. The quick menu gets a pure `menuGroups()` in `ui/src/lib/menu.ts`; choice dialogs learn non-focusable heading lines; the per-game quality dialog moves to a new `ui/src/lib/gamequality.ts`; Settings sections are declared by `SECTION_GROUPS` in `ui/src/lib/settings/items.ts` and their lines are rebuilt in `ui/src/lib/settings/sections.ts`.

**Tech Stack:** Svelte 5, TypeScript, Vitest (`npm --prefix ui test`), Playwright e2e (`npm run e2e`).

**Spec:** `docs/superpowers/specs/2026-11-14-menus-reorganisation-design.md`. **Branch:** `menus-reorg` (worktree `../GameUnite-menus`).

---

## File map

| File | Change |
|---|---|
| `ui/src/lib/launch.ts` | `ChoiceOption.heading` |
| `ui/src/components/ChoiceModal.svelte` | renders heading lines |
| `ui/src/lib/menu.ts` (+ `menu.test.ts`) | `menuGroups()`, entries moved/removed, `game_quality` |
| `ui/src/lib/gamequality.ts` (new, + `gamequality.test.ts`) | quality lines and dialog of one game |
| `ui/src/lib/quickmenu.ts` (`quickmenu.test.ts` deleted) | headings, uses `gamequality.ts` |
| `ui/src/views/Game.svelte` | Quality chip |
| `ui/src/lib/settings/items.ts` | `SECTION_GROUPS`, new section ids |
| `ui/src/lib/settings/sections.ts` (+ `sections.test.ts`) | lines moved, new builders `startup`, `gamepads`, `host` |
| `ui/src/views/Settings.svelte`, `ui/src/views/Players.svelte` | group headings, breadcrumb |
| `ui/src/lib/ui.svelte.ts` | default section |
| `ui/src/components/TopBar.svelte`, `ui/src/lib/icons.ts` | settings icon |
| `ui/src/styles/salon.css` | `.opt-head`, `.set-group`, denser nav, `.top-set` |
| `ui/src/lib/i18n/fr.json`, `en.json` | new and changed labels |
| `e2e/tests/*.spec.ts`, `e2e/tests/theme-look.spec.ts-snapshots/` | updated tests, regenerated baselines |
| `docs/design.md` | §11 and the quick-menu lines |

Commands are run from the worktree root `C:\Users\Wabfall\Documents\Git\GameUnite-menus` in Git Bash. Once: `npm ci && npm ci --prefix ui`.

---

### Task 1: Heading lines in choice dialogs

**Files:**
- Modify: `ui/src/lib/launch.ts:38`
- Modify: `ui/src/components/ChoiceModal.svelte`
- Modify: `ui/src/styles/salon.css` (after line 257, the `.opt.f small` rule)

There is no component test harness in `ui/`; this is covered by the e2e test of Task 3.

- [x] **Step 1: Add the field**

In `ui/src/lib/launch.ts` replace line 38 with:

```ts
/** One line of a choice dialog. `heading`: a title line between groups, never focused nor picked. */
export type ChoiceOption = { id: string; label: string; detail?: string; image?: string; disabled?: boolean; on?: boolean; heading?: boolean };
```

- [x] **Step 2: Render it**

In `ui/src/components/ChoiceModal.svelte` replace the `{#each}` block with:

```svelte
    {#each m.options as o (o.id)}
      {#if o.heading}
        <div class="opt-head">{o.label}</div>
      {:else if o.disabled}
        <div class="opt off"><span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}</div>
      {:else}
        <button class="fx opt" class:on={o.on} data-opt={o.id} tabindex="-1" onclick={() => m.pick(o.id)}>{#if o.image}<img class="opt-img" src={o.image} alt="" />{/if}<span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}
        </button>
      {/if}
    {/each}
```

- [x] **Step 3: Style it**

In `ui/src/styles/salon.css`, after the `.opt.f small` rule, add:

```css
.opt-head { padding: 10px 16px 0; color: var(--fg-faint); font-size: calc(12px * var(--fs)); font-weight: 700; letter-spacing: .08em; text-transform: uppercase; }
.opt-head:first-child { padding-top: 0; }
```

- [x] **Step 4: Check types**

Run: `npm --prefix ui run check`
Expected: `svelte-check found 0 errors`.

- [x] **Step 5: Commit**

```bash
git add ui/src/lib/launch.ts ui/src/components/ChoiceModal.svelte ui/src/styles/salon.css
git commit -m "feat(ui): heading lines in choice dialogs"
```

---

### Task 2: Quick menu in groups

**Files:**
- Modify: `ui/src/lib/menu.ts`
- Test: `ui/src/lib/menu.test.ts` (rewritten)

- [x] **Step 1: Write the failing tests**

Replace `ui/src/lib/menu.test.ts` with:

```ts
import { describe, expect, it } from "vitest";
import { menuEntries, menuGroups, type MenuCtx } from "./menu";

const base: MenuCtx = { mode: "full", collectionsTab: false, showHidden: false };
const APP = ["settings", "screensaver", "mode", "quit"];

describe("quick menu", () => {
  it("a game in a system list, Full mode: grouped, GameUnite last", () => {
    const groups = menuGroups({
      ...base,
      game: { id: 1, name: "Zelda", collections: 2, quality: true },
      system: { id: "snes", name: "Super Nintendo" },
      list: { sort: "name" },
    });
    expect(groups.map((g) => g.id)).toEqual(["top", "list", "game", "system", "app"]);
    expect(groups.find((g) => g.id === "game")?.entries).toEqual([
      "add_to_collection", "emulator", "game_quality", "edit", "scrape_game", "hide_game",
    ]);
    expect(groups.at(-1)?.entries).toEqual(APP);
  });

  it("no entry has two homes: scraper, hidden games and code are gone", () => {
    const e = menuEntries({ ...base, game: { id: 1, name: "Zelda", collections: 0, quality: true }, list: { sort: "name" } });
    for (const gone of ["scraper", "show_hidden_games", "hide_hidden_games", "code"]) expect(e).not.toContain(gone);
    expect(new Set(e).size).toBe(e.length);
  });

  it("a game running: closing it comes first, in every mode", () => {
    expect(menuEntries({ ...base, playing: "Zelda" })[0]).toBe("stop_game");
    expect(menuEntries({ ...base, mode: "kid", playing: "Zelda" })[0]).toBe("stop_game");
    expect(menuEntries(base)).not.toContain("stop_game");
  });

  it("a PC game: excluded last in its group, no quality", () => {
    const g = menuGroups({ ...base, game: { id: 1, name: "Hades", collections: 0, pc: "steam:1145360" } }).find((x) => x.id === "game");
    expect(g?.entries).toEqual(["add_to_collection", "emulator", "edit", "scrape_game", "hide_game", "exclude_pc"]);
    expect(menuEntries({ ...base, mode: "kiosk", game: { id: 1, name: "Hades", collections: 0, pc: "steam:1" } })).not.toContain("exclude_pc");
  });

  it("a game on its custom collection's page can leave it", () => {
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 1 },
      inCollection: { id: 3, name: "RPG" },
      list: { sort: "position" },
    });
    expect(e.slice(e.indexOf("add_to_collection"), e.indexOf("add_to_collection") + 2)).toEqual(["add_to_collection", "remove_from_collection"]);
  });

  it("a hidden game can be shown again", () => {
    expect(menuEntries({ ...base, game: { id: 1, name: "Zelda", collections: 0, hidden: true } })).toContain("unhide_game");
  });

  it("collections: their own group", () => {
    expect(menuGroups({ ...base, collection: { id: 1, kind: "auto", hidden: false }, collectionsTab: true })).toEqual([
      { id: "top", entries: ["surprise"] },
      { id: "collection", entries: ["group", "hide", "show_hidden"] },
      { id: "app", entries: APP },
    ]);
    expect(
      menuGroups({ ...base, collection: { id: 2, kind: "custom", hidden: true }, collectionsTab: true, showHidden: true }).find((g) => g.id === "collection")?.entries,
    ).toEqual(["rename", "delete", "move_up", "move_down", "group", "unhide", "hide_hidden"]);
  });

  it("Kiosk and Kid modes keep only what changes nothing", () => {
    for (const mode of ["kid", "kiosk"] as const) {
      expect(
        menuEntries({
          ...base,
          mode,
          game: { id: 1, name: "Zelda", collections: 0, quality: true },
          system: { id: "snes", name: "Super Nintendo" },
          collection: { id: 2, kind: "custom", hidden: false },
          list: { sort: "name" },
          collectionsTab: true,
        }),
      ).toEqual(["surprise", "filter", "letter", "screensaver", "mode", "quit"]);
    }
  });
});
```

- [x] **Step 2: Run them and see them fail**

Run: `npm --prefix ui test -- menu.test`
Expected: FAIL, `menuGroups` is not exported.

- [x] **Step 3: Implement**

In `ui/src/lib/menu.ts`:
- In `MenuAction`, remove `"scraper"`, `"show_hidden_games"`, `"hide_hidden_games"` and `"code"`, and add `"game_quality"` after `"emulator"`.
- In `MenuCtx`, remove `showHiddenGames` and `hasCode`, and add `quality?: boolean` to `game`, with the doc comment `/** The game has quality settings (not a PC game). */`.
- Replace `menuEntries` with:

```ts
export type MenuGroupId = "top" | "list" | "game" | "system" | "collection" | "app";
/** Entries under one heading of the quick menu (`top` has none). */
export type MenuGroup = { id: MenuGroupId; entries: MenuAction[] };

/** The quick menu: what has the focus first, GameUnite's own entries last; Kiosk and Kid
 * modes keep only those that change nothing (spec §8). Empty groups are dropped. */
export function menuGroups(c: MenuCtx): MenuGroup[] {
  const full = c.mode === "full";
  const groups: MenuGroup[] = [
    { id: "top", entries: c.playing ? ["stop_game", "surprise"] : ["surprise"] },
    { id: "list", entries: c.list ? ["filter", "letter"] : [] },
  ];
  if (full && c.game) {
    const g: MenuAction[] = ["add_to_collection"];
    if (c.inCollection) g.push("remove_from_collection");
    g.push("emulator");
    if (c.game.quality) g.push("game_quality");
    g.push("edit", "scrape_game", c.game.hidden ? "unhide_game" : "hide_game");
    if (c.game.pc) g.push("exclude_pc");
    groups.push({ id: "game", entries: g });
  }
  if (full && c.system) groups.push({ id: "system", entries: ["scrape_system"] });
  if (full && (c.collection || c.collectionsTab)) {
    const col: MenuAction[] = [];
    if (c.collection) {
      if (c.collection.kind !== "auto") col.push("rename", "delete", "move_up", "move_down");
      col.push("group", c.collection.hidden ? "unhide" : "hide");
    }
    if (c.collectionsTab) col.push(c.showHidden ? "hide_hidden" : "show_hidden");
    groups.push({ id: "collection", entries: col });
  }
  groups.push({ id: "app", entries: full ? ["settings", "screensaver", "mode", "quit"] : ["screensaver", "mode", "quit"] });
  return groups.filter((g) => g.entries.length);
}

/** The entries in order, without the groups. */
export function menuEntries(c: MenuCtx): MenuAction[] {
  return menuGroups(c).flatMap((g) => g.entries);
}
```

- [x] **Step 4: Run them and see them pass**

Run: `npm --prefix ui test -- menu.test`
Expected: PASS (8 tests). `npm --prefix ui run check` now fails in `quickmenu.ts`; Task 3 fixes it. Do not commit an unbuildable state: go on to Task 3 and commit both together.

---

### Task 3: The game quality dialog, and the grouped quick menu

**Files:**
- Create: `ui/src/lib/gamequality.ts`
- Test: `ui/src/lib/gamequality.test.ts` (new); delete `ui/src/lib/quickmenu.test.ts`
- Modify: `ui/src/lib/quickmenu.ts`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`
- Test: `e2e/tests/more.spec.ts` (new test in `describe("lists")`)

- [x] **Step 1: Add the labels**

Add to `ui/src/lib/i18n/fr.json`, next to the other `menu.` keys:

```json
  "menu.group.list": "Cette liste",
  "menu.group.game": "Ce jeu",
  "menu.group.system": "Cette console",
  "menu.group.collection": "Collections",
  "menu.group.app": "GameUnite",
  "menu.game_quality": "Qualité et image…",
  "quality.title": "Qualité : {name}",
  "quality.default": "{value} (par défaut)",
  "quality.widescreen.default_choice": "Par défaut ({value})",
  "game.quality": "Qualité : {value}",
```

Add the same keys to `ui/src/lib/i18n/en.json`:

```json
  "menu.group.list": "This list",
  "menu.group.game": "This game",
  "menu.group.system": "This system",
  "menu.group.collection": "Collections",
  "menu.group.app": "GameUnite",
  "menu.game_quality": "Quality and image…",
  "quality.title": "Quality: {name}",
  "quality.default": "{value} (default)",
  "quality.widescreen.default_choice": "Default ({value})",
  "game.quality": "Quality: {value}",
```

Then remove the keys that lose their last user. First check each with `grep -rn "<key>" ui/src --include=*.ts --include=*.svelte`, and remove it from both files only when the grep finds no use outside `i18n/`: `menu.scraper`, `menu.show_hidden_games`, `menu.hide_hidden_games`.

- [x] **Step 2: Write the failing unit tests**

Create `ui/src/lib/gamequality.test.ts`:

```ts
import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { biasLabel, qualityEntries } from "./gamequality";

describe("a game's quality lines", () => {
  beforeEach(() => setLanguage("en"));

  it("shows widescreen and 60 fps only when a patch exists", () => {
    const e = qualityEntries({ bias: 0, widescreen: null, fps60: false }, { widescreen: true, fps60: false }, true);
    expect(e.map((x) => x.id)).toEqual(["quality", "widescreen"]);
    const f = qualityEntries({ bias: 1, widescreen: null, fps60: true }, { widescreen: false, fps60: true }, true);
    expect(f.map((x) => x.id)).toEqual(["quality", "fps60"]);
  });

  it("says when a line follows the default", () => {
    const [q, ws] = qualityEntries({ bias: 0, widescreen: null, fps60: false }, { widescreen: true, fps60: false }, false);
    expect(q.value).toBe("Automatic (default)");
    expect(ws.value).toBe("Off (default)");
    const [p, on] = qualityEntries({ bias: 1, widescreen: true, fps60: false }, { widescreen: true, fps60: false }, false);
    expect(p.value).toBe("Prettier");
    expect(on.value).toBe("On");
  });

  it("names the bias for the game page chip", () => {
    expect([-1, 0, 1].map(biasLabel)).toEqual(["Smoother", "Automatic", "Prettier"]);
  });
});
```

- [x] **Step 3: Run it and see it fail**

Run: `npm --prefix ui test -- gamequality`
Expected: FAIL, cannot resolve `./gamequality`.

- [x] **Step 4: Write the module**

Create `ui/src/lib/gamequality.ts`:

```ts
import { api } from "./api";
import type { GameQuality } from "./bindings/GameQuality";
import type { GameQualityOptions } from "./bindings/GameQualityOptions";
import { t } from "./i18n";
import { ui } from "./ui.svelte";

export type QualityLine = "quality" | "widescreen" | "fps60";
export type QualityEntry = { id: QualityLine; label: string; value: string };

const onOff = (v: boolean) => t(v ? "common.on" : "common.off");

/** Smoother / Automatic / Prettier. */
export function biasLabel(bias: number): string {
  return t(bias > 0 ? "quality.prettier" : bias < 0 ? "quality.smoother" : "quality.auto");
}

/** Lines of a game's quality dialog. `widescreenDefault` is Settings › Default quality › Widescreen,
 * which a game without its own choice (`null`) follows. */
export function qualityEntries(q: GameQuality, has: GameQualityOptions, widescreenDefault: boolean): QualityEntry[] {
  const def = (value: string) => t("quality.default", { value });
  const out: QualityEntry[] = [
    { id: "quality", label: t("quality.game"), value: q.bias === 0 ? def(biasLabel(0)) : biasLabel(q.bias) },
  ];
  if (has.widescreen) {
    out.push({
      id: "widescreen",
      label: t("quality.widescreen"),
      value: q.widescreen === null ? def(onOff(widescreenDefault)) : onOff(q.widescreen),
    });
  }
  if (has.fps60) out.push({ id: "fps60", label: t("quality.fps60"), value: onOff(q.fps60) });
  return out;
}

/** The dialog "Quality: <game>" (quick menu and game page). It opens again on the changed line;
 * `after` runs after each saved change (the game page refreshes its chip). */
export async function openGameQuality(id: number, name: string, after?: () => void | Promise<void>, keep?: QualityLine): Promise<void> {
  let q: GameQuality;
  let has: GameQualityOptions;
  try {
    [q, has] = await Promise.all([api.gameQuality(id), api.gameQualityOptions(id)]);
  } catch (e) {
    ui.notify(ui.errorText(e));
    return;
  }
  const wsDefault = !!ui.settings?.quality.widescreen;
  const save = async (next: GameQuality, line: QualityLine) => {
    try {
      await api.setGameQuality(id, next);
      ui.edited(id);
      await after?.();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
    await openGameQuality(id, name, after, line);
  };
  await ui.openModal({
    kind: "choice",
    title: t("quality.title", { name }),
    keep,
    options: qualityEntries(q, has, wsDefault).map((e) => ({ id: e.id, label: e.label, detail: e.value })),
    pick: async (line) => {
      if (line === "quality") {
        await ui.openModal({
          kind: "choice",
          title: t("quality.game"),
          options: [-1, 0, 1].map((b) => ({ id: String(b), label: biasLabel(b), on: q.bias === b })),
          pick: (v) => save({ ...q, bias: Number(v) }, "quality"),
        });
      } else if (line === "widescreen") {
        const choices: [string, boolean | null, string][] = [
          ["default", null, t("quality.widescreen.default_choice", { value: onOff(wsDefault) })],
          ["on", true, onOff(true)],
          ["off", false, onOff(false)],
        ];
        await ui.openModal({
          kind: "choice",
          title: t("quality.widescreen"),
          options: choices.map(([cid, v, label]) => ({ id: cid, label, on: q.widescreen === v })),
          pick: (cid) => save({ ...q, widescreen: choices.find((c) => c[0] === cid)?.[1] ?? null }, "widescreen"),
        });
      } else if (line === "fps60") {
        if (!q.fps60 && !(await ui.confirm(t("quality.fps60.warning"), t("quality.fps60")))) {
          await openGameQuality(id, name, after, "fps60");
          return;
        }
        await save({ ...q, fps60: !q.fps60 }, "fps60");
      }
    },
  });
}
```

Check before going on: `ui.settings?.quality.widescreen` must type-check against `ui/src/lib/bindings/QualitySettings.ts`. It does if `QualitySettings` has `widescreen: boolean`, the path that Settings › Quality already writes (`quality.widescreen`). If the field has another name, use that name and say so in the PR.

- [x] **Step 5: Run the unit tests**

Run: `npm --prefix ui test -- gamequality`
Expected: PASS (3 tests).

- [x] **Step 6: Wire the quick menu**

In `ui/src/lib/quickmenu.ts`:
1. Delete `QualityEntry`, `qualityEntries` and `runQuality`, and delete the `GameQuality` and `GameQualityOptions` imports.
2. Change the menu import to `import { menuGroups, type MenuAction, type MenuCtx } from "./menu";` and add `import { openGameQuality } from "./gamequality";`.
3. In `openQuickMenu`:
   - Drop `api.modeState()` from the `Promise.all` and drop the `mode` variable. The array becomes `[cols, gameDetail, systems]`.
   - Delete the `gq`/`gqo` block.
   - In `ctx.game`, add `quality: !isPc`.
   - Remove `showHiddenGames` and `hasCode` from `ctx`.
4. Replace the building of `options` and the `ui.openModal` call with:

```ts
  const options: ChoiceOption[] = menuGroups(ctx).flatMap((g) => [
    ...(g.id === "top" ? [] : [{ id: `h:${g.id}`, label: t(`menu.group.${g.id}`), heading: true }]),
    ...g.entries.map((id) => ({ id, label: label(id, ctx), detail: hint(id, ctx) })),
  ]);
  await ui.openModal({
    kind: "choice",
    title,
    options,
    pick: (id) => run(id as MenuAction, ctx, ctl, collection),
  });
```

5. In `label()`, delete the `if (id === "code")` line.
6. In `run()`:
   - Delete the cases `scraper`, `show_hidden_games`/`hide_hidden_games` and `code`.
   - After the `emulator` case, add:

```ts
    case "game_quality":
      if (c.game) await openGameQuality(c.game.id, c.game.name);
      return;
```

Then delete the old test file: `git rm ui/src/lib/quickmenu.test.ts`.

- [x] **Step 7: Type check and unit tests**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: 0 errors. Every test passes.

- [x] **Step 8: e2e test of the grouped menu and the dialog**

In `e2e/tests/more.spec.ts`, inside `test.describe("lists", …)`, add:

```ts
  test("quick menu on a game: headings, GameUnite last, quality dialog", async ({ gu }) => {
    await systemPage(gu, "snes");
    await gu.nav("menu");
    await expect(gu.modal.locator(".opt-head")).toHaveText(["Cette liste", "Ce jeu", "Cette console", "GameUnite"]);
    await expect(gu.modal.locator("button.opt").last()).toHaveText("Quitter GameUnite");
    await expect(gu.modal).not.toContainText("Scraper…");
    await gu.pick("Qualité et image…");
    await expect(gu.modal.locator("h2")).toContainText("Qualité :");
    await expect(gu.modal.locator('[data-opt="quality"]')).toContainText("Automatique (par défaut)");
    await gu.pick(/^Qualité/);
    await gu.pick("Plus beau");
    await expect(gu.modal.locator('[data-opt="quality"]')).toContainText("Plus beau");
    const id = Number(await gu.view.locator(".grid .fx").first().getAttribute("data-g"));
    expect((await gu.invoke<{ bias: number }>("game_quality", { id })).bias).toBe(1);
  });
```

Before running, confirm that grid tiles carry `data-g`: `grep -n "data-g=" ui/src/components/Poster.svelte`. If they do not, read the id from the game page after `gu.nav("accept")`, with `gu.view.locator("[data-gpage]").getAttribute("data-g")` as in the multi-disc test, and say so in the PR.

Run: `npm run e2e:build && npm run e2e -- --grep "quick menu on a game"`
Expected: PASS.

- [x] **Step 9: Commit**

```bash
git add ui/src/lib/menu.ts ui/src/lib/menu.test.ts ui/src/lib/gamequality.ts ui/src/lib/gamequality.test.ts ui/src/lib/quickmenu.ts ui/src/lib/i18n e2e/tests/more.spec.ts
git commit -m "feat(ui): grouped quick menu and a per-game quality dialog"
```

---

### Task 4: Quality chip on the game page

**Files:**
- Modify: `ui/src/views/Game.svelte`
- Test: `e2e/tests/launch.spec.ts` (new test in the describe that holds "choosing a game's emulator")

- [x] **Step 1: Write the failing e2e test**

Add next to "choosing a game's emulator…" in `e2e/tests/launch.spec.ts`:

```ts
  test("the Quality chip opens the game's quality dialog and follows it", async ({ gu }) => {
    await gu.nav("accept");
    const chip = gu.view.locator('[data-act="quality"]');
    await expect(chip).toContainText("Qualité : Automatique");
    await chip.click();
    await gu.pick(/^Qualité/);
    await gu.pick("Plus fluide");
    await gu.closeModals();
    await expect(chip).toContainText("Qualité : Plus fluide");
  });
```

- [x] **Step 2: Run it and see it fail**

Run: `npm run e2e:build && npm run e2e -- --grep "Quality chip"`
Expected: FAIL, no `[data-act="quality"]`.

- [x] **Step 3: Implement**

In `ui/src/views/Game.svelte`:
- Add the imports `import type { GameQuality } from "../lib/bindings/GameQuality";` and `import { biasLabel, openGameQuality } from "../lib/gamequality";`.
- Add the state `let gq = $state<GameQuality | null>(null);`.
- In `load()`, after the `[choice, discs, resume] = …` line, add:

```ts
      gq = d && d.summary.systemId !== "pcgames" ? await api.gameQuality(id).catch(() => null) : null;
```

Then, after the `{#if discs.length}…{/if}` block in the actions, add:

```svelte
            {#if gq && ui.mode === "full"}
              <button class="fx chipb" data-act="quality" tabindex="-1" onclick={() => openGameQuality(g.id, g.name, async () => { gq = await api.gameQuality(g.id).catch(() => gq); })}>
                {t("game.quality", { value: biasLabel(gq.bias) })}
              </button>
            {/if}
```

- [x] **Step 4: Run it and see it pass**

Run: `npm --prefix ui run check && npm run e2e:build && npm run e2e -- --grep "Quality chip"`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add ui/src/views/Game.svelte e2e/tests/launch.spec.ts
git commit -m "feat(ui): Quality chip on the game page"
```

---

### Task 5: Settings in five titled groups

**Files:**
- Modify: `ui/src/lib/settings/items.ts:4-6`
- Modify: `ui/src/lib/settings/sections.ts` (the `BUILDERS` map only, in this task)
- Modify: `ui/src/views/Settings.svelte`, `ui/src/lib/ui.svelte.ts:159`, `ui/src/styles/salon.css`
- Modify: `ui/src/lib/i18n/fr.json`, `en.json`
- Test: `ui/src/lib/settings/sections.test.ts`

- [x] **Step 1: Write the failing test**

Add to `ui/src/lib/settings/sections.test.ts`, inside `describe("settings sections")`, and import `SECTIONS, SECTION_GROUPS` from `./items`:

```ts
  it("five groups, games first, every section listed once", () => {
    expect(SECTION_GROUPS.map((g) => g.id)).toEqual(["games", "library", "interface", "family", "system"]);
    expect(SECTIONS).toEqual([
      "emulators", "quality", "gamepads", "launch", "cheevos",
      "library", "stores", "scraper",
      "interface", "theme", "home", "controls", "saver",
      "parental",
      "startup", "remote", "host", "events", "setup", "about",
    ]);
    expect(new Set(SECTIONS).size).toBe(SECTIONS.length);
  });
```

- [x] **Step 2: Run it and see it fail**

Run: `npm --prefix ui test -- sections.test`
Expected: FAIL, `SECTION_GROUPS` is not exported.

- [x] **Step 3: Declare the groups**

In `ui/src/lib/settings/items.ts`, replace lines 4-6 with:

```ts
/** Sections of the settings screen in titled groups (spec 2026-11-14 §3.3): each setting has one home. */
export const SECTION_GROUPS = [
  { id: "games", sections: ["emulators", "quality", "gamepads", "launch", "cheevos"] },
  { id: "library", sections: ["library", "stores", "scraper"] },
  { id: "interface", sections: ["interface", "theme", "home", "controls", "saver"] },
  { id: "family", sections: ["parental"] },
  { id: "system", sections: ["startup", "remote", "host", "events", "setup", "about"] },
] as const;
export type SectionId = (typeof SECTION_GROUPS)[number]["sections"][number];
/** The sections in order (LB / RB walk through them). */
export const SECTIONS: readonly SectionId[] = SECTION_GROUPS.flatMap((g) => g.sections);
```

In `ui/src/lib/settings/sections.ts`, at the end of `BUILDERS`, add `gamepads: () => [], startup: () => [], host: () => [],` with the comment `// filled by tasks 6 and 8`, so that the screen keeps working between commits.

In `ui/src/lib/ui.svelte.ts`, line 159 becomes `settingsSection = $state<SectionId>(SECTIONS[0]);`.

- [x] **Step 4: Draw the headings**

In `ui/src/views/Settings.svelte`, change the import to `import { SECTION_GROUPS, type SectionId } from "../lib/settings/items";` and replace the `<nav class="set-nav">…</nav>` content with:

```svelte
      <nav class="set-nav">
        {#each SECTION_GROUPS as g (g.id)}
          <div class="set-group">{t(`settings.group.${g.id}`)}</div>
          {#each g.sections as s (s)}
            <button
              class="fx set-sec"
              class:on={ui.settingsSection === s}
              data-sec={s}
              tabindex="-1"
              onclick={() => (ui.settingsSection = s)}>{t(`settings.sec.${s}`)}</button
            >
          {/each}
        {/each}
      </nav>
```

In `ui/src/styles/salon.css`, after the `.set-sec.on` rule (line 351), add:

```css
.set-group { padding: 14px 16px 2px; color: var(--fg-faint); font-size: calc(12px * var(--fs)); font-weight: 700; letter-spacing: .08em; text-transform: uppercase; }
.set-group:first-child { padding-top: 0; }
.set-nav .set-sec { padding-top: 8px; padding-bottom: 8px; }
```

In the `@media (max-width: 760px)` rule (line 365), append `.set-group { width: 100%; }` inside the braces.

- [x] **Step 5: Labels**

`fr.json`: add these keys and change these values.

```json
  "settings.group.games": "Jeux et émulation",
  "settings.group.library": "Bibliothèque",
  "settings.group.interface": "Interface",
  "settings.group.family": "Famille",
  "settings.group.system": "Système",
  "settings.sec.gamepads": "Manettes en jeu",
  "settings.sec.startup": "Démarrage",
  "settings.sec.host": "Partager ce PC",
```

Changed values: `settings.sec.quality` "Qualité par défaut", `settings.sec.library` "Dossiers et consoles", `settings.sec.stores` "Jeux PC", `settings.sec.interface` "Langue et sons", `settings.sec.controls` "Navigation", `settings.sec.remote` "Jouer sur un autre PC", `settings.sec.setup` "Assistant de démarrage".

`en.json`: add the same keys, with the values "Games and emulation", "Library", "Interface", "Family", "System", "In-game controllers", "Startup", "Share this PC".

Changed values: `settings.sec.quality` "Default quality", `settings.sec.library` "Folders and systems", `settings.sec.stores` "PC games", `settings.sec.interface` "Language and sounds", `settings.sec.controls` "Navigation", `settings.sec.remote` "Play on another PC", `settings.sec.setup` "Setup assistant".

- [x] **Step 6: Run the tests**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: 0 errors; all tests pass (the i18n test checks that French and English have the same keys).

- [x] **Step 7: Commit**

```bash
git add ui/src/lib/settings ui/src/views/Settings.svelte ui/src/lib/ui.svelte.ts ui/src/styles/salon.css ui/src/lib/i18n
git commit -m "feat(ui): settings sections in five titled groups"
```

---

### Task 6: Move misfiled lines (one home each)

**Files:**
- Modify: `ui/src/lib/settings/sections.ts` (`interfaceItems`, `launchItems`, `emulatorsItems`, `libraryItems`, `controlsItems`, new `startupItems` and `gamepadsItems`, `BUILDERS`)
- Modify: `ui/src/views/Players.svelte` (breadcrumb)
- Test: `ui/src/lib/settings/sections.test.ts`

- [x] **Step 1: Write the failing tests**

In `ui/src/lib/settings/sections.test.ts`:

1. In the "Interface…" test, change the expected ids to `["language", "sep2", "previews", "previewDelay", "previewSound", "sep3", "uiSounds", "uiSoundVolume"]`.
2. In the "Controls…" test, change the expected ids to `["glyphs", "confirmEast", "sep1", "pad:xbox", "pad:playstation", "pad:nintendo", "pad:generic", "keyboard"]`.
3. In "Launching, Library, Events and About…", replace `expect(ids("launch")).toContain("writeBack");` with:

```ts
    expect(ids("launch")).not.toContain("writeBack");
    expect(ids("launch")).not.toContain("exitCombo");
    expect(ids("launch")).not.toContain("emulators");
    expect(ids("library")).toContain("writeBack");
```

4. Add:

```ts
  it("Startup, In-game controllers and Emulators hold what moved there", () => {
    const s = { ...settings, input: { glyphs: "auto", exitButtons: ["select", "start"] }, launch: { exitCombo: true } } as unknown as Settings;
    expect(sectionItems("startup", s, emptyContext(), noActions).map((i) => i.id)).toEqual(["startFullscreen", "startWithWindows", "addToSteam"]);
    expect(sectionItems("gamepads", s, emptyContext(), noActions).map((i) => i.id)).toEqual(["players", "sep1", "exitCombo", "exitButtons"]);
    expect(sectionItems("emulators", s, emptyContext(), noActions).map((i) => i.id)).toEqual(["list", "perSystem", "bios"]);
  });

  it("no setting and no action has two homes", () => {
    const seen = new Map<string, string>();
    for (const sec of SECTIONS) {
      for (const it of sectionItems(sec, every, everyCtx, noActions)) {
        if (it.kind === "sep" || it.kind === "info") continue;
        const key = it.kind === "action" ? `action:${it.label}` : `path:${it.path}`;
        const other = seen.get(key);
        if (other && other !== sec) throw new Error(`${key} is in ${other} and ${sec}`);
        seen.set(key, sec);
      }
    }
  });
```

5. At the top of the file, after `settings`, add a fixture that every builder accepts:

```ts
/** Every settings group a builder reads. */
const every = {
  ...settings,
  input: { nintendoConfirmEast: true, glyphs: "auto", profiles: {}, keyboard: {}, exitButtons: ["select", "start"] },
  launch: { emulatorWindow: "fullscreen", exitCombo: true, killAfterS: 6, pcKillAfterS: 12, selfExitEmulators: [], pauseInterface: true, minimizeOnLaunch: false, returnToFront: true, trackPlaytime: true, emulatorLogs: {} },
  esde: { writeBack: true },
  esdeDataDir: null,
  esdeInstallDir: null,
  romDir: null,
  pcGames: { steam: true, epic: true, ubisoft: true, gog: true, ea: true, battlenet: true, xbox: true, showOwned: true, steamId: null, exclude: [], hideEsdeDuplicates: true, pauseWhilePlaying: true },
  library: { purgeMissingAfterDays: 30, hiddenSystems: [], systemOrder: [], showHiddenGames: false },
  kid: { maxAge: null, collections: [] },
  events: { timeoutS: 10 },
  updates: { enabled: false, endpoint: "" },
  display: { theme: "salon", density: "auto", textScale: 100, overscan: 0 },
  quality: { forcedTier: null, widescreen: true },
  cheevos: { hardcore: false },
  scraper: { sources: [], regions: [], languages: [], media: [], fields: [], overwrite: false, duringGame: false, retryDays: 30 },
  remote: { prefer: "local", passResolution: true, hostEnabled: true, hostName: null, sharedSystems: [], port: 47990 },
} as unknown as Settings;
const everyCtx: SectionCtx = { ...emptyContext(), about: { version: "0.1.0", configDir: "C:\\cfg", logDir: "C:\\logs", portable: false, updatesReady: false } };
```

Import `SECTIONS` from `./items`. If a builder throws on this fixture, add the missing field to `every`, after reading the builder; do not change the builder.

- [x] **Step 2: Run them and see them fail**

Run: `npm --prefix ui test -- sections.test`
Expected: FAIL: Interface still has `mode`; "no two homes" reports `action:Mode` in interface and parental.

- [x] **Step 3: Implement**

In `ui/src/lib/settings/sections.ts`:

1. **`interfaceItems`**: delete the `mode` and `code` actions, the `sep1` separator, `startFullscreen`, `startWithWindows`, `addToSteam` and the Android `homeApp` spread. The function returns `language`, `{ kind: "sep", id: "sep2" }` and the existing preview and sound lines. Its `s`, `c` and `a` parameters become `_s`, `_c` and `_a` (none is used any more).
2. **New `startupItems`**, right after `interfaceItems`:

```ts
function startupItems(_s: Settings, _c: SectionCtx, a: Actions): Item[] {
  return [
    toggle("startFullscreen", t("set.startFullscreen"), "interface.startFullscreen"),
    toggle("startWithWindows", t("set.startWithWindows"), "interface.startWithWindows", "canAutostart"),
    { kind: "action", id: "addToSteam", label: t("set.addToSteam"), needs: "canAddToSteam", run: a.addToSteam },
    ...(ui.capabilities?.platform === "android"
      ? [{ kind: "action" as const, id: "homeApp", label: t("set.homeApp"), run: a.setHomeApp }]
      : []),
  ];
}
```

3. **`launchItems`**: delete `exitCombo`, `writeBack`, the `sep2` separator and the `emulators` action. Its `c` parameter becomes `_c`.
4. **`emulatorsItems`** becomes:

```ts
function emulatorsItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    { kind: "action", id: "list", label: t("set.emulators.open"), needs: "canConfigureEmulators", run: a.openEmulators },
    {
      kind: "action",
      id: "perSystem",
      label: t("set.emulators"),
      value: plural("meta.systems", c.systems.filter((x) => !x.hidden).length),
      run: () => a.systemEmulators(c.systems),
    },
    { kind: "action", id: "bios", label: t("set.emulators.bios"), needs: "canConfigureEmulators", run: a.openSystemFiles },
  ];
}
```

5. **`libraryItems`**: after the `importFrontend` line, add `toggle("writeBack", t("set.writeBack"), "esde.writeBack"),`.
6. **`controlsItems`**: delete `sep2`, `exitCombo`, `exitButtons`, `sep3` and `players`. Delete the now-unused `labels` constant. Its `a` stays and `c` stays.
7. **New `gamepadsItems`**, right after `controlsItems`:

```ts
function gamepadsItems(s: Settings, _c: SectionCtx, a: Actions): Item[] {
  const labels = labelsFor(s, "xbox");
  return [
    { kind: "action", id: "players", label: t("set.controls.players"), run: a.openPlayers },
    { kind: "sep", id: "sep1" },
    toggle("exitCombo", t("set.exitCombo"), "launch.exitCombo", "hasExitCombo"),
    {
      kind: "action",
      id: "exitButtons",
      needs: "hasExitCombo",
      label: t("set.exitButtons"),
      value: t("set.exitButtons.value", {
        a: buttonLabel(labels, s.input.exitButtons[0] as Btn),
        b: buttonLabel(labels, s.input.exitButtons[1] as Btn),
      }),
      run: () => a.pickExitButtons(labels, REMAP_BUTTONS),
    },
  ];
}
```

8. In `BUILDERS`, replace the placeholders from Task 5 with `gamepads: gamepadsItems, startup: startupItems,`. Keep `host: () => []` until Task 8.

In `ui/src/views/Players.svelte`, replace `t("settings.sec.controls")` with `t("settings.sec.gamepads")`.

- [x] **Step 4: Run them and see them pass**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: 0 errors; all pass. If "no two homes" still fails, the error names the duplicate. Remove it from the section the spec does not list as its home (spec §3.3).

- [x] **Step 5: Commit**

```bash
git add ui/src/lib/settings ui/src/views/Players.svelte
git commit -m "feat(ui): each setting in one section (startup, in-game controllers, emulators)"
```

---

### Task 7: PC games section in order, and texts pointing to it

**Files:**
- Modify: `ui/src/lib/settings/sections.ts` (`storesItems` return value)
- Modify: `ui/src/lib/i18n/fr.json`, `en.json`
- Test: `ui/src/lib/settings/sections.test.ts`

- [x] **Step 1: Write the failing test**

Replace the "lists every store in the Stores section" test with:

```ts
  it("PC games: each store with its account, then tools, display, downloads", () => {
    expect(sectionItems("stores", every, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "steam", "steamAccount",
      "epic", "epicAccount", "epicPhone",
      "gog", "gogAccount", "gogPhone", "toolsNote",
      "ubisoft", "ea", "battlenet", "xbox",
      "sep1", "gogLocal", "legendaryLocal",
      "sep2", "showOwned", "dupes", "exclude",
      "sep3", "pauseDownloads",
    ]);
  });
```

- [x] **Step 2: Run it and see it fail**

Run: `npm --prefix ui test -- sections.test`
Expected: FAIL: `pauseDownloads` is in the wrong place, `showOwned` is before `sep1`, and there is no `sep3`.

- [x] **Step 3: Reorder**

In `storesItems`, reorder the returned array to the order above, without changing any line's content:
- Move `toggle("pauseDownloads", …)` to the end, after a new `{ kind: "sep", id: "sep3" }`.
- Move `toggle("showOwned", …)` right after `{ kind: "sep", id: "sep2" }`.

- [x] **Step 4: Fix the texts that point to settings**

In `fr.json`:
- `menu.exclude_pc.confirm`: "Ne plus afficher {name} ? Il revient par Réglages › Jeux PC › Jeux PC exclus."
- `empty.library`: replace "(Réglages › Bibliothèque)" with "(Réglages › Dossiers et consoles)".

In `en.json`:
- `menu.exclude_pc.confirm`: "Stop showing {name}? It comes back through Settings › PC games › Excluded PC games."
- `empty.library`: replace "(Settings › Library)" with "(Settings › Folders and systems)". Read the current English value first and change only the path.

- [x] **Step 5: Run the tests and commit**

Run: `npm --prefix ui test`
Expected: all pass.

```bash
git add ui/src/lib/settings ui/src/lib/i18n
git commit -m "feat(ui): PC games section in order; texts point to the right section"
```

---

### Task 8: Remote play split into client and host

**Files:**
- Modify: `ui/src/lib/settings/sections.ts` (`remoteItems` split, new `hostItems`, `BUILDERS`)
- Test: `ui/src/lib/settings/sections.test.ts`

- [x] **Step 1: Write the failing test**

```ts
  it("remote play: client and host are two sections; removing lines say so", () => {
    const ctx: SectionCtx = {
      ...emptyContext(),
      remoteClientHosts: [{ id: "h1", name: "Salon" } as never],
      remoteDevices: [{ id: "d1", name: "iPhone", pairedAt: 0 } as never],
    };
    const client = sectionItems("remote", every, ctx, noActions);
    expect(client.map((i) => i.id)).toEqual(["remoteFoundNone", "remoteAddress", "remoteHost:h1", "remotePrefer", "remotePassResolution"]);
    expect(client.find((i) => i.id === "remoteHost:h1")).toMatchObject({ value: expect.stringMatching(/· Oublier$/) });
    const host = sectionItems("host", every, ctx, noActions);
    expect(host.map((i) => i.id)).toEqual([
      "remoteHost", "remoteName", "remoteSystems", "remotePort", "remoteFingerprint", "remoteApollo", "remoteApolloAdd", "remoteWol", "remoteSep", "remoteDev:d1",
    ]);
    expect(host.find((i) => i.id === "remoteDev:d1")).toMatchObject({ value: expect.stringMatching(/· Retirer$/) });
  });
```

`hostLabel` and `hostState` (`ui/src/lib/remote.ts`) may need more fields than `{ id, name }`. Read them first and add the fields they read to the fake host.

- [x] **Step 2: Run it and see it fail**

Run: `npm --prefix ui test -- sections.test`
Expected: FAIL: `remote` still lists the host lines.

- [x] **Step 3: Split**

In `sections.ts`:
1. In `remoteItems`:
   - delete the `remoteClientTitle` info push;
   - keep everything up to and including `remotePassResolution`;
   - move every line after it (`remoteClientSep`, `remoteHostTitle` and all the host lines) into a new function, then delete `remoteClientSep` and `remoteHostTitle`.
   - For the paired hosts, the value becomes `` `${t(`set.remote.client.${hostState(h)}`)} · ${t("set.remote.client.forget")}` ``.
2. The new function:

```ts
function hostItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const systems = [
    { value: "pcgames", label: t("set.remote.pc") },
    ...c.systems.filter((x) => !x.hidden).map((x) => ({ value: x.id, label: x.fullName })),
  ];
  const items: Item[] = [];
  // …the host lines moved from remoteItems, unchanged, from `toggle("remoteHost", …)` to the end…
  return items;
}
```

   Paste the moved lines in place of the comment, then:
   - delete the `systems` constant from `remoteItems`, which no longer uses it;
   - change the paired device value to `` `${new Date(d.pairedAt * 1000).toLocaleDateString(locale())} · ${t("set.remote.remove")}` ``;
   - in `remoteItems`, rename the now-unused parameters `s` and `a` to `_s` and `_a` if the linter flags them. `a` is still used by `pairRemoteHost`, so `a` stays.
3. In `BUILDERS`, set `host: hostItems`.
4. Remove `set.remote.client.title` and `set.remote.host.title` from both i18n files if `grep -rn "set.remote.client.title\|set.remote.host.title" ui/src --include=*.ts --include=*.svelte` finds nothing.

- [x] **Step 4: Run the tests and commit**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: 0 errors; all pass.

```bash
git add ui/src/lib/settings ui/src/lib/i18n
git commit -m "feat(ui): remote play split into Play on another PC and Share this PC"
```

---

### Task 9: Settings icon in the top bar

**Files:**
- Modify: `ui/src/lib/icons.ts`, `ui/src/components/TopBar.svelte`, `ui/src/styles/salon.css`
- Test: `e2e/tests/settings.spec.ts`

- [x] **Step 1: Write the failing e2e test**

In `e2e/tests/settings.spec.ts`, inside `describe("settings")`, add:

```ts
  test("the top bar opens Settings, in Full mode only", async ({ gu }) => {
    await gu.page.locator('.top [data-act="settings"]').click();
    await expect(gu.view.locator(".settings")).toBeVisible();
    await expect(gu.view.locator(".set-sec.on")).toHaveAttribute("data-sec", "emulators");
    await expect(gu.view.locator(".set-group").first()).toHaveText("Jeux et émulation");
  });
```

- [x] **Step 2: Run it and see it fail**

Run: `npm run e2e:build && npm run e2e -- --grep "top bar opens Settings"`
Expected: FAIL, the element does not exist.

- [x] **Step 3: Implement**

`ui/src/lib/icons.ts`, append the following. It is an original drawing, so no licence is needed.

```ts
/** Settings: three sliders. */
export const SLIDERS = "M3 5h10v2H3zM17 5h4v2h-4zM14 3h2v6h-2zM3 11h4v2H3zM11 11h10v2H11zM8 9h2v6H8zM3 17h12v2H3zM19 17h2v2h-2zM16 15h2v6h-2z";
```

`ui/src/components/TopBar.svelte`:
- change the import to `import { HEART, SEARCH, SLIDERS } from "../lib/icons";`;
- just before `<div class="clock">`, add:

```svelte
  {#if ui.mode === "full"}
    <button
      class="fx top-set"
      data-act="settings"
      tabindex="-1"
      title={t("settings.title")}
      aria-label={t("settings.title")}
      onclick={() => (ui.top?.kind === "settings" ? undefined : ui.open({ kind: "settings" }))}
    >
      <svg viewBox="0 0 24 24"><path d={SLIDERS} /></svg>
    </button>
  {/if}
```

`ui/src/styles/salon.css`, after the `.top-dl.f` rule (line 396):

```css
.top-set { pointer-events: auto; display: inline-flex; align-items: center; border: 0; background: none; color: var(--fg-dim); cursor: pointer; padding: 6px; border-radius: 999px; outline: none; }
.top-set svg { width: 18px; height: 18px; fill: currentColor; }
.top-set.f { color: var(--fg); background: var(--glass); }
```

Also extend the rule at line 70 to `.top.gone .tab, .top.gone .top-dl, .top.gone .top-set { visibility: hidden; }`.

- [x] **Step 4: Run it and see it pass**

Run: `npm --prefix ui run check && npm run e2e:build && npm run e2e -- --grep "top bar opens Settings"`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add ui/src/lib/icons.ts ui/src/components/TopBar.svelte ui/src/styles/salon.css e2e/tests/settings.spec.ts
git commit -m "feat(ui): settings icon in the top bar"
```

---

### Task 10: Existing e2e tests follow the moves; theme baselines

**Files:**
- Modify: `e2e/tests/settings.spec.ts`, `e2e/tests/manage.spec.ts`, `e2e/tests/more.spec.ts`
- Modify: `e2e/tests/theme-look.spec.ts-snapshots/salon-{home,game,system,settings}-win32.png`

- [x] **Step 1: LB / RB order**

In `settings.spec.ts`, test "LB / RB switch sections, B goes back": the expected `data-sec` values become `"emulators"`, then `"quality"` after `tab_next`, then `"about"` after `tab_prev, tab_prev`.

- [x] **Step 2: Hidden games through Settings**

In `manage.spec.ts`, replace `await menu(gu, "Afficher les jeux masqués");` with:

```ts
    await menu(gu, "Réglages…");
    await gu.view.locator('.set-sec[data-sec="library"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="showHidden"]').click();
    await gu.nav("back");
```

- [x] **Step 3: Scraper through Settings**

In `more.spec.ts`, test "the Scraper screen opens…", replace `await menu(gu, "Scraper…");` with:

```ts
    await menu(gu, "Réglages…");
    await gu.view.locator('.set-sec[data-sec="scraper"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="screen"]').click();
```

- [x] **Step 4: Find the remaining uses of moved entries**

Run: `grep -rnE 'data-item="(players|exitCombo|exitButtons|writeBack|startFullscreen|startWithWindows|addToSteam|mode|code|remote[A-Za-z]*)"|data-sec="(controls|interface|launch|remote)"|Choisir le code|Changer le code' e2e/tests`

For each hit, change it as follows:
- a moved item now lives in its new section (spec §3.3);
- a code entry is reached through `data-sec="parental"`;
- a host line is reached through `data-sec="host"`.

- [x] **Step 5: Run the whole e2e suite, except the screenshots**

Run: `npm run e2e:build && npm run e2e -- --grep-invert "salon look"`. Use the name of the screenshot describe in `theme-look.spec.ts`: read it first, then adjust the grep.
Expected: all pass.

- [x] **Step 6: Regenerate the four baselines, on purpose**

Run: `npm run e2e -- theme-look --update-snapshots`

Then check that only these files changed: `git status --short e2e/tests/theme-look.spec.ts-snapshots`. Open each new PNG with the Read tool and check:
- `salon-settings`: group headings, Emulators selected;
- `salon-game`: Quality chip;
- `salon-home` and `salon-system`: the icon before the clock, and nothing else moved.

These images go in the PR description.

- [x] **Step 7: Commit**

```bash
git add e2e/tests
git commit -m "test(e2e): follow the menus reorganisation; regenerate theme baselines"
```

---

### Task 11: Docs, full checks, PR

**Files:**
- Modify: `docs/design.md` (§11, lines 311-324; quick menu lines 449 and 459)

- [x] **Step 1: Rewrite §11**

Replace the list under `## 11. Settings` with the five groups and their sections, copied from the table of spec 2026-11-14 §3.3: one bullet per group, sections in bold with their content. Keep the sentence "all also stored in `settings.json`". Add one line: "Rule: each setting has one home; elsewhere only a shortcut that opens the same dialog."

At line 449, replace the quick menu sentence with: "Quick menu: choice dialog titled with what has the focus; entries grouped under headings (This list, This game, This system, Collections) with GameUnite's own entries last (Settings, Screensaver, Mode…, Quit); in Kiosk and Kid, only Surprise me, filters, letter, screensaver, Mode… and Quit remain."

At line 459, replace "(in the quick menu until the milestone 5 Settings)" with "(Settings › Folders and systems)".

- [x] **Step 2: Full checks**

Run, in order:

```bash
cargo fmt --all --check
npm run lint
npm --prefix ui run check
npm --prefix ui test
npm run e2e:build && npm run e2e
```

Expected: every command passes. No Rust file changed, so `cargo clippy` and `cargo test` are not needed, but `git diff --stat origin/main -- crates src-tauri` must be empty.

- [x] **Step 3: Commit, rebase, push, PR**

```bash
git add docs/design.md docs/superpowers/plans/2026-11-14-menus-reorganisation.md
git commit -m "docs: settings groups and grouped quick menu"
git fetch origin && git rebase origin/main
git push -u origin menus-reorg
gh pr create --base main --title "Menus: one home per setting" --body-file <file written in the scratchpad>
```

PR body:
- what changed, using the spec's §1 problems and §3 answers;
- the tasks done;
- the last lines of each check;
- the four regenerated baselines;
- for Wabfall: open Settings with the icon, walk the groups with LB/RB, open the quick menu on a game, change a game's quality from the chip.
