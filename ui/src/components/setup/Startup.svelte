<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.startup.found")}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      <button
        class="fx set-item"
        data-startup="windows"
        tabindex="-1"
        onclick={() => (answers.startWithWindows = !answers.startWithWindows)}
      >
        <span>{t("set.startWithWindows")}</span>
        <i class="toggle" class:on={answers.startWithWindows}></i>
      </button>
      <button
        class="fx set-item"
        data-startup="fullscreen"
        tabindex="-1"
        onclick={() => (answers.fullscreen = !answers.fullscreen)}
      >
        <span>{t("set.startFullscreen")}</span>
        <i class="toggle" class:on={answers.fullscreen}></i>
      </button>
      <small class="note"
        >{t("setup.startup.default", { state: found.startWithWindows ? t("common.on") : t("common.off") })}</small
      >
    </div>
  </div>
</div>
