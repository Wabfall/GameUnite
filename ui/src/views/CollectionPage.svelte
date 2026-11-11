<script lang="ts">
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { collectionName } from "../lib/collections";
  import { SORTS } from "../lib/filters";
  import { gamesCount } from "../lib/format";
  import { plural } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: number } = $props();
  let col = $state<CollectionRow | null>(null);

  $effect(() => {
    const want = id;
    void ui.collectionsVersion;
    void api.collections(true).then((list) => {
      col = list.find((c) => c.id === want) ?? null;
      if (col && col.artGame !== null) ui.backdrop = { url: mediaUrl(col.artGame, "art", "backdrop"), soft: false };
    });
  });
</script>

<ListPage base={{ collection: id }} sorts={["position", ...SORTS]} defaultSort="position">
  {#snippet head(list, total)}
    <h1>{col ? collectionName(col) : ""}</h1>
    <div class="meta">
      <span>{gamesCount(total)}</span>
      <span class="dot">{plural("meta.systems", new Set(list.map((g) => g.systemId)).size)}</span>
    </div>
  {/snippet}
</ListPage>
