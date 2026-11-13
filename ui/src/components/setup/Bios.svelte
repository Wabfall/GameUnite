<script lang="ts">
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const systems = $derived(((info ?? {}).systems ?? []) as any[]);
  const needing = $derived(systems.filter((s) => s.state === "missing"));
  const android = $derived(ui.capabilities?.platform === "android");

  function pickFolder() {
    void ui.askText(t("setup.bios.pick"), "", (path) => {
      answers.folder = path.trim();
      void ui.closeModal();
    }, { hint: t("setup.bios.hint") });
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.bios.found", { n: needing.length })}</p>
    {#if android}
      <p class="note">{t("setup.bios.manual")}</p>
    {:else if answers.folder}
      <p class="note">{answers.folder}</p>
    {/if}
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#each needing as s (s.system)}
        <div class="set-item info" data-bios-system={s.system}>
          <span>{s.system.toUpperCase()}</span>
          <small>{s.missing.join(", ")}{android ? ` · ${t("setup.bios.checklist")}` : ""}</small>
        </div>
      {/each}
      {#if !android}
        <div class="set-sep"></div>
        <button class="fx set-item" data-bios-action="import" tabindex="-1" onclick={pickFolder}>
          <span>{t("setup.bios.import")}</span>
        </button>
      {/if}
    </div>
  </div>
</div>
