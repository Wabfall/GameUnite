<script lang="ts">
  import { codeGlyph, DIGITS } from "../lib/code";
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "code" }> } = $props();
</script>

<!-- One keypad for everyone: a finger taps the digits, a keyboard types them, a pad presses the
     button shown beside each. -->
<div class="panel code-modal" role="dialog" aria-modal="true" aria-label={m.title}>
  <div class="code-txt">
    <div class="eyebrow soft">{m.eyebrow}</div>
    <h2>{m.title}</h2>
    <div class="slots" role="img" aria-label="{ui.code.length} / 4">
      {#each [0, 1, 2, 3] as i (i)}<span class="slot" class:on={i < ui.code.length}></span>{/each}
    </div>
    <p>{t(ui.padOnly ? "code.help" : "code.help.touch")}</p>
  </div>
  <div class="code-pad">
    {#each DIGITS as k, i (k)}
      <button data-code={k} tabindex="-1" onclick={() => void ui.codeKey(k)}>
        {i + 1}{#if ui.padOnly}<b>{codeGlyph(k, ui.glyphs)}</b>{/if}
      </button>
    {/each}
  </div>
  <div class="code-acts">
    <button class="chipb" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.cancel")}</button>
    {#if !ui.padOnly}
      <button class="chipb" data-code-erase tabindex="-1" onclick={() => ui.eraseCode()}>{t("search.delete")}</button>
    {/if}
  </div>
</div>
