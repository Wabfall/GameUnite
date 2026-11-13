<script lang="ts">
  import { api } from "../../lib/api";
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info }: { info: any; answers?: any } = $props();
  const items = $derived(((info ?? {}).items ?? []) as { step: string; status: string; section: string | null }[]);
  const visible = $derived(items.filter((i) => i.step !== "summary"));

  async function addToSteam() {
    if (!(await ui.confirm(t("set.addToSteam"), t("set.addToSteam")))) return;
    try {
      const n = await api.steamAddShortcut();
      ui.notify(t("set.addToSteam.done", { n }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.summary.title")}</p>
    <p class="note">{t("setup.summary.help")}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#each visible as item (item.step)}
        <div class="set-item info" data-summary={item.step}>
          <span>{t(`setup.step.${item.step}`)}</span>
          <small class="dot">
            {t(`setup.summary.${item.status}`)}
            {#if item.section}<span class="dot">· {t(`settings.sec.${item.section}`)}</span>{/if}
          </small>
        </div>
      {/each}
    </div>
  </div>
  {#if info?.steamInstalled && ui.capabilities?.canAddToSteam}
    <div class="setup-found">
      <p class="note">{t("setup.summary.steam")}</p>
      <button class="fx btn" tabindex="-1" onclick={addToSteam}>{t("set.addToSteam")}</button>
    </div>
  {/if}
</div>
