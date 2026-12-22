<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "choice" }> } = $props();
</script>

<div class="panel" role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  <div class="opts">
    {#each m.options as o (o.id)}
      {#if o.heading}
        <div class="opt-head">{o.label}</div>
      {:else if o.disabled}
        <div class="opt off">
          <span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}
        </div>
      {:else}
        <button class="fx opt" class:on={o.on} data-opt={o.id} tabindex="-1" onclick={() => m.pick(o.id)}>
          {#if o.image}<img class="opt-img" src={o.image} alt="" />{/if}<span>{o.label}</span>{#if o.detail}<small>
              {o.detail}
            </small>{/if}
        </button>
      {/if}
    {:else}
      <p class="note">{t("set.none")}</p>
      <button class="fx opt" data-opt="close" tabindex="-1" onclick={() => void ui.closeModal()}>
        <span>{t("common.close")}</span>
      </button>
    {/each}
  </div>
</div>
