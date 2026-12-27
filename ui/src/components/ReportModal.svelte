<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "report" }> } = $props();
</script>

<div class="panel" role="dialog" aria-modal="true" aria-label={m.title}>
  <h2>{m.title}</h2>
  {#if m.text}<p>{m.text}</p>{/if}
  {#if m.lines.length}<pre>{m.lines.join("\n")}</pre>{/if}
  <div class="actions">
    <button class="fx btn" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.close")}</button>
  </div>
</div>
