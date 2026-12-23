<script lang="ts">
  import { collectionName } from "../lib/collections";
  import { gamesCount } from "../lib/format";
  import HomeLane from "../components/HomeLane.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import type { LayoutProps } from "./types";

  // A phone held sideways: one page that scrolls, the game shown first with its Play button.
  let { rows, hero, track = $bindable(), rowTitle, continueSub, notice }: LayoutProps = $props();
</script>

<div class="scroller pocket-home" bind:this={track}>
  {#each rows as r, i (`${r.kind}:${i}`)}
    <section class="row" data-k={r.kind}>
      <h2>{rowTitle(r)}</h2>
      <HomeLane {r} {continueSub} />
    </section>
  {/each}
  <!-- After the rows for the pad, which starts on the first game; drawn above them. -->
  <section class="phero">
    {#if hero?.kind === "game"}
      {#key hero.g.id}
        <div class="hero-name">{hero.g.name}</div>
        <p>{[hero.g.systemName, continueSub(hero.g) || hero.g.genre].filter(Boolean).join(" · ")}</p>
      {/key}
      <PlayButton g={hero.g} />
    {:else if hero?.kind === "system"}
      <div class="hero-name">{hero.s.name}</div>
      <p>{gamesCount(hero.s.gameCount)}</p>
    {:else if hero?.kind === "collection"}
      <div class="hero-name">{collectionName(hero.c)}</div>
      <p>{gamesCount(hero.c.gameCount)}</p>
    {/if}
  </section>
  {@render notice?.()}
</div>
