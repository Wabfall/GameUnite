<script lang="ts">
  import { api } from "../../lib/api";
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
  const android = $derived(ui.capabilities?.platform === "android");

  async function openUsageAccess() {
    try {
      await api.openUsageAccess();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.startup.found")}</p>
    {#if android}<p class="note">{t("setup.startup.android")}</p>{/if}
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#if android}
        <button class="fx set-item" data-startup="home" tabindex="-1" onclick={() => (answers.homeApp = !answers.homeApp)}>
          <span>{t("setup.startup.homeApp")}</span>
          <i class="toggle" class:on={answers.homeApp}></i>
        </button>
        {#if ui.capabilities?.hasUsageAccess}
          <button class="fx set-item" data-startup="usage" tabindex="-1" onclick={openUsageAccess}>
            <span>{t("setup.startup.usage")}</span>
            <small class="dot">{t("setup.startup.usage.hint")}</small>
          </button>
        {/if}
      {:else}
        <button class="fx set-item" data-startup="windows" tabindex="-1" onclick={() => (answers.startWithWindows = !answers.startWithWindows)}>
          <span>{t("set.startWithWindows")}</span>
          <i class="toggle" class:on={answers.startWithWindows}></i>
        </button>
        <button class="fx set-item" data-startup="fullscreen" tabindex="-1" onclick={() => (answers.fullscreen = !answers.fullscreen)}>
          <span>{t("set.startFullscreen")}</span>
          <i class="toggle" class:on={answers.fullscreen}></i>
        </button>
        <small class="note">{t("setup.startup.default", { state: found.startWithWindows ? t("common.on") : t("common.off") })}</small>
      {/if}
    </div>
  </div>
</div>
