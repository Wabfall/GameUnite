<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { collectionName } from "../lib/collections";
  import { plural, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";
  import OnScreenKeyboard from "../components/OnScreenKeyboard.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";

  const LIMIT = 60;
  let results = $state<GameSummary[]>([]);
  let systems = $state<SystemRow[]>([]);
  let cols = $state<CollectionRow[]>([]);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let root = $state<HTMLElement>();
  /** A suggestion was chosen: its button goes away, the focus goes to the first answer. */
  let toResults = false;

  function choose(s: string): void {
    toResults = true;
    ui.query = s;
  }

  async function focusResults(): Promise<void> {
    if (!toResults) return;
    toResults = false;
    await tick();
    const first = root?.querySelector<HTMLElement>(".grid .fx");
    if (first) ui.focusEl(first);
  }

  $effect(() => {
    void ui.libraryVersion;
    void ui.collectionsVersion;
    void api.systems().then((s) => (systems = s.filter((x) => x.gameCount > 0)));
    void api.collections().then((c) => (cols = c.filter((x) => x.gameCount > 0)));
  });

  $effect(() => {
    const q = ui.query.trim();
    clearTimeout(timer);
    if (!q) {
      results = [];
      return;
    }
    timer = setTimeout(async () => {
      try {
        const r = await api.search(q, 0, LIMIT);
        if (ui.query.trim() === q) results = r;
      } catch {
        results = [];
      }
      void focusResults();
    }, 120);
  });

  const norm = (s: string) =>
    s
      .normalize("NFD")
      .replace(/\p{Diacritic}/gu, "")
      .toLowerCase();
  const nq = $derived(norm(ui.query.trim()));
  // "ps2", "gc": the short code players type is the console's id, not always in its name.
  const sysHits = $derived(
    nq ? systems.filter((s) => s.id.startsWith(nq) || norm(s.name).includes(nq) || norm(s.fullName).includes(nq)) : [],
  );
  const colHits = $derived(nq ? cols.filter((c) => norm(collectionName(c)).includes(nq)) : []);
  const suggestions = $derived([
    ...new Set([
      ...[...cols]
        .sort((a, b) => b.gameCount - a.gameCount)
        .slice(0, 8)
        .map((c) => collectionName(c)),
      ...[...systems]
        .sort((a, b) => b.gameCount - a.gameCount)
        .slice(0, 4)
        .map((s) => s.name),
    ]),
  ]);
</script>

<div class="scroller" bind:this={root}>
  <div class="inner">
    {#if ui.padOnly}
      <div class="query">
        {#if ui.query}{ui.query}{:else}<span class="ph">{t("search.placeholder")}</span>{/if}<span class="caret"></span>
      </div>
      <OnScreenKeyboard value={ui.query} onchange={(v) => (ui.query = v)} />
    {:else}
      <!-- No pad: the system's keyboard (Android's, a PC's physical or touch keyboard) types here. -->
      <input
        class="query native"
        type="search"
        enterkeyhint="search"
        autocomplete="off"
        spellcheck="false"
        maxlength="40"
        placeholder={t("search.placeholder")}
        aria-label={t("search.placeholder")}
        bind:value={ui.query}
      />
    {/if}
    {#if !ui.query.trim()}
      <section class="sect">
        <h2>{t("search.suggestions")}</h2>
        <div class="chips">
          {#each suggestions as s (s)}
            <button class="fx chipb" tabindex="-1" onclick={() => choose(s)}>{s}</button>
          {/each}
        </div>
      </section>
    {:else}
      {#if sysHits.length || colHits.length}
        <section class="sect">
          <h2>{t("search.hits")}</h2>
          <div class="grid colls">
            {#each sysHits as s (s.id)}<SystemTile {s} />{/each}
            {#each colHits as c (c.id)}<CollectionTile {c} />{/each}
          </div>
        </section>
      {/if}
      <section class="sect">
        <h2>{plural("search.games", results.length, { n: results.length >= LIMIT ? `${LIMIT}+` : results.length })}</h2>
        {#if results.length}
          <div class="grid posters">
            {#each results as g (g.id)}<Poster {g} />{/each}
          </div>
        {:else}
          <div class="empty">{t("search.none", { q: ui.query.trim() })}</div>
        {/if}
      </section>
    {/if}
  </div>
</div>
