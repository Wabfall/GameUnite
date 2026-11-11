<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n";
  import type { LaunchErrorView } from "../lib/launch";
  import { ui } from "../lib/ui.svelte";

  let { view }: { view: LaunchErrorView } = $props();

  async function again(emulator: string | null) {
    await ui.closeModal();
    await ui.launch(view.id, view.name, emulator);
  }

  function openLog() {
    api.openLog().catch((e) => ui.notify(String(e)));
  }
</script>

<div class="panel" role="alertdialog" aria-label={view.title}>
  {#if view.eyebrow}<div class="eyebrow">{view.eyebrow}</div>{/if}
  <h2>{view.title}</h2>
  {#if view.text}<p>{view.text}</p>{/if}
  {#if view.lines.length}<pre>{view.lines.join("\n")}</pre>{/if}
  <div class="actions">
    {#each view.alternatives as alt (alt)}
      <button class="fx btn" tabindex="-1" onclick={() => again(alt)}>{t("launch.try", { name: alt })}</button>
    {/each}
    <button class="fx btn" tabindex="-1" onclick={() => again(null)}>{t("launch.retry")}</button>
    {#if view.hasLog}
      <button class="fx btn" tabindex="-1" onclick={openLog}>{t("launch.open_log")}</button>
    {/if}
    <button class="fx btn" tabindex="-1" onclick={() => ui.closeModal()}>{t("launch.close")}</button>
  </div>
</div>
