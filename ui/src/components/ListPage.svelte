<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { api } from "../lib/api";
  import type { GameFilter } from "../lib/bindings/GameFilter";
  import type { GameQuery } from "../lib/bindings/GameQuery";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { SortBy } from "../lib/bindings/SortBy";
  import {
    describeFilter,
    emptyFilter,
    mergeQuery,
    nextSort,
    PRESETS,
    presetOf,
    sortLabel,
    withPreset,
  } from "../lib/filters";
  import { plural, t } from "../lib/i18n";
  import { jumpFrom, letterMarks, markAt, type Mark } from "../lib/letters";
  import { registerList, unregisterList, type ListCtl } from "../lib/listctl";
  import { art } from "../lib/media";
  import { loadSystemNames, systemName } from "../lib/names.svelte";
  import { ui } from "../lib/ui.svelte";
  import LetterJump from "./LetterJump.svelte";
  import Poster from "./Poster.svelte";

  let {
    base,
    sorts,
    defaultSort,
    bySystem = false,
    head,
  }: {
    /** What the page is: a system, a collection, the favorites. */
    base: Partial<GameQuery>;
    sorts: SortBy[];
    defaultSort: SortBy;
    /** Favorites: one chip per system instead of the filter presets. */
    bySystem?: boolean;
    /** `(games shown, games of the page)` */
    head: Snippet<[GameSummary[], number]>;
  } = $props();

  const CHUNK = 120;
  const MAX = 10000;
  const FEW = 40;
  let list = $state<GameSummary[]>([]);
  let status = $state<"loading" | "ready" | "failed">("loading");
  let filter = $state<GameFilter>(emptyFilter());
  let sort = $state<SortBy>(untrack(() => defaultSort));
  let shown = $state(CHUNK);
  let counts = $state<Record<string, number>>({});
  let systemChips = $state<{ id: string; name: string; n: number }[]>([]);
  let root = $state<HTMLElement>();
  let focusIndex = $state(0);
  let big = $state<string | null>(null);
  let bigTimer: ReturnType<typeof setTimeout> | undefined;
  let loading: Promise<void> = Promise.resolve();
  /** When the finger last moved the list from the ruler. */
  let held = 0;

  const presets = $derived(bySystem ? PRESETS.slice(0, 1) : PRESETS);
  const preset = $derived(presetOf(filter));
  const custom = $derived(preset === null);
  const marks = $derived(sort === "name" ? letterMarks(list.map((g) => g.name)) : []);
  /** The letters along the edge. The favourites on a phone are few: they take the whole width. */
  const ruled = $derived(marks.length > 1 && !(ui.phone && bySystem && list.length <= FEW));
  const current = $derived(markAt(marks, focusIndex)?.letter ?? null);
  const sysNames = $derived(new Map(list.map((g) => [g.systemId, g.systemName] as const)));
  // A console without a result is not in the list, and its name is in the filter's.
  $effect(() => {
    if (filter.systems.some((id) => !sysNames.has(id))) void untrack(loadSystemNames);
  });
  const total = $derived(counts.all ?? list.length);

  let seq = 0;
  async function fetchList(): Promise<void> {
    const q = {
      ...mergeQuery($state.snapshot(base) as Partial<GameQuery>, $state.snapshot(filter) as GameFilter),
      sort,
      limit: MAX,
    };
    const mine = ++seq;
    // A list already shown stays while the new one loads: blanking it would drop the focused game
    // (and send the focus to the top) whenever the library changes, e.g. a scan that finishes.
    const refresh = status === "ready";
    if (!refresh) status = "loading";
    try {
      const r = await api.listGames(q);
      if (mine !== seq) return;
      list = r;
      shown = refresh ? Math.max(shown, CHUNK) : CHUNK;
      status = "ready";
    } catch {
      if (mine === seq) status = "failed";
    }
    await tick();
    ui.focusFirstIfNone();
  }

  async function fetchCounts(): Promise<void> {
    const b = $state.snapshot(base) as Partial<GameQuery>;
    const entries = await Promise.all(
      presets.map(
        async (p) => [p.id, await api.countGames(mergeQuery(b, withPreset(p.filter))).catch(() => 0)] as const,
      ),
    );
    counts = Object.fromEntries(entries);
    if (!bySystem) return;
    const all = await api.listGames({ ...b, limit: MAX }).catch(() => [] as GameSummary[]);
    const m = new Map<string, { name: string; n: number }>();
    for (const g of all) m.set(g.systemId, { name: g.systemName, n: (m.get(g.systemId)?.n ?? 0) + 1 });
    systemChips = [...m].sort((a, b) => b[1].n - a[1].n).map(([id, c]) => ({ id, ...c }));
  }

  // A collection page also follows collection edits (a game removed from it…).
  $effect(() => {
    void [base, filter, sort, ui.libraryVersion, base.collection !== undefined ? ui.collectionsVersion : 0];
    untrack(() => (loading = fetchList()));
  });
  $effect(() => {
    void [base, ui.libraryVersion, base.collection !== undefined ? ui.collectionsVersion : 0];
    untrack(() => void fetchCounts());
  });

  function setFilter(f: GameFilter): void {
    filter = f;
  }

  function setSort(s: SortBy): void {
    sort = s;
  }

  function surprise(): void {
    if (!list.length) return void ui.surprise(null);
    const g = list[Math.floor(Math.random() * list.length)];
    void ui.open({ kind: "game", id: g.id });
  }

  function flash(letter: string): void {
    big = letter;
    clearTimeout(bigTimer);
    bigTimer = setTimeout(() => (big = null), 800);
  }

  async function goTo(index: number): Promise<void> {
    shown = Math.max(shown, (Math.floor(index / CHUNK) + 1) * CHUNK);
    await tick();
    const el = root?.querySelector<HTMLElement>(`.grid [data-i="${index}"]`);
    if (el) ui.focusEl(el);
    const m = markAt(marks, index);
    if (m) flash(m.letter);
  }

  /** By touch: the list follows the finger on the ruler, nothing gets selected. */
  async function slideTo(m: Mark): Promise<void> {
    shown = Math.max(shown, (Math.floor(m.index / CHUNK) + 1) * CHUNK);
    focusIndex = m.index;
    await tick();
    const el = root?.querySelector<HTMLElement>(`.grid [data-i="${m.index}"]`);
    if (!el || !root) return;
    root.scrollTop += el.getBoundingClientRect().top - (ui.format === "pocket" ? 24 : 92);
    // The end of the list stops the scroll before the letter reaches the top.
    held = performance.now();
  }

  /** By touch, the letter shown is the one of the first covers in sight. */
  function readTop(): void {
    if (!ui.touchOnly || sort !== "name" || performance.now() - held < 200) return;
    const cells = root?.querySelector(".grid.posters")?.children;
    if (!cells?.length) return;
    let [lo, hi] = [0, cells.length - 1];
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (cells[mid].getBoundingClientRect().bottom > 100) hi = mid;
      else lo = mid + 1;
    }
    focusIndex = lo;
  }

  function jump(dir: -1 | 1): void {
    if (sort !== "name") {
      ui.notify(t("letters.need_name"));
      return;
    }
    const target = jumpFrom(marks, focusIndex, dir);
    if (target !== null) void goTo(target);
  }

  async function byName(): Promise<string[]> {
    if (sort !== "name") {
      sort = "name";
      await tick();
      await loading;
    }
    return marks.map((m) => m.letter);
  }

  async function jumpTo(letter: string): Promise<void> {
    await byName();
    const m = marks.find((x) => x.letter === letter);
    if (m) await goTo(m.index);
  }

  const ctl: ListCtl = {
    get base() {
      return base;
    },
    get filter() {
      return filter;
    },
    get sort() {
      return sort;
    },
    get sorts() {
      return sorts;
    },
    get count() {
      return list.length;
    },
    setFilter,
    setSort,
    surprise,
    jump,
    byName,
    jumpTo,
  };

  const openFilters = () => void ui.openModal({ kind: "filter", ctl });

  $effect(() => {
    const view = root?.closest(".view");
    if (!view) return;
    registerList(view, ctl);
    return () => unregisterList(view);
  });

  function more() {
    if (shown < list.length) shown += CHUNK;
  }

  function onScroll(e: Event) {
    const s = e.currentTarget as HTMLElement;
    if (s.scrollTop + s.clientHeight > s.scrollHeight - 800) more();
    readTop();
  }

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const d = (e.target as HTMLElement).dataset;
      ui.letters = sort === "name";
      if (d.i) {
        focusIndex = Number(d.i);
        if (focusIndex > shown - 30) more();
      }
      if (d.g) {
        const g = list.find((x) => x.id === Number(d.g));
        const a = g ? art(g, "backdrop") : null;
        if (a) ui.backdrop = { url: a.url, soft: true };
      }
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" class:lettered={ruled} class:favs={bySystem} bind:this={root} onscroll={onScroll}>
  <div class="inner">
    <header class="p-head">
      {@render head(list, total)}
      <div class="meta">
        <span class="sort-line">{t("sort.label", { sort: sortLabel(sort) })}</span>
        {#if custom}<span class="dot">
            {t("filter.label", { desc: describeFilter(filter, (id) => sysNames.get(id) ?? systemName(id)) })}
          </span>{/if}
        {#if preset !== "all" && status === "ready"}<span class="dot">{plural("meta.games", list.length)}</span>{/if}
      </div>
    </header>
    <div class="chips line">
      {#each presets as p (p.id)}
        {#if p.id === "all" || (counts[p.id] ?? 0) > 0}
          <button
            class="fx chipb"
            class:on={preset === p.id}
            aria-pressed={preset === p.id}
            tabindex="-1"
            onclick={() => setFilter(withPreset(p.filter))}
          >
            {t(p.label)} <small>{counts[p.id] ?? ""}</small>
          </button>
        {/if}
      {/each}
      {#each systemChips as s (s.id)}
        <button
          class="fx chipb"
          class:on={preset === `sys:${s.id}`}
          aria-pressed={preset === `sys:${s.id}`}
          tabindex="-1"
          onclick={() => setFilter(withPreset({ systems: [s.id] }))}
        >
          {s.name} <small>{s.n}</small>
        </button>
      {/each}
      {#if custom}
        <button class="fx chipb on" tabindex="-1" onclick={openFilters}>
          {t("filter.custom")} <small>{list.length}</small>
        </button>
      {/if}
      <button class="fx chipb" tabindex="-1" onclick={() => setSort(nextSort(sorts, sort))}>
        {t("sort.label", { sort: sortLabel(sort) })}
      </button>
      <button class="fx chipb" tabindex="-1" onclick={openFilters}>{t("filter.more")}</button>
      <button class="fx chipb" tabindex="-1" onclick={surprise}>⚄ {t("surprise")}</button>
    </div>
    {#if status === "failed"}
      <div class="empty">
        {t("error.load")}
        <button class="fx chipb" tabindex="-1" onclick={() => (loading = fetchList())}>{t("error.retry")}</button>
      </div>
    {:else if status === "ready" && list.length}
      <div class="grid posters">
        {#each list.slice(0, shown) as g, i (g.id)}<Poster {g} index={i} />{/each}
      </div>
    {:else if status === "ready"}
      <div class="empty">
        {t(custom ? "page.empty.filter" : "page.empty")}
        {#if custom}<button class="fx chipb" tabindex="-1" onclick={() => setFilter(emptyFilter())}>
            {t("filter.clear")}
          </button>{/if}
      </div>
    {/if}
  </div>
  {#if !bySystem}
    <!-- Last in the page: a pad starts on a game. -->
    <button class="fx page-opts" tabindex="-1" aria-label={t("hint.menu")} onclick={() => ui.sendNav?.("menu")}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 7h14M5 12h14M5 17h14" /></svg>
    </button>
  {/if}
  <LetterJump marks={ruled ? marks : []} {current} {big} pick={(m) => void slideTo(m)} />
</div>
