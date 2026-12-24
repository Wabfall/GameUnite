<script lang="ts">
  import type { HomeRow } from "../lib/bindings/HomeRow";
  import { ui } from "../lib/ui.svelte";

  /** The title of a row of the home, which leads to all of what the row shows a part of. */
  let { r, title }: { r: HomeRow; title: string } = $props();

  const go = $derived.by((): (() => void) | null => {
    if (r.kind === "favorites" || r.kind === "systems" || r.kind === "collections") {
      const tab = r.kind;
      return () => void ui.switchTab(tab, true);
    }
    if ((r.total ?? 0) <= r.games.length) return null;
    const { collectionId, systemId } = r;
    if (collectionId !== null) return () => void ui.open({ kind: "collection", id: collectionId });
    if (systemId !== null) return () => void ui.open({ kind: "system", id: systemId });
    return null;
  });
</script>

<h2>
  {#if go}
    <!-- For a finger or a mouse; a pad has the tabs and the tile at the end of the row. -->
    <button class="row-all" tabindex="-1" onclick={go}>
      {title}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5l7 7-7 7" /></svg>
    </button>
  {:else}{title}{/if}
</h2>
