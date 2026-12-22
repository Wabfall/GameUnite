<script lang="ts">
  import { codeGlyph, CODE_KEYS, touchGlyphs, type CodeKey } from "../lib/code";
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "code" }> } = $props();
  /** Letters first, then the arrows. */
  const TOUCH_KEYS = [...CODE_KEYS.slice(4), ...CODE_KEYS.slice(0, 4)];
  /** By touch, always the buttons of a pad: without one, the app shows keyboard keys. */
  const glyphs = $derived(ui.touchOnly ? touchGlyphs(ui.glyphs) : ui.glyphs);
</script>

<div class="panel code-modal" role="dialog" aria-label={m.title}>
  <div class="eyebrow soft">{m.eyebrow}</div>
  <h2>{m.title}</h2>
  <div class="slots">
    {#each [0, 1, 2, 3] as i (i)}
      <span class="slot" class:on={i < ui.code.length}>
        {#if i < ui.code.length}{codeGlyph(ui.code[i] as CodeKey, glyphs)}{/if}
      </span>
    {/each}
  </div>
  <p>{t(ui.touchOnly ? "code.help.touch" : "code.help")}</p>
  {#if ui.touchOnly}
    <!-- A code set with a gamepad can hold any of its buttons: all of them are here. -->
    <div class="code-pad">
      {#each TOUCH_KEYS as k (k)}
        <button data-code={k} tabindex="-1" onclick={() => void ui.codeKey(k)}>{codeGlyph(k, glyphs)}</button>
      {/each}
    </div>
  {/if}
  <!-- Every gamepad button is a code key; B (or Escape) cancels, the mouse can click here. -->
  <button class="chipb" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.cancel")}</button>
</div>
