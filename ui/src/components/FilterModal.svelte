<script lang="ts">
  import { api } from "../lib/api";
  import type { GameFilter } from "../lib/bindings/GameFilter";
  import type { GenreCount } from "../lib/bindings/GenreCount";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { emptyFilter, mergeQuery, PLAYERS, RATINGS, sortLabel, stars } from "../lib/filters";
  import { plural, t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "filter" }> } = $props();
  const ctl = $derived(m.ctl);
  let genres = $state<GenreCount[]>([]);
  let systems = $state<SystemRow[]>([]);
  let count = $state<number | null>(null);

  const f = $derived(ctl.filter);
  const snap = (): GameFilter => $state.snapshot(ctl.filter) as GameFilter;

  $effect(() => {
    const b = $state.snapshot(ctl.base);
    void api
      .genres(b)
      .then((g) => (genres = g.slice(0, 24)))
      .catch(() => (genres = []));
    if (!b.system)
      void api
        .systems()
        .then((s) => (systems = s.filter((x) => x.gameCount > 0)))
        .catch(() => (systems = []));
  });

  $effect(() => {
    const q = mergeQuery($state.snapshot(ctl.base), $state.snapshot(f) as GameFilter);
    void api
      .countGames(q)
      .then((n) => (count = n))
      .catch(() => (count = null));
  });

  const set = (patch: Partial<GameFilter>) => ctl.setFilter({ ...snap(), ...patch });
  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

  async function editText() {
    const c = ctl;
    await ui.askText(t("filter.text.title"), f.text ?? "", async (v) => {
      c.setFilter({ ...($state.snapshot(c.filter) as GameFilter), text: v || null });
      await ui.openModal({ kind: "filter", ctl: c });
    });
  }

  async function save() {
    const filter = snap();
    const sort = ctl.sort;
    await ui.askText(t("filter.save.title"), "", async (name) => {
      try {
        await api.saveFilter(name, filter, sort);
        ui.collectionsVersion++;
        ui.notify(t("filter.saved", { name }));
        await ui.closeModal();
      } catch (e) {
        ui.notify(ui.errorText(e));
      }
    });
  }
</script>

<div class="panel filter-modal" role="dialog" aria-modal="true" aria-label={t("filter.title")}>
  <div class="filter-body">
    <section>
      <h3>{t("filter.sort")}</h3>
      <div class="chips">
        {#each ctl.sorts as s (s)}
          <button
            class="fx chipb"
            class:on={ctl.sort === s}
            aria-pressed={ctl.sort === s}
            tabindex="-1"
            onclick={() => ctl.setSort(s)}
          >
            {sortLabel(s)}
          </button>
        {/each}
      </div>
    </section>

    {#if genres.length}
      <section>
        <h3>{t("filter.genres")}</h3>
        <div class="chips">
          {#each genres as g (g.name)}
            <button
              class="fx chipb"
              class:on={f.genres.includes(g.name)}
              aria-pressed={f.genres.includes(g.name)}
              tabindex="-1"
              onclick={() => set({ genres: toggle(f.genres, g.name) })}
            >
              {g.name} <small>{g.count}</small>
            </button>
          {/each}
        </div>
      </section>
    {/if}

    <section>
      <h3>{t("filter.players")}</h3>
      <div class="chips">
        {#each PLAYERS as p (p)}
          <button
            class="fx chipb"
            class:on={f.minPlayers === p}
            aria-pressed={f.minPlayers === p}
            tabindex="-1"
            onclick={() => set({ minPlayers: p })}
          >
            {p === null ? t("filter.any") : t("filter.n_min", { n: p })}
          </button>
        {/each}
      </div>
    </section>

    <section>
      <h3>{t("filter.rating")}</h3>
      <div class="chips">
        {#each RATINGS as r (r)}
          <button
            class="fx chipb"
            class:on={f.minRating === r}
            aria-pressed={f.minRating === r}
            tabindex="-1"
            onclick={() => set({ minRating: r })}
          >
            {r === null ? t("filter.any") : t("filter.rating_min", { n: stars(r) })}
          </button>
        {/each}
      </div>
    </section>

    {#if systems.length}
      <section>
        <h3>{t("filter.systems")}</h3>
        <div class="chips">
          {#each systems as s (s.id)}
            <button
              class="fx chipb"
              class:on={f.systems.includes(s.id)}
              aria-pressed={f.systems.includes(s.id)}
              tabindex="-1"
              onclick={() => set({ systems: toggle(f.systems, s.id) })}
            >
              {s.name}
            </button>
          {/each}
        </div>
      </section>
    {/if}

    <section>
      <h3>{t("filter.other")}</h3>
      <div class="chips">
        <button
          class="fx chipb"
          class:on={f.favoritesOnly}
          aria-pressed={f.favoritesOnly}
          tabindex="-1"
          onclick={() => set({ favoritesOnly: !f.favoritesOnly })}
        >
          {t("filter.favorites")}
        </button>
        <button
          class="fx chipb"
          class:on={f.neverPlayed}
          aria-pressed={f.neverPlayed}
          tabindex="-1"
          onclick={() => set({ neverPlayed: !f.neverPlayed })}
        >
          {t("filter.never")}
        </button>
        <button class="fx chipb" class:on={!!f.text} aria-pressed={!!f.text} tabindex="-1" onclick={editText}>
          {f.text ? t("filter.text", { text: f.text }) : t("filter.text.none")}
        </button>
        {#if ui.mode === "full"}<button class="fx chipb" tabindex="-1" onclick={save}>{t("filter.save")}</button>{/if}
      </div>
    </section>
  </div>

  <button class="fx btn cta" data-act="show" tabindex="-1" onclick={() => ui.closeModal()}>
    {count === null ? t("common.close") : plural("filter.show", count)}
  </button>

  <!-- Shown at the top; last here, so that a pad starts on the first choice and not on "Clear". -->
  <header>
    <h2>{t("filter.title")}</h2>
    <button class="fx chipb plain" data-act="clear" tabindex="-1" onclick={() => ctl.setFilter(emptyFilter())}>
      {t("filter.reset")}
    </button>
  </header>
</div>
