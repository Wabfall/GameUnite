<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { locale, t } from "../lib/i18n";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import Poster from "./Poster.svelte";

  let {
    load,
    bySystem = false,
    head,
  }: { load: () => Promise<GameSummary[]>; bySystem?: boolean; head: Snippet<[GameSummary[]]> } = $props();

  const CHUNK = 120;
  let all = $state<GameSummary[]>([]);
  let status = $state<"loading" | "ready" | "failed">("loading");
  let filter = $state("all");
  let shown = $state(CHUNK);
  let root = $state<HTMLElement>();

  async function fetchAll() {
    status = "loading";
    try {
      all = await load();
      status = "ready";
    } catch {
      status = "failed";
    }
    await tick();
    ui.focusFirstIfNone();
  }
  $effect(() => {
    void fetchAll();
  });

  const rating = (g: GameSummary) => g.rating ?? 0;
  const byRating = (a: GameSummary, b: GameSummary) => rating(b) - rating(a);
  const SORTS: Record<string, { label: string; f: (l: GameSummary[]) => GameSummary[] }> = {
    all: { label: "filter.all", f: (l) => [...l].sort((a, b) => Number(ui.isFav(b)) - Number(ui.isFav(a)) || byRating(a, b)) },
    fav: { label: "filter.favorites", f: (l) => l.filter((g) => ui.isFav(g)).sort(byRating) },
    top: { label: "filter.top", f: (l) => l.filter((g) => rating(g) >= 0.8).sort(byRating) },
    recent: { label: "filter.recent", f: (l) => [...l].sort((a, b) => (b.year ?? 0) - (a.year ?? 0)) },
    az: { label: "filter.az", f: (l) => [...l].sort((a, b) => a.name.localeCompare(b.name, locale())) },
    never: { label: "filter.never", f: (l) => l.filter((g) => !g.lastPlayed && !g.playCount).sort(byRating) },
  };

  const chips = $derived.by(() => {
    if (bySystem) {
      const counts = new Map<string, { name: string; n: number }>();
      for (const g of all) counts.set(g.systemId, { name: g.systemName, n: (counts.get(g.systemId)?.n ?? 0) + 1 });
      return [
        { id: "all", label: t("filter.all"), n: all.length },
        ...[...counts].sort((a, b) => b[1].n - a[1].n).map(([id, c]) => ({ id, label: c.name, n: c.n })),
      ];
    }
    return Object.entries(SORTS)
      .map(([id, s]) => ({ id, label: t(s.label), n: s.f(all).length }))
      .filter((c) => c.n > 0 || c.id === "all");
  });

  const list = $derived(
    bySystem ? (filter === "all" ? all : all.filter((g) => g.systemId === filter)) : (SORTS[filter] ?? SORTS.all).f(all),
  );

  function setFilter(id: string) {
    filter = id;
    shown = CHUNK;
  }

  function more() {
    if (shown < list.length) shown += CHUNK;
  }

  function onScroll(e: Event) {
    const s = e.currentTarget as HTMLElement;
    if (s.scrollTop + s.clientHeight > s.scrollHeight - 800) more();
  }

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const d = (e.target as HTMLElement).dataset;
      if (d.i && Number(d.i) > shown - 30) more();
      if (d.g) {
        const g = all.find((x) => x.id === Number(d.g));
        const a = g ? art(g, "backdrop") : null;
        if (a) ui.backdrop = { url: a.url, soft: true };
      }
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root} onscroll={onScroll}>
  <div class="inner">
    <header class="p-head">{@render head(all)}</header>
    {#if status === "ready" && all.length}
      <div class="chips">
        {#each chips as c (c.id)}
          <button class="fx chipb" class:on={filter === c.id} data-filter={c.id} tabindex="-1" onclick={() => setFilter(c.id)}>
            {c.label} <small>{c.n}</small>
          </button>
        {/each}
      </div>
    {/if}
    {#if status === "failed"}
      <div class="empty">
        {t("error.load")}
        <button class="fx chipb" tabindex="-1" onclick={fetchAll}>{t("error.retry")}</button>
      </div>
    {:else if status === "ready" && list.length}
      <div class="grid posters">
        {#each list.slice(0, shown) as g, i (g.id)}<Poster {g} index={i} />{/each}
      </div>
    {:else if status === "ready"}
      <div class="empty">{t("page.empty")}</div>
    {/if}
  </div>
</div>
