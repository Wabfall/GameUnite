<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import type { EmulatorRow } from "../lib/bindings/EmulatorRow";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { HomeRow } from "../lib/bindings/HomeRow";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { collectionName } from "../lib/collections";
  import { rowState } from "../lib/emulators";
  import { ago, duration, gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import { art, has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GameMeta from "../components/GameMeta.svelte";
  import MoreTile from "../components/MoreTile.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";
  import Wide from "../components/Wide.svelte";

  type Hero =
    | { kind: "game"; g: GameSummary }
    | { kind: "system"; s: SystemRow }
    | { kind: "collection"; c: CollectionRow };

  let rows = $state<HomeRow[]>([]);
  let failed = $state(false);
  let hero = $state<Hero | null>(null);
  let rowIndex = $state(-1);
  let offset = $state(0);
  let root = $state<HTMLElement>();
  let track = $state<HTMLElement>();
  let seenFav = 0;
  let assistant = $state<EmulatorRow[]>([]);
  let assistantDismissed = $state(false);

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
      assistant = list.filter((r) => r.systems.length > 0 && rowState(r) === "absent" && r.policy === "direct");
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
      hero = { kind: "game", g };
      const a = art(g, "backdrop");
      if (a) ui.backdrop = a;
      ui.preview = ui.previewsOn && has(g, "video") ? { id: g.id, delay: ui.previewDelay } : null;
    } else if (d.sys) {
      const s = systems.get(d.sys);
      if (!s) return;
      hero = { kind: "system", s };
      ui.preview = null;
      if (s.artGame !== null) ui.backdrop = { url: mediaUrl(s.artGame, "art", "backdrop"), soft: true };
    } else if (d.col) {
      const c = cols.get(Number(d.col));
      if (!c) return;
      hero = { kind: "collection", c };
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
    offset = idx > 0 ? list[idx].offsetTop - list[0].offsetTop : 0;
    rowIndex = idx;
  }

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
  {#if assistant.length && !assistantDismissed}
    <div
      class="panel"
      role="status"
      style="position: absolute; z-index: 5; top: calc(env(safe-area-inset-top, 0px) + 92px); left: var(--gl); width: min(560px, 80vw); max-height: none; padding: 18px 22px; flex-direction: row; align-items: center; justify-content: space-between; gap: 16px;"
    >
      <p style="margin: 0">{t("assistant.emu.title", { n: assistant.length })}</p>
      <div class="actions" style="flex: none">
        <button class="fx btn" tabindex="-1" onclick={installAll}>{t("assistant.emu.install")}</button>
        <button class="fx btn" tabindex="-1" onclick={dismissAssistant}>{t("assistant.emu.later")}</button>
      </div>
    </div>
  {/if}
  <div class="hero" class:playing={ui.previewPlaying}>
    {#if hero?.kind === "game"}
      {#key hero.g.id}
        <GameLogo g={hero.g} />
        <GameMeta g={hero.g} />
        {#if hero.g.excerpt}<p class="blurb">{hero.g.excerpt}</p>{/if}
      {/key}
    {:else if hero?.kind === "system"}
      {#key hero.s.id}
        <div class="hero-name">{hero.s.name}</div>
        <div class="meta">
          {#if hero.s.manufacturer}<span class="chip">{hero.s.manufacturer}</span>{/if}
          {#if hero.s.year}<span class="dot">{hero.s.year}</span>{/if}
          <span class="dot">{gamesCount(hero.s.gameCount)}</span>
        </div>
      {/key}
    {:else if hero?.kind === "collection"}
      {#key hero.c.id}
        <div class="hero-name">{collectionName(hero.c)}</div>
        <div class="meta">
          <span class="chip">{t("meta.collection")}</span>
          <span class="dot">{gamesCount(hero.c.gameCount)}</span>
        </div>
      {/key}
    {/if}
  </div>

  <div class="shelf">
    <div class="track" bind:this={track} style:transform="translateY({-offset}px)">
      {#each rows as r, i (`${r.kind}:${i}`)}
        <section class="row" class:above={i < rowIndex} class:cur={i === rowIndex} data-k={r.kind}>
          <h2>{rowTitle(r)}</h2>
          <div class="lane">
            {#if r.kind === "systems"}
              {#each r.systems as s (s.id)}<SystemTile {s} />{/each}
            {:else if r.kind === "collections"}
              {#each r.collections as c (c.id)}<CollectionTile {c} />{/each}
            {:else}
              {#each r.games as g (g.id)}
                {#if r.shape === "wide"}
                  <Wide {g} sub={r.kind === "continue" ? continueSub(g) : undefined} />
                {:else}
                  <Poster {g} />
                {/if}
              {/each}
              {#if r.kind === "favorites" && r.total}
                <MoreTile label={t("tile.more.favorites", { n: r.total })} onclick={() => ui.switchTab("favorites", true)} />
              {/if}
              {#if r.collectionId !== null && (r.total ?? 0) > r.games.length}
                {@const id = r.collectionId}
                <MoreTile label={t("tile.more.all", { n: r.total ?? 0 })} onclick={() => ui.open({ kind: "collection", id })} />
              {/if}
              {#if r.systemId !== null && (r.total ?? 0) > r.games.length}
                {@const id = r.systemId}
                <MoreTile label={t("tile.more.all", { n: r.total ?? 0 })} onclick={() => ui.open({ kind: "system", id })} />
              {/if}
            {/if}
          </div>
        </section>
      {/each}
    </div>
  </div>

  {#if !rows.length}
    <div class="home-empty">
      {#if failed}
        <p>{t("error.load")}</p>
        <button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button>
      {:else if ui.importing}
        <p>{t("import.running")}</p>
      {:else}
        <p>{t("empty.library")}</p>
      {/if}
    </div>
  {/if}
</div>
