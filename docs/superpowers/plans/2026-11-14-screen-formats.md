# Screen formats Implementation Plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** GameUnite picks one of four layouts (`narrow`, `pocket`, `medium`, `salon`) from the space its window has, so phones, foldables, tablets and handhelds get readable sizes and a real portrait mode; Android follows the device rotation by default.

**Architecture:** A pure function maps the viewport (CSS px) to a format; `main.ts` writes it on `<html data-format>` and in `ui.format` at start and on every resize. All size changes live in a new `ui/src/styles/formats.css` under `:root[data-format="…"]` (`salon.css` is not edited, so the Salon look cannot drift). The narrow format adds a bottom tab bar and a `Narrow` home layout; other screens reflow with CSS. Orientation is a new interface setting applied by the `gu-android` plugin.

**Tech Stack:** Svelte 5, TypeScript, vitest, Playwright (e2e on the Windows exe), Rust (settings, Tauri commands), Kotlin (Android plugin).

Spec: `docs/superpowers/specs/2026-11-14-screen-formats-design.md`. Branch `android-layout` (worktree `../GameUnite-android-layout`), based on `android-touch` (PR #70: touch mode, `ui.touchOnly`); rebase on `origin/main` once #70 is merged.

Commands (from the worktree): `npm --prefix ui test`, `npm --prefix ui run check`, `cargo test -p gu-app`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm run e2e:build` then `npx playwright test -c e2e/playwright.config.ts "<file>\.spec"`. `cargo test` rebuilds `target/debug/gameunite.exe` as a dev build: run `npm run e2e:build` again before e2e.

---

## File map

| File | Role |
|---|---|
| `ui/src/lib/screen.ts` (new) | `screenFormat(w, h)`, `applyFormat(win)` |
| `ui/src/lib/screen.test.ts` (new) | unit tests |
| `ui/src/lib/ui.svelte.ts` | `format` state |
| `ui/src/main.ts` | apply at start and on resize, import `formats.css` |
| `ui/src/styles/formats.css` (new) | every format rule |
| `ui/src/components/BottomNav.svelte` (new) | narrow tab bar |
| `ui/src/App.svelte` | mount `BottomNav`, tab focus target per format, orientation effect |
| `ui/src/layouts/Narrow.svelte` (new) | narrow home |
| `ui/src/views/Home.svelte` | use `Narrow` in the narrow format |
| `crates/gu-app/src/settings.rs` | `Orientation`, `InterfaceSettings.orientation` |
| `plugins/gu-android/…` | `setOrientation` command |
| `src-tauri/src/commands_android.rs`, `src-tauri/src/lib.rs` | `set_orientation` |
| `src-tauri/gen/android/app/src/main/AndroidManifest.xml` | `fullUser` |
| `ui/src/lib/api.ts`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/i18n/{fr,en}.json` | orientation setting |
| `e2e/tests/formats.spec.ts` (new) | e2e per format |
| `docs/themes.md`, `docs/manual-tests/screen-formats.md` (new) | docs, manual checks |

---

### Task 1: The format function

**Files:** Create `ui/src/lib/screen.ts`, `ui/src/lib/screen.test.ts`

- [x] **Step 1: Write the failing test** (`ui/src/lib/screen.test.ts`)

```ts
import { describe, expect, it } from "vitest";
import { screenFormat } from "./screen";

describe("screenFormat", () => {
  it("devices of the mockups", () => {
    expect(screenFormat(384, 832)).toBe("narrow"); // S24 Ultra upright
    expect(screenFormat(360, 780)).toBe("narrow"); // S24 upright
    expect(screenFormat(370, 900)).toBe("narrow"); // Fold cover upright
    expect(screenFormat(832, 384)).toBe("pocket"); // S24 Ultra sideways
    expect(screenFormat(900, 370)).toBe("pocket"); // Fold cover sideways
    expect(screenFormat(960, 540)).toBe("medium"); // handheld
    expect(screenFormat(824, 708)).toBe("medium"); // Fold unfolded sideways
    expect(screenFormat(708, 824)).toBe("salon"); // Fold unfolded upright
    expect(screenFormat(1280, 800)).toBe("salon"); // tablet
    expect(screenFormat(800, 1280)).toBe("salon"); // tablet upright
    expect(screenFormat(1600, 900)).toBe("salon"); // PC, e2e
  });

  it("boundaries: width 600, height 480 and 760", () => {
    expect(screenFormat(599, 1000)).toBe("narrow");
    expect(screenFormat(600, 1000)).toBe("salon");
    expect(screenFormat(1000, 479)).toBe("pocket");
    expect(screenFormat(1000, 480)).toBe("medium");
    expect(screenFormat(1000, 759)).toBe("medium");
    expect(screenFormat(1000, 760)).toBe("salon");
  });
});
```

- [x] **Step 2: Run it, see it fail:** `npm --prefix ui test -- screen` → "Failed to resolve import ./screen".

- [x] **Step 3: Implement** (`ui/src/lib/screen.ts`)

```ts
/** The layout picked from the window's space (spec screen formats §2). */
export type Format = "narrow" | "pocket" | "medium" | "salon";

/** Width and height in CSS px; the first matching rule wins. */
export function screenFormat(width: number, height: number): Format {
  if (width < 600) return "narrow";
  if (height < 480) return "pocket";
  if (height < 760) return "medium";
  return "salon";
}

/** Writes the format on `<html data-format>` and returns it. */
export function applyFormat(win: Window = window): Format {
  const format = screenFormat(win.innerWidth, win.innerHeight);
  win.document.documentElement.dataset.format = format;
  return format;
}
```

- [x] **Step 4: Run it, see it pass:** `npm --prefix ui test -- screen` → 2 passed.
- [x] **Step 5: Commit:** `git add ui/src/lib/screen.ts ui/src/lib/screen.test.ts && git commit -m "feat(ui): screen formats picked from the window's space"`

### Task 2: Apply the format at start and on resize

**Files:** Modify `ui/src/lib/ui.svelte.ts`, `ui/src/main.ts`; create `ui/src/styles/formats.css` (empty header for now)

- [x] **Step 1: State.** In `ui/src/lib/ui.svelte.ts`, next to `pad = $state…`, add:

```ts
  /** Layout picked from the window's space (`lib/screen.ts`); markup changes only in `narrow`. */
  format = $state<Format>("salon");
```

and `import type { Format } from "./screen";` with the other imports.

- [x] **Step 2: Apply.** In `ui/src/main.ts`, add `import "./styles/formats.css";` right after `import "./styles/salon.css";`, `import { applyFormat } from "./lib/screen";` with the imports, then before `mount(App, …)`:

```ts
  ui.format = applyFormat();
```

and replace the existing resize listener with:

```ts
  window.addEventListener("resize", () => {
    ui.format = applyFormat();
    if (ui.settings) applyDisplay(ui.settings.display);
  });
```

- [x] **Step 3: Create `ui/src/styles/formats.css`:**

```css
/* Screen formats (spec 2026-11-14): sizes for phones, foldables, tablets and handhelds.
   `salon` has no rule here: it is salon.css as it is. */
```

- [x] **Step 4: Check:** `npm --prefix ui run check` (0 errors), `npm --prefix ui test` (all pass).
- [x] **Step 5: Commit:** `git commit -am "feat(ui): the format follows every resize and rotation"` (add `formats.css` first).

### Task 3: Pocket and medium sizes

**Files:** Modify `ui/src/styles/formats.css`; create `e2e/tests/formats.spec.ts`

- [x] **Step 1: Failing e2e** (`e2e/tests/formats.spec.ts`)

```ts
import { expect, test, type Gu } from "../app";

async function resize(gu: Gu, width: number, height: number, format: string): Promise<void> {
  await gu.page.setViewportSize({ width, height });
  await expect(gu.page.locator("html")).toHaveAttribute("data-format", format);
}

const px = (gu: Gu, sel: string, prop: string) =>
  gu.page.locator(sel).first().evaluate((el, p) => parseFloat(getComputedStyle(el).getPropertyValue(p)), prop);

test.describe("landscape formats", () => {
  test("pocket (phone sideways): small tabs and covers", async ({ gu }) => {
    await resize(gu, 832, 384, "pocket");
    expect(await px(gu, ".top .tab", "font-size")).toBeLessThanOrEqual(12.5);
    expect(await px(gu, ".lane .poster", "width")).toBeLessThanOrEqual(76);
  });

  test("medium (handheld): between pocket and salon", async ({ gu }) => {
    await resize(gu, 960, 540, "medium");
    const tab = await px(gu, ".top .tab", "font-size");
    expect(tab).toBeGreaterThan(12.5);
    expect(tab).toBeLessThan(15);
  });

  test("salon is unchanged at 1600 × 900", async ({ gu }) => {
    await expect(gu.page.locator("html")).toHaveAttribute("data-format", "salon");
    expect(await px(gu, ".top .tab", "font-size")).toBe(15);
  });
});
```

Check the poster selector first: `grep -n 'class="fx poster\|class="poster' ui/src/components/Poster.svelte` and use the class it has.

- [x] **Step 2: Run, see the first two fail:** `npm run e2e:build` then `npx playwright test -c e2e/playwright.config.ts "formats\.spec"`.

- [x] **Step 3: Implement** — append to `ui/src/styles/formats.css`:

```css
/* ---- pocket: phone held sideways (height < 480) ---- */
:root[data-format="pocket"] {
  --gl: max(22px, env(safe-area-inset-left, 0px));
  --gr: max(22px, env(safe-area-inset-right, 0px));
  --anchor-base: 46vh;
  --poster-w: calc(72px * var(--k) * var(--k-poster));
  --tile-w: calc(150px * var(--k) * var(--k-tile));
  --sys-w: calc(92px * var(--k) * var(--k-sys));
}
:root[data-format="pocket"] .top { padding-top: calc(env(safe-area-inset-top, 0px) + 10px); }
:root[data-format="pocket"] .tabs { padding: 3px; }
:root[data-format="pocket"] .tab { padding: 6px 12px; font-size: calc(12px * var(--fs)); }
:root[data-format="pocket"] .clock { font-size: calc(12px * var(--fs)); }
:root[data-format="pocket"] .hero { gap: 5px; max-width: 420px; }
:root[data-format="pocket"] .hero-name { font-size: calc(24px * var(--fs)); }
:root[data-format="pocket"] .hero .hero-logo { max-height: 15vh; }
:root[data-format="pocket"] .meta { font-size: calc(10.5px * var(--fs)); }
:root[data-format="pocket"] .blurb { font-size: calc(12px * var(--fs)); }
:root[data-format="pocket"] .row h2, :root[data-format="pocket"] .sect h2 { font-size: calc(13px * var(--fs)); }
:root[data-format="pocket"] .lane { gap: 9px; padding: 8px var(--gr) 22px var(--gl); }
:root[data-format="pocket"] .hints { gap: 8px; font-size: calc(11px * var(--fs)); }
:root[data-format="pocket"] .p-head h1 { font-size: calc(26px * var(--fs)); }
:root[data-format="pocket"] .set-sec, :root[data-format="pocket"] .set-item { padding: 9px 12px; font-size: calc(13px * var(--fs)); }

/* ---- medium: handhelds, Fold unfolded sideways (height 480-759) ---- */
:root[data-format="medium"] {
  --gl: max(30px, env(safe-area-inset-left, 0px));
  --gr: max(30px, env(safe-area-inset-right, 0px));
  --poster-w: calc(94px * var(--k) * var(--k-poster));
  --tile-w: calc(190px * var(--k) * var(--k-tile));
  --sys-w: calc(112px * var(--k) * var(--k-sys));
}
:root[data-format="medium"] .tab { padding: 7px 14px; font-size: calc(13.5px * var(--fs)); }
:root[data-format="medium"] .clock { font-size: calc(14px * var(--fs)); }
:root[data-format="medium"] .hero { max-width: 520px; }
:root[data-format="medium"] .hero-name { font-size: calc(30px * var(--fs)); }
:root[data-format="medium"] .meta { font-size: calc(12px * var(--fs)); }
:root[data-format="medium"] .blurb { font-size: calc(13.5px * var(--fs)); }
:root[data-format="medium"] .row h2, :root[data-format="medium"] .sect h2 { font-size: calc(15px * var(--fs)); }
:root[data-format="medium"] .lane { gap: 12px; padding: 12px var(--gr) 30px var(--gl); }
:root[data-format="medium"] .hints { font-size: calc(13px * var(--fs)); }
:root[data-format="medium"] .p-head h1 { font-size: calc(34px * var(--fs)); }
```

Check each selector exists in `salon.css` (`grep -n "^\.hero-name\|^\.blurb\|^\.meta {\|^\.lane\|^\.p-head h1" ui/src/styles/salon.css`); a theme that redefines one (Néon) keeps working, its own rules come after.

- [x] **Step 4: Run e2e:** `formats\.spec` 3 passed; `theme-look\.spec` passes unchanged (Salon at 1600 × 900).
- [x] **Step 5: Commit:** `git add -A ui/src/styles e2e/tests/formats.spec.ts && git commit -m "feat(ui): pocket and medium sizes"`

### Task 4: Bottom tab bar (narrow)

**Files:** Create `ui/src/components/BottomNav.svelte`; modify `ui/src/App.svelte`, `ui/src/styles/formats.css`, `e2e/tests/formats.spec.ts`

- [x] **Step 1: Failing e2e** — append to `formats.spec.ts`:

```ts
test.describe("narrow (phone upright)", () => {
  test("bottom tab bar instead of the top tabs; a tap switches tab", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await expect(gu.page.locator(".bnav")).toBeVisible();
    await expect(gu.page.locator(".top .tabs")).toBeHidden();
    await gu.page.locator('.bnav [data-tab="systems"]').click();
    await expect(gu.page.locator('.bnav [data-tab="systems"]')).toHaveClass(/\bon\b/);
    await expect(gu.view.locator('.fx[data-sys="snes"]')).toBeVisible();
  });

  test("back from a tab reaches the bottom bar with the pad", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.nav("back");
    await expect(gu.page.locator(".bnav .fx.f")).toHaveCount(1);
  });
});
```

- [x] **Step 2: Run, see it fail** (no `.bnav`).

- [x] **Step 3: Component** (`ui/src/components/BottomNav.svelte`)

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { TABS, ui, type Tab } from "../lib/ui.svelte";

  let { el = $bindable() }: { el?: HTMLElement } = $props();
  // Outline icons, 24 × 24, stroke drawn by CSS.
  const ICONS: Record<Tab, string> = {
    home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
    systems: "M7 7h10a4 4 0 014 4v3a4 4 0 01-4 4H7a4 4 0 01-4-4v-3a4 4 0 014-4zM8 11v3M6.5 12.5h3",
    collections: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    favorites: "M12 20s-7-4.4-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.6-7 10-7 10z",
    search: "M11 5a6 6 0 110 12 6 6 0 010-12zM20 20l-4.5-4.5",
  };
</script>

<nav class="bnav" bind:this={el} aria-label="Sections">
  {#each TABS as tab (tab)}
    <button class="fx" class:on={ui.tab === tab} data-tab={tab} tabindex="-1" onclick={() => ui.switchTab(tab, true)}>
      <svg viewBox="0 0 24 24"><path d={ICONS[tab]} /></svg>
      <span>{t(`tabs.${tab}`)}</span>
    </button>
  {/each}
</nav>
```

Check `TABS` is exactly `home, systems, collections, favorites, search` (`grep -n "export const TABS" ui/src/lib/ui.svelte.ts`); give every tab an icon.

- [x] **Step 4: Mount and focus.** In `ui/src/App.svelte`: import `BottomNav`, add `let bottomEl = $state<HTMLElement>();`, render after `<TopBar …/>`:

```svelte
{#if ui.format === "narrow" && !ui.pages.length}
  <BottomNav bind:el={bottomEl} />
{/if}
```

and in the two `engine.set(topEl?.querySelector…` calls (lines ~182 and ~187) use the bar of the format:

```ts
const tabsEl = ui.format === "narrow" ? bottomEl : topEl;
engine.set(tabsEl?.querySelector<HTMLElement>(`[data-tab="${ui.tab}"]`) ?? null);
```

(same change for the `[data-tab="home"]` call).

- [x] **Step 5: CSS** — append to `formats.css`:

```css
/* ---- narrow: phone or Fold cover held upright (width < 600) ---- */
:root[data-format="narrow"] { --gl: max(16px, env(safe-area-inset-left, 0px)); --gr: max(16px, env(safe-area-inset-right, 0px)); --bnav-h: 66px; }
:root[data-format="narrow"] .top .tabs, :root[data-format="narrow"] .top .clock { display: none; }
.bnav { position: fixed; z-index: 7; left: 0; right: 0; bottom: 0; display: grid; grid-template-columns: repeat(5, 1fr); height: calc(var(--bnav-h, 66px) + env(safe-area-inset-bottom, 0px)); padding-bottom: env(safe-area-inset-bottom, 0px); box-sizing: border-box; background: rgba(var(--ink-rgb), .94); border-top: 1px solid var(--glass-hi); }
.bnav button { display: grid; justify-items: center; align-content: center; gap: 4px; border: 0; background: none; color: var(--fg-faint); font: 600 calc(10.5px * var(--fs)) / 1 var(--text); cursor: pointer; outline: none; }
.bnav button.on, .bnav button.f { color: var(--fg); }
.bnav svg { width: 22px; height: 22px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
:root[data-format="narrow"] .hints { left: var(--gl); right: var(--gr); justify-content: center; bottom: calc(var(--bnav-h) + 10px + env(safe-area-inset-bottom, 0px)); }
:root[data-format="narrow"] .scroller { padding-bottom: calc(var(--bnav-h) + 24px); }
```

- [x] **Step 6: Run** `formats\.spec` (5 passed) and `navigation\.spec` (unchanged at 1600 × 900).
- [x] **Step 7: Commit:** `git add -A ui/src e2e/tests && git commit -m "feat(ui): bottom tab bar in the narrow format"`

### Task 5: Narrow home

**Files:** Create `ui/src/layouts/Narrow.svelte`; modify `ui/src/views/Home.svelte`, `ui/src/styles/formats.css`, `e2e/tests/formats.spec.ts`

- [x] **Step 1: Failing e2e:**

```ts
  test("home: a Continue card with Play, then rows of covers", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    const card = gu.view.locator(".nfeature");
    await expect(card).toBeVisible();
    await expect(card.locator('[data-act="play"]')).toBeVisible();
    expect(await gu.view.locator(".nrow").count()).toBeGreaterThan(1);
  });
```

- [x] **Step 2: Run, see it fail.**

- [x] **Step 3: Layout** (`ui/src/layouts/Narrow.svelte`) — same props as `Rows` (`LayoutProps`); the page scrolls vertically, each lane horizontally:

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import { mediaUrl } from "../lib/media";
  import CollectionTile from "../components/CollectionTile.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";
  import type { LayoutProps } from "./types";

  let { rows, hero, track = $bindable(), rowTitle }: LayoutProps = $props();
  // The card shows the focused game, else the first game of the first game row.
  const first = $derived(rows.find((r) => r.kind !== "systems" && r.kind !== "collections"));
  const g = $derived(hero?.kind === "game" ? hero.g : first && "games" in first ? first.games[0] : undefined);
</script>

<div class="scroller narrow-home" bind:this={track}>
  {#if g}
    <section class="nfeature">
      <img class="ncover" src={mediaUrl(g.id, "cover", "poster")} alt="" />
      <div class="ntext">
        <span class="nsys">{g.systemName}</span>
        <span class="nname">{g.name}</span>
        <button class="fx btn" data-act="play" data-g={g.id} tabindex="-1" onclick={() => ui.launch(g.id, g.name, null, "play", "local")}>▶ {t("game.play")}</button>
      </div>
    </section>
  {/if}
  {#each rows as r, i (`${r.kind}:${i}`)}
    <section class="row nrow" data-k={r.kind}>
      <h2>{rowTitle(r)}</h2>
      <div class="lane">
        {#if r.kind === "systems"}
          {#each r.systems as s (s.id)}<SystemTile {s} />{/each}
        {:else if r.kind === "collections"}
          {#each r.collections as c (c.id)}<CollectionTile {c} />{/each}
        {:else}
          {#each r.games as game (game.id)}<Poster g={game} />{/each}
        {/if}
      </div>
    </section>
  {/each}
</div>
```

Check before writing: the play label key (`grep -n '"game.play"' ui/src/lib/i18n/fr.json`, else use the key `Game.svelte` uses for its play button), `mediaUrl`'s import path (`grep -rn "export function mediaUrl" ui/src/lib`), `GameSummary.systemName` (bindings), and the `HomeRow` variants (`ui/src/lib/bindings/HomeRow.ts`) so the `"games" in first` test matches the real field.

- [x] **Step 4: Use it.** In `ui/src/views/Home.svelte`:

```ts
  import Narrow from "../layouts/Narrow.svelte";
  const Layout = $derived(ui.format === "narrow" ? Narrow : layoutFor(ui.theme?.theme.layout));
```

- [x] **Step 5: CSS** — append to `formats.css`:

```css
:root[data-format="narrow"] .narrow-home { position: absolute; inset: 0; overflow-y: auto; padding-top: calc(env(safe-area-inset-top, 0px) + 12px); }
.nfeature { margin: 0 var(--gr) 18px var(--gl); display: flex; align-items: flex-end; gap: 12px; min-height: 190px; padding: 14px; border-radius: calc(16px * var(--rk)); background: var(--glass); }
.ncover { width: 78px; aspect-ratio: 3 / 4; object-fit: cover; border-radius: calc(8px * var(--rk)); flex: none; }
.ntext { display: grid; gap: 4px; min-width: 0; }
.nsys { font: 600 calc(10px * var(--fs)) / 1 var(--text); letter-spacing: .08em; text-transform: uppercase; color: var(--fg-dim); }
.nname { font: 800 calc(22px * var(--fs)) / 1.05 var(--display); text-wrap: balance; }
.ntext .btn { justify-self: start; margin-top: 6px; }
:root[data-format="narrow"] { --poster-w: calc(92px * var(--k) * var(--k-poster)); --tile-w: calc(200px * var(--k) * var(--k-tile)); --sys-w: calc(110px * var(--k) * var(--k-sys)); }
:root[data-format="narrow"] .nrow h2 { font-size: calc(15px * var(--fs)); }
:root[data-format="narrow"] .nrow .lane { gap: 10px; padding: 8px var(--gr) 18px var(--gl); }
```

- [x] **Step 6: Run** `formats\.spec` and `navigation\.spec`; on the narrow home the pad still moves (rows are `.fx` posters).
- [x] **Step 7: Commit:** `git commit -am "feat(ui): narrow home with a Continue card"` (after `git add ui/src/layouts/Narrow.svelte`).

### Task 6: Narrow lists, game page and other screens

**Files:** Modify `ui/src/styles/formats.css`, `e2e/tests/formats.spec.ts`

- [x] **Step 1: Failing e2e:**

```ts
  test("a system page is a 3-column grid", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.page.locator('.bnav [data-tab="systems"]').click();
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const cols = await gu.page.locator(".grid.posters").first().evaluate((el) => getComputedStyle(el).gridTemplateColumns.split(" ").length);
    expect(cols).toBe(3);
  });

  test("the game page stacks: cover, then a full-width Play", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.page.locator(".nfeature .ncover").click();
    await expect(gu.page.locator("[data-gpage]")).toBeVisible();
    const play = gu.page.locator('[data-act="play"], [data-act="continue"]').first();
    const box = await play.boundingBox();
    expect(box!.width).toBeGreaterThan(150);
  });

  test("settings: sections in a row above the items", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.nav("menu");
    await gu.pick("Réglages…");
    const nav = await gu.page.locator(".set-nav").evaluate((el) => getComputedStyle(el).flexDirection);
    expect(nav).toBe("row");
  });
```

The second test needs the cover to open the game page: if `.ncover` has no click handler, make the whole `.nfeature` open the game (`onclick={() => ui.open({ kind: "game", id: g.id })}` on the image, same as `Poster`; check `Poster.svelte` for the exact call).

- [x] **Step 2: Run, see them fail.**

- [x] **Step 3: CSS** — append to `formats.css`:

```css
/* Lists: exactly three covers per line on a phone, more on a wider narrow window. */
:root[data-format="narrow"] .grid { gap: 22px 10px; }
:root[data-format="narrow"] .grid.posters { grid-template-columns: repeat(auto-fill, minmax(calc((100vw - var(--gl) - var(--gr) - 20px) / 3 - 1px), 1fr)); }
:root[data-format="narrow"] .grid.posters > * { width: 100%; }
:root[data-format="narrow"] .p-head { min-height: 0; padding-top: 12px; }
:root[data-format="narrow"] .p-head h1 { font-size: calc(28px * var(--fs)); }

/* Game page: one column, cover first, Play full width. */
:root[data-format="narrow"] .g-top { grid-template-columns: minmax(0, 1fr); gap: 16px; min-height: 0; padding-top: calc(env(safe-area-inset-top, 0px) + 72px); }
:root[data-format="narrow"] .g-side { order: -1; width: 112px; }
:root[data-format="narrow"] .g-main .actions { display: grid; grid-template-columns: 1fr auto auto; gap: 8px; }
:root[data-format="narrow"] .g-main .actions [data-act="play"], :root[data-format="narrow"] .g-main .actions [data-act="continue"] { grid-column: 1 / -1; justify-content: center; }

/* Settings and every other page: one column, sections as a scrolling row. */
:root[data-format="narrow"] .set-cols { grid-template-columns: minmax(0, 1fr); }
:root[data-format="narrow"] .set-nav { flex-direction: row; flex-wrap: nowrap; overflow-x: auto; scrollbar-width: none; }
:root[data-format="narrow"] .set-sec { flex: none; }
:root[data-format="narrow"] .set-panel { padding: 10px; min-height: 0; }
:root[data-format="narrow"] .set-sec, :root[data-format="narrow"] .set-item { padding: 11px 12px; font-size: calc(14px * var(--fs)); }
```

Check the class names on the game page before relying on them: `grep -n 'class="actions\|class="g-btns\|<div class="' ui/src/views/Game.svelte | head -20`; use the real wrapper of the play buttons instead of `.actions` if it differs. Check `.set-cols`/`.set-nav` in `salon.css` (they exist: the old ≤ 760 px rule uses them).

- [x] **Step 4: Run** `formats\.spec` (all), `settings\.spec`, `library\.spec`, `theme-look\.spec`.
- [x] **Step 5: Commit:** `git commit -am "feat(ui): narrow lists, game page and settings"`

### Task 7: Orientation setting (Rust)

**Files:** Modify `crates/gu-app/src/settings.rs`; regenerate `ui/src/lib/bindings/`

- [x] **Step 1: Failing test** — in the `#[cfg(test)]` module of `settings.rs`:

```rust
    #[test]
    fn orientation_defaults_to_auto_and_reads_its_three_values() {
        assert_eq!(Settings::default().interface.orientation, Orientation::Auto);
        for (json, want) in [("\"auto\"", Orientation::Auto), ("\"landscape\"", Orientation::Landscape), ("\"portrait\"", Orientation::Portrait)] {
            let s: Settings = serde_json::from_str(&format!("{{\"interface\":{{\"orientation\":{json}}}}}")).unwrap();
            assert_eq!(s.interface.orientation, want);
        }
    }
```

- [x] **Step 2: Run, see it fail:** `cargo test -p gu-app --lib orientation_defaults` → "cannot find type Orientation".

- [x] **Step 3: Implement** — next to `UiMode`:

```rust
/// How GameUnite turns on Android (games keep their emulator's choice).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Orientation {
    /// Follows the device and the system rotation lock.
    #[default]
    Auto,
    Landscape,
    Portrait,
}
```

and in `InterfaceSettings`, after `ui_sound_volume`:

```rust
    /// Android: auto (default), landscape or portrait.
    pub orientation: Orientation,
```

plus `orientation: Orientation::default(),` in its `Default` impl if it lists fields.

- [x] **Step 4: Run** `cargo test -p gu-app` (passes; bindings regenerated: `ui/src/lib/bindings/Orientation.ts` appears, `InterfaceSettings.ts` gains the field), `npm --prefix ui run check`.
- [x] **Step 5: Commit:** `git add crates/gu-app ui/src/lib/bindings && git commit -m "feat(settings): interface orientation, auto by default"`

### Task 8: Orientation on Android

**Files:** Modify `plugins/gu-android/build.rs`, `plugins/gu-android/src/mobile.rs`, `plugins/gu-android/src/desktop.rs`, `plugins/gu-android/android/src/main/java/app/gameunite/android/GuAndroidPlugin.kt`, `src-tauri/src/commands_android.rs`, `src-tauri/src/lib.rs`, `src-tauri/gen/android/app/src/main/AndroidManifest.xml`, `ui/src/lib/api.ts`, `ui/src/App.svelte`

- [x] **Step 1: Kotlin command** (in `GuAndroidPlugin.kt`, beside `setHomeApp`):

```kotlin
    /** `auto` follows the sensor and the system lock; games keep their own orientation. */
    @Command
    fun setOrientation(invoke: Invoke) {
        val mode = invoke.getArgs().getString("mode") ?: "auto"
        activity.requestedOrientation = when (mode) {
            "landscape" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            "portrait" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            else -> ActivityInfo.SCREEN_ORIENTATION_FULL_USER
        }
        invoke.resolve()
    }
```

(`import android.content.pm.ActivityInfo`). Add `"setOrientation",` to `COMMANDS` in `plugins/gu-android/build.rs`.

- [x] **Step 2: Rust plugin side.** `mobile.rs`, beside `set_home_app`:

```rust
    /// `auto`, `landscape` or `portrait` (the activity's requested orientation).
    pub fn set_orientation(&self, mode: &str) -> Result<(), String> {
        #[derive(serde::Serialize)]
        struct Args<'a> { mode: &'a str }
        self.0.run_mobile_plugin("setOrientation", Args { mode }).map_err(|e| e.to_string())
    }
```

`desktop.rs`, beside its `set_home_app` stub, the same signature returning `Ok(())`.

- [x] **Step 3: Tauri command** (`src-tauri/src/commands_android.rs`):

```rust
/// Applies `interface.orientation`; nothing to do on desktop.
#[tauri::command]
pub fn set_orientation(app: AppHandle, mode: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().set_orientation(&mode)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, mode);
        Ok(())
    }
}
```

Register it in `src-tauri/src/lib.rs` next to `commands_android::set_home_app`.

- [x] **Step 4: Manifest:** in `AndroidManifest.xml` replace `android:screenOrientation="sensorLandscape"` with `android:screenOrientation="fullUser"`.

- [x] **Step 5: Interface.** `ui/src/lib/api.ts`, beside `setHomeApp`: `setOrientation: (mode: string) => invoke<void>("set_orientation", { mode }),`. In `ui/src/App.svelte`:

```ts
  // Android: the orientation setting, at start and whenever it changes.
  $effect(() => {
    const mode = ui.settings?.interface.orientation;
    if (mode && ui.capabilities?.platform === "android") void api.setOrientation(mode).catch(() => {});
  });
```

- [x] **Step 6: Check:** `cargo clippy --workspace --all-targets -- -D warnings`, `npm --prefix ui run check`, then in `../GameUnite-release` (detached on this branch) the Android build (`npm run tauri android build -- --apk --target aarch64`, Rust part; then the Gradle workaround of `docs/manual-tests/screen-formats.md` §Build) compiles.
- [x] **Step 7: Commit:** `git commit -am "feat(android): follow the device rotation, orientation setting applied by the plugin"`

### Task 9: Orientation in the settings screen

**Files:** Modify `ui/src/lib/settings/sections.ts`, `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [x] **Step 1:** In `interfaceItems`, inside the Android-only spread that holds `homeApp`, add a choice before it:

```ts
      {
        kind: "choice" as const,
        id: "orientation",
        label: t("set.orientation"),
        path: "interface.orientation",
        options: (["auto", "landscape", "portrait"] as const).map((v) => ({ value: v, label: t(`set.orientation.${v}`) })),
      },
```

(turn the spread's single-item array into a two-item array).

- [x] **Step 2: i18n** — add at the end of both files (French, English):

```json
  "set.orientation": "Orientation",
  "set.orientation.auto": "Automatique",
  "set.orientation.landscape": "Paysage",
  "set.orientation.portrait": "Portrait",
```

```json
  "set.orientation": "Orientation",
  "set.orientation.auto": "Automatic",
  "set.orientation.landscape": "Landscape",
  "set.orientation.portrait": "Portrait",
```

- [x] **Step 3: Check** `npm --prefix ui run check`, `npm --prefix ui test` (an i18n test compares the two files' keys, if present).
- [x] **Step 4: Commit:** `git commit -am "feat(ui): orientation setting on Android"`

### Task 10: Rotation keeps the place

**Files:** Modify `e2e/tests/formats.spec.ts`

- [x] **Step 1: e2e:**

```ts
test("turning the phone keeps the focused game", async ({ gu }) => {
  await resize(gu, 832, 384, "pocket");
  await gu.nav("down", "right");
  const name = await gu.focused.getAttribute("data-name");
  await resize(gu, 384, 832, "narrow");
  await resize(gu, 832, 384, "pocket");
  await expect(gu.focused).toHaveAttribute("data-name", name ?? "");
});
```

- [x] **Step 2: Run.** If the focus is lost when the home layout swaps (Rows ↔ Narrow), keep the focused game id before the swap and restore it after (`ui.focusGame(id)` exists in `ui.svelte.ts`): in `Home.svelte`, an `$effect` on `ui.format` that calls `ui.focusGame(lastFocusedId)` after `tick()`.
- [x] **Step 3: Commit:** `git commit -am "test(e2e): rotation keeps the focused game"`

### Task 11: Docs and manual checks

**Files:** Modify `docs/themes.md`; create `docs/manual-tests/screen-formats.md`

- [x] **Step 1: `docs/themes.md`** — a section "Screen formats": the four formats and their rule, `:root[data-format="…"]` to adjust a theme for one of them, `salon` is the default look.
- [x] **Step 2: `docs/manual-tests/screen-formats.md`:**

```markdown
# Manual checks: screen formats

Automated: `screen.test.ts`, `e2e/tests/formats.spec.ts`, `theme-look` snapshots unchanged.

On the S24 (adb over the VPN, see the ref-configs notes): install the APK, then
- [ ] Landscape: two rows of covers on the home, hero name about 24 pt, hints small.
- [ ] Turn the phone: bottom tab bar, Continue card, rows; turn back: same game focused.
- [ ] Settings › Interface › Orientation: Landscape locks, Portrait locks, Automatic follows the phone.
- [ ] Fold unfolded: `adb shell wm size 1812x2176` and `wm density 420`, restart GameUnite: salon upright, medium sideways. `wm size reset`, `wm density reset`.
- [ ] Tablet: `wm size 1600x2560`, `wm density 320`: salon both ways. Reset.
- [ ] A game launched in portrait still opens in its emulator's orientation.

## Build without Windows developer mode
`npm run tauri android build -- --apk --target aarch64` fails at the jniLibs symlink; copy
`target/aarch64-linux-android/release/libgameunite_lib.so` to `src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/`, then
`gradlew assembleUniversalRelease -PtargetList=aarch64 -ParchList=arm64 -PabiList=arm64-v8a -x rustBuildUniversalRelease -x rustBuildArm64Release`.
```

- [x] **Step 3: Commit:** `git add docs && git commit -m "docs: screen formats for themes, manual checks"`

### Task 12: Full check and PR

- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm --prefix ui run check`, `npm --prefix ui test`, `npm run e2e:build`, full `npm run e2e`; `git diff --exit-code -- ui/src/lib/bindings`.
- [ ] Build the APK, install on the S24, run the manual checks above with screenshots (`adb exec-out screencap -p`), tick what passed.
- [ ] Rebase on `origin/main` (after #70 is merged), push `android-layout`, open the PR with the check outputs and the screenshots.
