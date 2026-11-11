<script lang="ts">
  import type { Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "choice" }> } = $props();
</script>

<div class="panel" role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  <div class="opts">
    {#each m.options as o (o.id)}
      {#if o.disabled}
        <div class="opt off"><span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}</div>
      {:else}
        <button class="fx opt" class:on={o.on} data-opt={o.id} tabindex="-1" onclick={() => m.pick(o.id)}>
          <span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}
        </button>
      {/if}
    {/each}
  </div>
</div>
