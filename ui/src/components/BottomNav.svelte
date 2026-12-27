<script lang="ts">
  import { t } from "../lib/i18n";
  import { TAB_ICONS } from "../lib/icons";
  import { TABS, ui, type Tab } from "../lib/ui.svelte";

  let { el = $bindable() }: { el?: HTMLElement } = $props();
  const ICONS = TAB_ICONS;
</script>

{#snippet button(tab: Tab)}
  <button
    class="fx"
    class:on={ui.tab === tab}
    data-tab={tab}
    aria-current={ui.tab === tab ? "page" : undefined}
    tabindex="-1"
    onclick={() => ui.switchTab(tab, true)}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[tab]} /></svg>
    <span>{t(`tabs.${tab}`)}</span>
  </button>
{/snippet}

<nav class="bnav" bind:this={el} aria-label={t("nav.sections")}>
  <!-- The search stands apart, as a button of its own. -->
  <div class="bcap">
    {#each TABS.filter((x) => x !== "search") as tab (tab)}{@render button(tab)}{/each}
  </div>
  {@render button("search")}
</nav>
