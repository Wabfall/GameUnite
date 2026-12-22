<script lang="ts">
  import { t } from "../lib/i18n";
  import { has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";
  import MoreTile from "../components/MoreTile.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";
  import Wide from "../components/Wide.svelte";
  import type { LayoutProps } from "./types";

  let { rows, track = $bindable(), rowTitle, continueSub, notice }: LayoutProps = $props();
  // The card is pinned to the first game of the Continue row, else of the first game row: it does
  // not change while a lane scrolls.
  const first = $derived(
    rows.find((r) => r.kind === "continue" && r.games.length > 0) ?? rows.find((r) => r.games.length > 0),
  );
  const g = $derived(first?.games[0]);
</script>

<div class="scroller narrow-home" bind:this={track}>
  {@render notice?.()}
  {#if g}
    <section class="nfeature">
      <button
        class="fx ncover-btn"
        tabindex="-1"
        aria-label={g.name}
        onclick={() => ui.open({ kind: "game", id: g.id })}
      >
        {#if has(g, "cover")}
          <img class="ncover" src={mediaUrl(g.id, "cover", "poster")} alt="" />
        {:else}
          <span class="ncover empty" aria-hidden="true"></span>
        {/if}
      </button>
      <div class="ntext">
        <!-- "Continue" only for a game already played; otherwise the row it comes from. -->
        <span class="nresume">{first?.kind === "continue" ? t("home.resume") : rowTitle(first!)}</span>
        <span class="nsys">{g.systemName}</span>
        <span class="nname">{g.name}</span>
        <button
          class="fx btn"
          data-act="play"
          tabindex="-1"
          onclick={() => ui.launch(g.id, g.name, null, "play", "local")}
        >
          ▶ {t("game.play")}
        </button>
      </div>
    </section>
  {/if}
  {#each rows as r, i (`${r.kind}:${i}`)}
    <section class="row nrow" data-k={r.kind}>
      <h2>{rowTitle(r)}</h2>
      <div class="lane">
        {#if r.kind === "systems"}
          {#each r.systems as s (s.id)}<SystemTile {s} />{/each}
        {:else if r.kind === "collections"}
          {#each r.collections as c (c.id)}<CollectionTile {c} />{/each}
        {:else}
          {#each r.games as game (game.id)}
            {#if r.shape === "wide"}
              <Wide g={game} sub={r.kind === "continue" ? continueSub(game) : undefined} />
            {:else}
              <Poster g={game} />
            {/if}
          {/each}
          {#if r.kind === "favorites" && r.total}
            <MoreTile
              label={t("tile.more.favorites", { n: r.total })}
              onclick={() => ui.switchTab("favorites", true)}
            />
          {/if}
        {/if}
      </div>
    </section>
  {/each}
</div>
