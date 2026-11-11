<script lang="ts">
  import { api } from "../lib/api";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: string } = $props();
  let sys = $state<SystemRow | null>(null);

  $effect(() => {
    const want = id;
    void api.systems().then((list) => {
      sys = list.find((s) => s.id === want) ?? null;
      if (sys && sys.artGame !== null) ui.backdrop = { url: mediaUrl(sys.artGame, "art", "backdrop"), soft: true };
    });
  });

  const load = () => api.listGames({ system: id, sort: "ratingDesc", limit: 5000 });
</script>

<ListPage {load}>
  {#snippet head(all)}
    <h1>{sys?.name ?? id}</h1>
    <div class="meta">
      {#if sys?.manufacturer}<span>{sys.manufacturer}</span>{/if}
      {#if sys?.year}<span class="dot">{sys.year}</span>{/if}
      <span class="dot">{gamesCount(all.length)}</span>
    </div>
  {/snippet}
</ListPage>
