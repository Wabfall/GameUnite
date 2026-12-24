<script lang="ts">
  import { tick, untrack } from "svelte";
  import Paged from "../layouts/Paged.svelte";
  import { firstGame } from "../layouts/first";
  import { api } from "../lib/api";
  import type { EmulatorRow } from "../lib/bindings/EmulatorRow";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { HomeRow } from "../lib/bindings/HomeRow";
  import type { Hero } from "../layouts/types";
  import { layoutFor } from "../layouts";
  import { collectionName } from "../lib/collections";
  import { missingEmulators, uncoveredSystems } from "../lib/emulators";
  import { ago, duration } from "../lib/format";
  import { plural, t } from "../lib/i18n";
  import { art, has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  const Layout = $derived(ui.homeScrolls ? Paged : layoutFor(ui.theme?.theme.layout));

  let rows = $state<HomeRow[]>([]);
  let failed = $state(false);
  /** What the focus is on. */
  let lit = $state<Hero | null>(null);
  /** By touch nothing is selected: the last game played stays shown. */
  const hero = $derived.by((): Hero | null => {
    const first = ui.touchOnly ? firstGame(rows) : null;
    return first ? { kind: "game", g: first.g } : lit;
  });
  let rowIndex = $state(-1);
  let offset = $state(0);
  let free = $state(false);
  let root = $state<HTMLElement>();
  let track = $state<HTMLElement>();
  let seenFav = 0;
  let assistant = $state<EmulatorRow[]>([]);
  let consoles = $state(0);
  let assistantDismissed = $state(false);

  const banner = $derived(assistant.length > 0 && !assistantDismissed);

  const games = $derived(new Map(rows.flatMap((r) => r.games.map((g) => [g.id, g] as const))));
  const systems = $derived(new Map(rows.flatMap((r) => r.systems.map((s) => [s.id, s] as const))));
  const cols = $derived(new Map(rows.flatMap((r) => r.collections.map((c) => [c.id, c] as const))));

  function storedAssistant(): boolean {
    try {
      return localStorage.getItem("gu.emu.assistant") === "1";
    } catch {
      return false;
    }
  }

  function dismissAssistant(): void {
    assistantDismissed = true;
    try {
      localStorage.setItem("gu.emu.assistant", "1");
    } catch {
      // Storage refused: the banner comes back next time.
    }
  }

  async function checkAssistant(): Promise<void> {
    if (assistantDismissed || storedAssistant()) return;
    try {
      const setup = await api.setupState();
      if (setup.steps.emulators === undefined) {
        // The first-run setup proposes the missing emulators itself, in order.
        assistant = [];
        return;
      }
      const list = await api.emulators();
      assistant = missingEmulators(list, ui.capabilities?.platform === "android");
      consoles = uncoveredSystems(list).length;
    } catch {
      assistant = [];
    }
  }

  async function installAll(): Promise<void> {
    dismissAssistant();
    const list = assistant;
    try {
      for (const r of list) await api.installEmulator(r.id);
      ui.notify(t("assistant.emu.started", { n: list.length }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function load() {
    try {
      rows = await api.homeRows();
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
    void checkAssistant();
  }

  // On start and after each import.
  $effect(() => {
    void ui.libraryVersion;
    void ui.homeVersion;
    void ui.collectionsVersion;
    void load();
  });

  // A favorite changed elsewhere: refresh, unless the focus is inside the favorites row.
  $effect(() => {
    const v = ui.favVersion;
    if (v === seenFav || ui.tab !== "home" || ui.pages.length) return;
    if (document.querySelector('.home .row[data-k="favorites"] .f')) return;
    seenFav = v;
    void load();
  });

  function continueSub(g: GameSummary): string {
    return [ago(g.lastPlayed), g.playtimeS ? t("playtime", { d: duration(g.playtimeS) }) : ""]
      .filter(Boolean)
      .join(" · ");
  }

  function rowTitle(r: HomeRow): string {
    if (r.kind === "collection" && r.collectionId !== null) {
      const c = cols.get(r.collectionId);
      if (c) return collectionName(c);
    }
    return r.title ?? t(`home.row.${r.kind}`, { name: r.subject ?? "" });
  }

  function onFocus(e: Event) {
    const d = (e.target as HTMLElement).dataset;
    if (d.g) {
      const g = games.get(Number(d.g));
      if (!g) return;
      lit = { kind: "game", g };
      const a = art(g, "backdrop");
      if (a) ui.backdrop = a;
      // On a phone or a tablet the page shows the last game played, not the one in focus: no video.
      ui.preview = !ui.homeScrolls && ui.previewsOn && has(g, "video") ? { id: g.id, delay: ui.previewDelay } : null;
    } else if (d.sys) {
      const s = systems.get(d.sys);
      if (!s) return;
      lit = { kind: "system", s };
      ui.preview = null;
      if (s.artGame !== null) ui.backdrop = { url: mediaUrl(s.artGame, "art", "backdrop"), soft: true };
    } else if (d.col) {
      const c = cols.get(Number(d.col));
      if (!c) return;
      lit = { kind: "collection", c };
      ui.preview = null;
      if (c.artGame !== null) ui.backdrop = { url: mediaUrl(c.artGame, "art", "backdrop"), soft: false };
    } else {
      ui.preview = null;
    }
  }

  // Row with the focus goes up to the anchor; rows above fade out (prototype homeAlign).
  function onAlign(e: Event) {
    const el = (e as CustomEvent<HTMLElement>).detail;
    if (!track) return;
    const list = [...track.querySelectorAll<HTMLElement>(":scope > .row")];
    const row = el.closest<HTMLElement>(".row");
    const idx = row ? list.indexOf(row) : -1;
    if (ui.homeScrolls) {
      // One page that scrolls: the row goes under the bar, the first one keeps the game shown above.
      if (el.closest(".bnav, .top")) return;
      const top = idx > 0 ? list[idx].offsetTop : 0;
      const h = track.clientHeight;
      const seen = idx > 0 && top > track.scrollTop + 60 && top + list[idx].offsetHeight < track.scrollTop + h - 120;
      if (seen) return;
      track.scrollTo({
        top: Math.max(0, top - (ui.format === "narrow" ? h * 0.36 : ui.tablet ? 96 : 60)),
        behavior: "smooth",
      });
      return;
    }
    if (free) return;
    offset = idx > 0 ? list[idx].offsetTop - list[0].offsetTop : 0;
    rowIndex = idx;
  }

  // Fingers scroll the rows, a pad moves them one by one: at the change nothing moves on screen.
  $effect(() => {
    const on = ui.touchOnly;
    void ui.format;
    untrack(() => {
      const shelf = track?.parentElement;
      if (ui.homeScrolls || !shelf || on === free) return;
      if (on) {
        const at = offset;
        free = true;
        offset = 0;
        void tick().then(() => (shelf.scrollTop = at));
      } else {
        offset = shelf.scrollTop;
        shelf.scrollTop = 0;
        free = false;
      }
    });
  });

  // By touch, the picture behind is the one of the game shown, not of the last one tapped.
  $effect(() => {
    if (!ui.touchOnly || hero?.kind !== "game" || ui.tab !== "home" || ui.pages.length) return;
    const a = art(hero.g, "backdrop");
    if (a) ui.backdrop = a;
  });

  $effect(() => {
    const r = root;
    const view = r?.closest<HTMLElement>(".view");
    if (!r || !view) return;
    r.addEventListener("gu-focus", onFocus);
    view.addEventListener("gu-align", onAlign);
    return () => {
      r.removeEventListener("gu-focus", onFocus);
      view.removeEventListener("gu-align", onAlign);
    };
  });
</script>

<div bind:this={root}>
  {#snippet notice()}
    <div class="panel emu-assistant" role="status">
      <p>{plural("assistant.emu.title", consoles)}</p>
      <div class="actions">
        <button class="fx btn" tabindex="-1" onclick={installAll}>{t("assistant.emu.install")}</button>
        <button class="fx btn" tabindex="-1" onclick={dismissAssistant}>{t("assistant.emu.later")}</button>
      </div>
    </div>
  {/snippet}
  {#if banner && !ui.homeScrolls}{@render notice()}{/if}
  <Layout
    {rows}
    {hero}
    {rowIndex}
    {offset}
    {free}
    bind:track
    {rowTitle}
    {continueSub}
    notice={banner ? notice : undefined}
  />

  {#if !rows.length}
    <div class="home-empty">
      {#if failed}
        <p>{t("error.load")}</p>
        <button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button>
      {:else if ui.importing}
        <p>{t("import.running")}</p>
      {:else}
        <p>
          {t(
            ui.mode === "kid"
              ? "empty.kid"
              : ui.capabilities?.platform === "android"
                ? "empty.library.android"
                : "empty.library",
          )}
        </p>
        {#if ui.mode === "full"}
          <!-- The two ways to fill an empty library, one press away (UX audit 2026-11-17). -->
          <div class="actions">
            <button class="fx btn" data-act="empty-setup" tabindex="-1" onclick={() => ui.open({ kind: "setup" })}>
              {t("setup.open")}
            </button>
            <button class="fx btn" data-act="empty-roots" tabindex="-1" onclick={() => ui.open({ kind: "roots" })}>
              {t("roots.add")}
            </button>
          </div>
        {/if}
      {/if}
    </div>
  {/if}
</div>
