<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { players, stars, statusLine } from "../lib/format";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { g }: { g: GameSummary } = $props();
  const parts = $derived([g.year ? String(g.year) : "", g.genre ?? "", players(g.playersMax)].filter(Boolean));
  const status = $derived(statusLine(g));
</script>

<div class="meta">
  <span class="chip">{g.systemName}</span>
  {#each parts as p (p)}<span class="dot">{p}</span>{/each}
  {#if g.rating}<span class="dot star">★ {stars(g.rating)}</span>{/if}
  {#if ui.isFav(g)}<span class="dot lovd">{t("meta.favorite")}</span>{/if}
</div>
{#if status}<div class="status">{status}</div>{/if}
