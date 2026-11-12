<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { HEART } from "../lib/icons";
  import { has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { g, index }: { g: GameSummary; index?: number } = $props();
  let loaded = $state(false);
  let failed = $state(false);
</script>

<button
  class="fx tile poster"
  class:fav={ui.isFav(g)}
  class:hid={g.hidden}
  data-g={g.id}
  data-name={g.name}
  data-video={has(g, "video") ? "1" : undefined}
  data-i={index}
  aria-label={g.name}
  tabindex="-1"
  onclick={() => ui.open({ kind: "game", id: g.id })}
>
  <div class="clip">
    {#if has(g, "cover") && !failed}
      <img class="art" class:ld={loaded} src={mediaUrl(g.id, "cover", "poster")} alt="" loading="lazy"
        onload={() => (loaded = true)} onerror={() => (failed = true)} />
    {:else}
      <div class="tname">{g.name}</div>
    {/if}
  </div>
  <span class="heart"><svg viewBox="0 0 24 24"><path d={HEART} /></svg></span>
  <div class="glare"></div>
  <div class="cap">{g.name}</div>
</button>
