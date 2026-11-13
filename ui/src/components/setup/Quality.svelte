<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const q = $derived(info ?? {});
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.quality.found")}</p>
    <p class="note">
      {q.gpu?.name ?? t("quality.gpu.unknown")} · {q.display?.width} × {q.display?.height} @ {q.display?.hz} Hz
    </p>
    <p class="note">{t("setup.quality.tier", { tier: q.tier ?? "medium" })}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      <button
        class="fx set-item"
        data-quality="widescreen"
        tabindex="-1"
        onclick={() => (answers.widescreen = !answers.widescreen)}
      >
        <span>{t("setup.quality.widescreen")}</span>
        <i class="toggle" class:on={answers.widescreen}></i>
      </button>
    </div>
  </div>
</div>
