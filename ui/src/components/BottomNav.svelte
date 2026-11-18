<script lang="ts">
  import { t } from "../lib/i18n";
  import { TAB_ICONS } from "../lib/icons";
  import { TABS, ui } from "../lib/ui.svelte";

  let { el = $bindable() }: { el?: HTMLElement } = $props();
  const ICONS = TAB_ICONS;
</script>

<nav class="bnav" bind:this={el} aria-label={t("nav.sections")}>
  {#each TABS as tab (tab)}
    <button class="fx" class:on={ui.tab === tab} data-tab={tab} tabindex="-1" onclick={() => ui.switchTab(tab, true)}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[tab]} /></svg>
      <span>{t(`tabs.${tab}`)}</span>
    </button>
  {/each}
</nav>
