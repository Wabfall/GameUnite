<script lang="ts">
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { collectionName } from "../lib/collections";
  import { gamesCount } from "../lib/format";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { c }: { c: CollectionRow } = $props();
  let loaded = $state(false);
</script>

<button
  class="fx tile coll"
  class:dim={c.hidden}
  data-col={c.id}
  aria-label="{collectionName(c)}, {gamesCount(c.gameCount)}"
  tabindex="-1"
  onclick={() => ui.open({ kind: "collection", id: c.id })}
>
  <div class="clip">
    {#if c.artGame !== null}
      <img
        class="art"
        class:ld={loaded}
        src={mediaUrl(c.artGame, "art", "wide")}
        alt=""
        loading="lazy"
        onload={() => (loaded = true)}
      />
    {/if}
    <div class="shade strong"></div>
  </div>
  <div class="cname">{collectionName(c)}</div>
  <div class="ccount">{gamesCount(c.gameCount)}</div>
  <div class="glare"></div>
</button>
