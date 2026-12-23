<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { HomeRow } from "../lib/bindings/HomeRow";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "./CollectionTile.svelte";
  import MoreTile from "./MoreTile.svelte";
  import Poster from "./Poster.svelte";
  import SystemTile from "./SystemTile.svelte";
  import Wide from "./Wide.svelte";

  /** The tiles of one row of the home, the same in every layout. */
  let { r, continueSub }: { r: HomeRow; continueSub: (g: GameSummary) => string } = $props();
</script>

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
      <MoreTile label={t("tile.more.favorites", { n: r.total })} onclick={() => ui.switchTab("favorites", true)} />
    {/if}
    {#if r.collectionId !== null && (r.total ?? 0) > r.games.length}
      {@const id = r.collectionId}
      <MoreTile label={t("tile.more.all", { n: r.total ?? 0 })} onclick={() => ui.open({ kind: "collection", id })} />
    {/if}
    {#if r.systemId !== null && (r.total ?? 0) > r.games.length}
      {@const id = r.systemId}
      <MoreTile label={t("tile.more.all", { n: r.total ?? 0 })} onclick={() => ui.open({ kind: "system", id })} />
    {/if}
  {/if}
</div>
