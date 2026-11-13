<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.existing.found", { n: found.games ?? 0 })}</p>
    {#if found.location}<p class="note">{found.location}</p>{/if}
    <p class="note">{t("setup.existing.explain")}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      <button class="fx set-item" data-existing="import" tabindex="-1" onclick={() => (answers.import = !answers.import)}>
        <span>{t("setup.existing.import")}</span>
        <i class="toggle" class:on={answers.import}></i>
      </button>
      <button class="fx set-item" data-existing="sync" tabindex="-1" onclick={() => (answers.sync = !answers.sync)}>
        <span>{t("setup.existing.sync")}</span>
        <i class="toggle" class:on={answers.sync}></i>
      </button>
      {#if !found.sync}<small class="note">{t("setup.existing.old")}</small>{/if}
    </div>
  </div>
</div>
