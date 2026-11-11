<script lang="ts">
  import type { Mark } from "../lib/letters";

  let { marks, current, big }: { marks: Mark[]; current: string | null; big: string | null } = $props();
</script>

{#if marks.length > 1}
  <div class="ruler" aria-hidden="true">
    {#each marks as m (m.letter)}<span class:on={m.letter === current}>{m.letter}</span>{/each}
  </div>
{/if}
{#if big}
  {#key big}<div class="bigletter" aria-live="polite">{big}</div>{/key}
{/if}
