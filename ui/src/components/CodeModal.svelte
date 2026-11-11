<script lang="ts">
  import { codeGlyph, type CodeKey } from "../lib/code";
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "code" }> } = $props();
  const kind = $derived(ui.pad?.kind ?? "keyboard");
</script>

<div class="panel code-modal" role="dialog" aria-label={m.title}>
  <div class="eyebrow soft">{m.eyebrow}</div>
  <h2>{m.title}</h2>
  <div class="slots">
    {#each [0, 1, 2, 3] as i (i)}
      <span class="slot" class:on={i < ui.code.length}>
        {#if i < ui.code.length}{codeGlyph(ui.code[i] as CodeKey, kind, ui.confirmEast)}{/if}
      </span>
    {/each}
  </div>
  <p>{t("code.help")}</p>
  <!-- Every gamepad button is a code key; B (or Escape) cancels, the mouse can click here. -->
  <button class="chipb" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.cancel")}</button>
</div>
