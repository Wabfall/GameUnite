<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { has, mediaUrl } from "../lib/media";

  let { g }: { g: GameSummary } = $props();
  let loaded = $state(false);
  let failed = $state(false);
</script>

{#if has(g, "marquee") && !failed}
  <img
    class="hero-logo"
    class:ld={loaded}
    src={mediaUrl(g.id, "marquee", "wide")}
    alt={g.name}
    onload={() => (loaded = true)}
    onerror={() => (failed = true)}
  />
{/if}
<div class="hero-name">{g.name}</div>
