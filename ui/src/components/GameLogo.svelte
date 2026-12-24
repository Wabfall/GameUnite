<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { logoInset } from "../lib/logo";
  import { has, mediaUrl } from "../lib/media";

  /** `trim`: without the empty border many logos have, so that they line up with what is around. */
  let { g, trim = false }: { g: GameSummary; trim?: boolean } = $props();
  let inset = $state<string | null>();
  let loaded = $state(false);
  let failed = $state(false);
  $effect(() => {
    if (trim && has(g, "marquee")) void logoInset(mediaUrl(g.id, "marquee", "wide")).then((i) => (inset = i));
  });
</script>

{#if has(g, "marquee") && !failed}
  <img
    class="hero-logo"
    class:ld={loaded && (!trim || inset !== undefined)}
    style:object-view-box={inset}
    src={mediaUrl(g.id, "marquee", "wide")}
    alt={g.name}
    onload={() => (loaded = true)}
    onerror={() => (failed = true)}
  />
{/if}
<div class="hero-name">{g.name}</div>
