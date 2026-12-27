<script lang="ts">
  import { takesFocus } from "../lib/a11y";
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";
  import OnScreenKeyboard from "./OnScreenKeyboard.svelte";

  let { m }: { m: Extract<Modal, { kind: "text" }> } = $props();
  let busy = false;

  async function ok() {
    const v = ui.text.trim();
    if (busy || (!v && !m.allowEmpty)) return;
    busy = true;
    try {
      await m.ok(v);
    } finally {
      busy = false;
    }
  }
</script>

<div class="panel text-modal" class:long={m.multiline} role="dialog" aria-modal="true" aria-label={m.title}>
  <h2>{m.title}</h2>
  {#if m.hint}<p class="hint">{m.hint}</p>{/if}
  {#if ui.padOnly}
    <div class="query">
      {#if ui.text}{m.secret ? "•".repeat(ui.text.length) : ui.text}{:else}<span class="ph">
          {t("text.placeholder")}
        </span>{/if}<span class="caret"></span>
    </div>
    <OnScreenKeyboard value={ui.text} onchange={(v) => (ui.text = v)} max={m.max ?? 60} shift {ok} />
  {:else}
    <!-- No pad: the system's keyboard types here, Enter confirms. -->
    <input
      class="query native"
      type={m.secret ? "password" : "text"}
      enterkeyhint="done"
      autocomplete="off"
      spellcheck="false"
      use:takesFocus
      maxlength={m.max ?? 60}
      placeholder={t("text.placeholder")}
      aria-label={m.title}
      bind:value={ui.text}
      onkeydown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          void ok();
        }
      }}
    />
    <button class="fx btn" tabindex="-1" onclick={ok}>{t("kbd.ok")}</button>
  {/if}
</div>
