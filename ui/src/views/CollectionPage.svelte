<script lang="ts">
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { gamesCount } from "../lib/format";
  import { plural } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: number } = $props();
  let col = $state<CollectionRow | null>(null);

  $effect(() => {
    const want = id;
    void api.collections().then((list) => {
      col = list.find((c) => c.id === want) ?? null;
      if (col && col.artGame !== null) ui.backdrop = { url: mediaUrl(col.artGame, "art", "backdrop"), soft: false };
    });
  });

  const load = () => api.listGames({ collection: id, sort: "position", limit: 5000 });
</script>

<ListPage {load}>
  {#snippet head(all)}
    <h1>{col?.name ?? ""}</h1>
    <div class="meta">
      <span>{gamesCount(all.length)}</span>
      <span class="dot">{plural("meta.systems", new Set(all.map((g) => g.systemId)).size)}</span>
    </div>
  {/snippet}
</ListPage>
