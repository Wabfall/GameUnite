<script lang="ts">
  import { collectionName } from "../lib/collections";
  import { gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GameMeta from "../components/GameMeta.svelte";
  import MoreTile from "../components/MoreTile.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";
  import Wide from "../components/Wide.svelte";
  import type { LayoutProps } from "./types";

  let { rows, hero, rowIndex, offset, track = $bindable(), rowTitle, continueSub }: LayoutProps = $props();
</script>

<div class="hero" class:playing={ui.previewPlaying}>
  {#if hero?.kind === "game"}
    {#key hero.g.id}
      <GameLogo g={hero.g} />
      <GameMeta g={hero.g} />
      {#if hero.g.excerpt}<p class="blurb">{hero.g.excerpt}</p>{/if}
    {/key}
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

<div class="shelf">
  <div class="track" bind:this={track} style:transform="translateY({-offset}px)">
    {#each rows as r, i (`${r.kind}:${i}`)}
      <section class="row" class:above={i < rowIndex} class:cur={i === rowIndex} data-k={r.kind}>
        <h2>{rowTitle(r)}</h2>
        <div class="lane">
          {#if r.kind === "systems"}
            {#each r.systems as s (s.id)}<SystemTile {s} />{/each}
          {:else if r.kind === "collections"}
            {#each r.collections as c (c.id)}<CollectionTile {c} />{/each}
          {:else}
            {#each r.games as g (g.id)}
              {#if r.shape === "wide"}
                <Wide {g} sub={r.kind === "continue" ? continueSub(g) : undefined} />
              {:else}
                <Poster {g} />
              {/if}
            {/each}
            {#if r.kind === "favorites" && r.total}
              <MoreTile
                label={t("tile.more.favorites", { n: r.total })}
                onclick={() => ui.switchTab("favorites", true)}
              />
            {/if}
            {#if r.collectionId !== null && (r.total ?? 0) > r.games.length}
              {@const id = r.collectionId}
              <MoreTile
                label={t("tile.more.all", { n: r.total ?? 0 })}
                onclick={() => ui.open({ kind: "collection", id })}
              />
            {/if}
            {#if r.systemId !== null && (r.total ?? 0) > r.games.length}
              {@const id = r.systemId}
              <MoreTile
                label={t("tile.more.all", { n: r.total ?? 0 })}
                onclick={() => ui.open({ kind: "system", id })}
              />
            {/if}
          {/if}
        </div>
      </section>
    {/each}
  </div>
</div>
