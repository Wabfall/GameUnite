<script lang="ts">
  import { t } from "../lib/i18n";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import HomeLane from "../components/HomeLane.svelte";
  import PlayButton from "../components/PlayButton.svelte";
  import { firstGame, withoutFirst } from "./first";
  import type { LayoutProps } from "./types";

  let { rows, track = $bindable(), rowTitle, continueSub, notice }: LayoutProps = $props();
  // The card is pinned to the first game of the Continue row, else of the first game row: it does
  // not change while a lane scrolls.
  const first = $derived(firstGame(rows));
  const g = $derived(first?.g);
  const back = $derived(g ? art(g, "backdrop") : null);
  // The game on the card is not said twice.
  const below = $derived(withoutFirst(rows));
</script>

<div class="scroller narrow-home" bind:this={track}>
  {@render notice?.()}
  {#if g && first}
    <section class="nfeature">
      {#if back}<img class="nart" class:soft={back.soft} src={back.url} alt="" />{/if}
      <button
        class="fx ncover-btn"
        data-g={g.id}
        data-name={g.name}
        tabindex="-1"
        aria-label={g.name}
        onclick={() => ui.open({ kind: "game", id: g.id })}
      ></button>
      <div class="ntext">
        <!-- "Continue" only for a game already played; otherwise the row it comes from. -->
        <span class="nresume">{first.row.kind === "continue" ? t("home.resume") : rowTitle(first.row)}</span>
        <span class="nname">{g.name}</span>
        <span class="nsys">{[g.systemName, continueSub(g)].filter(Boolean).join(" · ")}</span>
      </div>
      <PlayButton {g} />
    </section>
  {/if}
  {#each below as r, i (`${r.kind}:${i}`)}
    <section class="row nrow" data-k={r.kind}>
      <h2>{rowTitle(r)}</h2>
      <HomeLane {r} {continueSub} />
    </section>
  {/each}
</div>
