<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info }: { info: any; answers?: any } = $props();
  const items = $derived(((info ?? {}).items ?? []) as { step: string; status: string; section: string | null }[]);
  const visible = $derived(items.filter((i) => i.step !== "summary"));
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
</div>
