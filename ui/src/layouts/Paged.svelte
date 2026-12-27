<script lang="ts">
  import { gameLabel } from "../lib/a11y";
  import { ago, gameLine, lineOf } from "../lib/format";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import FavButton from "../components/FavButton.svelte";
  import GameLine from "../components/GameLine.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GameStats from "../components/GameStats.svelte";
  import HomeLane from "../components/HomeLane.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import RowTitle from "../components/RowTitle.svelte";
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

  const line = $derived(g ? (ui.tablet ? gameLine(g) : lineOf([ago(g.lastPlayed) || g.genre])) : "");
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
        aria-label={gameLabel(g, ui.isFav(g))}
        onclick={() => ui.open({ kind: "game", id: g.id })}
      ></button>
      {#key g.id}<GameLogo {g} trim />{/key}
      <GameLine {g} rest={line} />
      {#if ui.tablet && g.excerpt}<p class="blurb">{g.excerpt}</p>{/if}
      <div class="nact">
        <PlayButton {g} />
        {#if ui.mode === "full" && ui.format !== "pocket"}<FavButton {g} />{/if}
        {#if ui.tablet}<GameStats {g} />{/if}
      </div>
    </section>
  {/if}
  {@render notice?.()}
  {#each below as r, i (`${r.kind}:${i}`)}
    <section class="row nrow" data-k={r.kind} aria-label={rowTitle(r)}>
      <RowTitle {r} title={rowTitle(r)} />
      <HomeLane {r} />
    </section>
  {/each}
</div>
