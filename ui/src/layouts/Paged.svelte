<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import type { GameProgress } from "../lib/bindings/GameProgress";
  import type { HomeRow } from "../lib/bindings/HomeRow";
  import { ago, duration, players, stars } from "../lib/format";
  import { t } from "../lib/i18n";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import FavButton from "../components/FavButton.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import HomeLane from "../components/HomeLane.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { firstGame, withoutFirst } from "./first";
  import type { LayoutProps } from "./types";

  // Phones and tablets: one page that scrolls, the last game played at its top (D54).
  let { rows, track = $bindable(), rowTitle, notice }: LayoutProps = $props();
  // The game at the top is the first of the Continue row, else of the first game row: it does not
  // change while a lane scrolls or a pad moves.
  const first = $derived(firstGame(rows));
  const g = $derived(first?.g);
  const back = $derived(g ? art(g, "backdrop") : null);
  // It is not said twice.
  const below = $derived(withoutFirst(rows));

  let cheevos = $state<{ id: number; p: GameProgress } | null>(null);
  // Only a tablet has the room to say them.
  $effect(() => {
    const id = ui.tablet ? g?.id : undefined;
    void ui.libraryVersion;
    untrack(() => {
      if (id === undefined) return;
      api
        .gameCheevos(id, false)
        .then((p) => (cheevos = p ? { id, p } : null))
        .catch(() => (cheevos = null));
    });
  });
  const progress = $derived(cheevos && cheevos.id === g?.id && cheevos.p.total ? cheevos.p : null);

  const line = $derived.by(() => {
    if (!g) return "";
    const more = ui.tablet
      ? [g.year ? String(g.year) : "", g.genre, players(g.playersMax), g.rating ? `★ ${stars(g.rating)}` : ""]
      : [ago(g.lastPlayed) || g.genre];
    return [g.systemName, ...more].filter(Boolean).join(" · ");
  });
  /** Only what is known: a game never played has none. */
  const stats = $derived.by((): [string, string][] => {
    if (!g || !ui.tablet) return [];
    const all: [string, string][] = [
      [t("fact.last_played"), ago(g.lastPlayed)],
      [t("fact.playtime"), duration(g.playtimeS)],
      [t("fact.launched"), g.playCount ? t("fact.launched_n", { n: g.playCount }) : ""],
    ];
    return all.filter(([, v]) => v);
  });

  /** Where the title of a row leads: all of what it shows a part of. */
  function all(r: HomeRow): (() => void) | null {
    if (r.kind === "favorites") return () => void ui.switchTab("favorites", true);
    if (r.kind === "systems") return () => void ui.switchTab("systems", true);
    if (r.kind === "collections") return () => void ui.switchTab("collections", true);
    if ((r.total ?? 0) <= r.games.length) return null;
    const { collectionId, systemId } = r;
    if (collectionId !== null) return () => void ui.open({ kind: "collection", id: collectionId });
    if (systemId !== null) return () => void ui.open({ kind: "system", id: systemId });
    return null;
  }
</script>

<div class="scroller paged-home" bind:this={track}>
  {#if g}
    <section class="nfeature">
      {#if back}<div class="nart"><img class:soft={back.soft} src={back.url} alt="" /></div>{/if}
      <button
        class="fx ncover-btn"
        data-g={g.id}
        data-name={g.name}
        tabindex="-1"
        aria-label={g.name}
        onclick={() => ui.open({ kind: "game", id: g.id })}
      ></button>
      {#key g.id}<GameLogo {g} trim />{/key}
      <p class="nline">{line}</p>
      {#if ui.tablet && g.excerpt}<p class="blurb">{g.excerpt}</p>{/if}
      <div class="nact">
        <PlayButton {g} />
        {#if ui.mode === "full" && ui.format !== "pocket"}<FavButton {g} />{/if}
        {#if stats.length || progress}
          <dl class="nstats">
            {#each stats as [k, v] (k)}<div>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>{/each}
            {#if progress}
              <div>
                <dt>{t("cheevos.title")}</dt>
                <dd>
                  {t("cheevos.count", { earned: progress.earned, total: progress.total })}
                  <i aria-hidden="true"><b style:width="{(progress.earned / progress.total) * 100}%"></b></i>
                </dd>
              </div>
            {/if}
          </dl>
        {/if}
      </div>
    </section>
  {/if}
  {@render notice?.()}
  {#each below as r, i (`${r.kind}:${i}`)}
    {@const go = all(r)}
    <section class="row nrow" data-k={r.kind}>
      <h2>
        {#if go}
          <!-- For a finger; a pad has the tabs and the tile at the end of the row. -->
          <button class="row-all" tabindex="-1" onclick={go}>
            {rowTitle(r)}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5l7 7-7 7" /></svg>
          </button>
        {:else}{rowTitle(r)}{/if}
      </h2>
      <HomeLane {r} continueSub={(x) => ago(x.lastPlayed)} />
    </section>
  {/each}
</div>
