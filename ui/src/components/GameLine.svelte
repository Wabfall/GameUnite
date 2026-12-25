<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";

  // The line under a game's name: its console in a box, then what the page says of the game.
  let { g, rest, kind = "nline" }: { g: GameSummary; rest: string; kind?: "nline" | "pg-line" } = $props();
</script>

<p class={kind}>
  {#if g.systemName}<span class="sys-box">{g.systemName}</span>{/if}
  {#if rest}<span>{g.systemName ? `· ${rest}` : rest}</span>{/if}
</p>
