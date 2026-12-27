<script lang="ts">
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { s }: { s: SystemRow } = $props();
  let loaded = $state(false);
</script>

<button
  class="fx tile sys"
  data-sys={s.id}
  aria-label="{s.name}, {gamesCount(s.gameCount)}"
  tabindex="-1"
  onclick={() => ui.open({ kind: "system", id: s.id })}
>
  <div class="clip">
    {#if s.artGame !== null}
      <img
        class="art"
        class:ld={loaded}
        src={mediaUrl(s.artGame, "art", "wide")}
        alt=""
        loading="lazy"
        onload={() => (loaded = true)}
      />
    {/if}
    <div class="shade"></div>
  </div>
  <div class="tname">{s.name}</div>
  <div class="glare"></div>
  <div class="cap"><span class="cap-name">{s.name} · </span>{gamesCount(s.gameCount)}</div>
</button>
