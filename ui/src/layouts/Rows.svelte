<script lang="ts">
  import FavButton from "../components/FavButton.svelte";
  import GameStats from "../components/GameStats.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import RowTitle from "../components/RowTitle.svelte";
  import { collectionName } from "../lib/collections";
  import { ago, gameLine, gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GameMeta from "../components/GameMeta.svelte";
  import HomeLane from "../components/HomeLane.svelte";
  import type { LayoutProps } from "./types";

  let { rows, hero, rowIndex, offset, free, track = $bindable(), rowTitle, continueSub }: LayoutProps = $props();
  /** How far a finger scrolled: the game shown goes up with the rows. */
  let y = $state(0);
</script>

<div class="shelf" class:tv-rows={ui.roomy} class:free onscroll={(e) => (y = e.currentTarget.scrollTop)}>
  <div class="track" bind:this={track} style:transform={free ? undefined : `translateY(${-offset}px)`}>
    {#each rows as r, i (`${r.kind}:${i}`)}
      <section class="row" class:above={!free && i < rowIndex} class:cur={!free && i === rowIndex} data-k={r.kind}>
        {#if ui.roomy}<RowTitle {r} title={rowTitle(r)} />{:else}<h2>{rowTitle(r)}</h2>{/if}
        <HomeLane {r} continueSub={ui.roomy ? (g) => ago(g.lastPlayed) : continueSub} />
      </section>
    {/each}
  </div>
</div>

<!-- After the rows: a pad starts on the first game, and goes up to Play. Under the first row its
     buttons are out of reach, A on a game does the same. -->
<div
  class="hero"
  class:playing={ui.previewPlaying}
  class:past={!free && rowIndex > 0}
  data-of={hero?.kind === "game" ? hero.g.name : undefined}
  style:transform={free ? `translateY(${-y}px)` : undefined}
>
  {#if hero?.kind === "game"}
    {#key hero.g.id}
      <GameLogo g={hero.g} trim={ui.roomy} />
      {#if ui.roomy}<p class="nline">{gameLine(hero.g)}</p>{:else}<GameMeta g={hero.g} />{/if}
      {#if hero.g.excerpt}<p class="blurb">{hero.g.excerpt}</p>{/if}
    {/key}
    {#if ui.roomy}
      <div class="nact">
        <PlayButton g={hero.g} />
        {#if ui.mode === "full"}<FavButton g={hero.g} />{/if}
        <GameStats g={hero.g} wait={400} />
      </div>
    {/if}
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
